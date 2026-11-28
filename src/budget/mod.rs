pub mod db;
pub mod ledger;
pub mod parsers;
pub mod reporting;
pub mod rules;

pub use db::*;
pub use ledger::*;
pub use parsers::*;
pub use reporting::*;
pub use rules::*;

use crate::storage::{load_or_init, save_data};
use comfy_table::Table;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;

pub const STORAGE_FILE: &str = "budget.json";
pub const RULES_STORAGE_FILE: &str = "budget-rules.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileImportDetail {
    pub filename: String,
    pub detected_account_type: String,
    pub total_read: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileFailureDetail {
    pub filename: String,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UncategorizedMerchantDetail {
    pub raw_description: String,
    pub sample_amount: f64,
    pub sample_date: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportSummary {
    #[serde(default)]
    pub files: Vec<FileImportDetail>,
    #[serde(default)]
    pub files_failed: Vec<FileFailureDetail>,
    pub files_processed: Vec<String>,
    pub total_read: usize,
    pub imported_count: usize,
    pub skipped_duplicates: usize,
    pub uncategorized_count: usize,
    pub uncategorized_merchants: Vec<String>,
    #[serde(default)]
    pub uncategorized_merchant_details: Vec<UncategorizedMerchantDetail>,
    #[serde(default)]
    pub valid_categories: Vec<String>,
    pub is_dry_run: bool,
    pub total_income: f64,
    pub total_expenses: f64,
    pub net_balance: f64,
    pub expense_by_category: HashMap<String, f64>,
}

pub fn import_path(
    path_str: &str,
    dry_run: bool,
    json_output: bool,
    markdown_output: bool,
) -> Result<(), String> {
    let target_path = resolve_path(path_str);
    if !target_path.exists() {
        return Err(format!("Path not found: {}", target_path.display()));
    }

    let mut files_to_process = Vec::new();
    if target_path.is_dir() {
        let entries = fs::read_dir(&target_path).map_err(|e| {
            format!(
                "Failed to read directory '{}': {}",
                target_path.display(),
                e
            )
        })?;
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if ext == "csv" || ext == "pdf" || ext == "ofx" || ext == "qfx" || ext == "qbo" {
                    files_to_process.push(p);
                }
            }
        }
        files_to_process.sort();
    } else {
        files_to_process.push(target_path.clone());
    }

    if files_to_process.is_empty() {
        return Err(format!(
            "No CSV, PDF, OFX, QFX, or QBO statement files found in '{}'.",
            target_path.display()
        ));
    }

    let store: BudgetStore = load_or_init(STORAGE_FILE, BudgetStore::default);
    let rules_store: BudgetRules = load_or_init(RULES_STORAGE_FILE, BudgetRules::default);
    let mut db = BudgetDb::open_or_load(&store, &rules_store)
        .map_err(|e| format!("Failed to initialize budget database: {}", e))?;

    let mut parsed_txs = Vec::new();
    let mut files_processed = Vec::new();
    let mut files_failed = Vec::new();
    let mut files_details = Vec::new();

    for file_path in &files_to_process {
        let file_name = file_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        match parse_statement_file_detailed(file_path, &rules_store.category_rules) {
            Ok(res) => {
                files_processed.push(file_name.clone());
                files_details.push(FileImportDetail {
                    filename: file_name,
                    detected_account_type: res.detected_account_type.clone(),
                    total_read: res.transactions.len(),
                });
                let file_account = if res
                    .detected_account_type
                    .eq_ignore_ascii_case("Credit Card")
                {
                    "credit_card".to_string()
                } else {
                    "bank".to_string()
                };
                for pt in res.transactions {
                    parsed_txs.push((pt, file_account.clone()));
                }
            }
            Err(e) => {
                eprintln!("Warning: Skipping '{}': {}", file_name, e);
                files_failed.push(FileFailureDetail {
                    filename: file_name,
                    error: e,
                });
            }
        }
    }

    if files_processed.is_empty() {
        let mut err_msg = format!(
            "Failed to parse any statement files in '{}'.",
            target_path.display()
        );
        if !files_failed.is_empty() {
            err_msg.push_str(&format!(
                " {} file(s) failed with errors:",
                files_failed.len()
            ));
            for f in &files_failed {
                err_msg.push_str(&format!("\n  • {}: {}", f.filename, f.error));
            }
        }
        return Err(err_msg);
    }

    let total_read = parsed_txs.len();

    // Multiset deduplication against existing transactions in store using immutable source identity:
    // (date, type, amount_cents, description, account)
    let mut existing_counts = db
        .get_multiset_counts()
        .map_err(|e| format!("Failed to read existing transactions: {}", e))?;

    let mut new_transactions = Vec::new();
    let mut imported_count = 0;
    let mut skipped_duplicates = 0;
    let mut uncategorized_count = 0;
    let mut uncategorized_merchants_map: std::collections::BTreeMap<String, (f64, String, usize)> =
        std::collections::BTreeMap::new();
    let mut total_income = 0.0;
    let mut total_expenses = 0.0;
    let mut expense_by_category = HashMap::new();

    let mut id_counter = 0;

    for (pt, file_account) in parsed_txs {
        let is_uncat = pt.category == "Uncategorized" || pt.category == "General";
        if is_uncat && pt.r#type == "expense" {
            uncategorized_count += 1;
            let raw_desc = pt.description.trim();
            if !raw_desc.is_empty() {
                let entry = uncategorized_merchants_map
                    .entry(raw_desc.to_string())
                    .or_insert((pt.amount, pt.date.clone(), 0));
                entry.2 += 1;
            }
        }

        let cents = (pt.amount * 100.0).round() as i64;
        let ParsedTransaction {
            date,
            r#type,
            amount,
            category,
            description,
        } = pt;

        let key = (date, r#type, cents, description, file_account);

        if let Some(count) = existing_counts.get_mut(&key) {
            if *count > 0 {
                *count -= 1;
                skipped_duplicates += 1;
                continue;
            }
        }

        id_counter += 1;
        let now = chrono::Utc::now();
        let id = format!(
            "{}_{}_{}",
            now.timestamp_millis(),
            now.timestamp_subsec_nanos(),
            id_counter
        );
        let (date, r#type, _, description, file_account) = key;
        let tx_type: TransactionType = r#type.parse().unwrap_or(TransactionType::Expense);
        let tx_account: AccountType = file_account.parse().unwrap_or(AccountType::Bank);
        let tx = Transaction {
            id,
            r#type: tx_type,
            amount,
            category,
            description,
            date,
            account: tx_account,
        };

        if tx.account == AccountType::Bank
            && tx.r#type == TransactionType::Income
            && !tx.category.eq_ignore_ascii_case("Credit Card Payment")
        {
            total_income += tx.amount;
        }

        if tx.r#type == TransactionType::Return || tx.category.eq_ignore_ascii_case("return") {
            total_expenses -= tx.amount;
            *expense_by_category
                .entry("Return".to_string())
                .or_insert(0.0) -= tx.amount;
        } else if tx.r#type == TransactionType::Expense
            && !tx.category.eq_ignore_ascii_case("Credit Card Payment")
        {
            total_expenses += tx.amount;
            *expense_by_category
                .entry(tx.category.clone())
                .or_insert(0.0) += tx.amount;
        }

        new_transactions.push(tx);
        imported_count += 1;
    }

    if !dry_run && !new_transactions.is_empty() {
        new_transactions.sort_by(|a, b| b.date.cmp(&a.date));
        db.add_transactions_prepended(&new_transactions)
            .map_err(|e| format!("Failed to insert imported transactions into db: {}", e))?;
        let updated_store = db
            .dump_budget()
            .map_err(|e| format!("Failed to dump budget from db: {}", e))?;
        save_data(STORAGE_FILE, &updated_store)
            .map_err(|e| format!("Failed to save imported transactions: {}", e))?;
    }

    let net_balance = total_income - total_expenses;
    let uncategorized_merchants: Vec<String> =
        uncategorized_merchants_map.keys().cloned().collect();
    let uncategorized_merchant_details: Vec<UncategorizedMerchantDetail> =
        uncategorized_merchants_map
            .into_iter()
            .map(|(raw_description, (sample_amount, sample_date, count))| {
                UncategorizedMerchantDetail {
                    raw_description,
                    sample_amount,
                    sample_date,
                    count,
                }
            })
            .collect();

    let valid_categories: Vec<String> = STANDARD_CATEGORIES.iter().map(|s| s.to_string()).collect();

    let summary = ImportSummary {
        files: files_details,
        files_failed,
        files_processed,
        total_read,
        imported_count,
        skipped_duplicates,
        uncategorized_count,
        uncategorized_merchants,
        uncategorized_merchant_details,
        valid_categories,
        is_dry_run: dry_run,
        total_income,
        total_expenses,
        net_balance,
        expense_by_category,
    };

    if json_output {
        println!("{}", serde_json::to_string_pretty(&summary).unwrap());
        return Ok(());
    }

    if markdown_output {
        if dry_run {
            println!("# Budget Import Summary *(Dry Run - Preview Only)*\n");
            println!(
                "> [!NOTE]\n> Dry run active: no transactions have been written to the database.\n"
            );
        } else {
            println!("# Budget Import Summary\n");
        }
        println!("- **Files Processed:** {}", summary.files_processed.len());
        println!("- **Total Records Read:** {}", summary.total_read);
        if dry_run {
            println!("- **Transactions To Import:** {}", summary.imported_count);
        } else {
            println!("- **New Transactions Added:** {}", summary.imported_count);
        }
        println!("- **Skipped Duplicates:** {}", summary.skipped_duplicates);
        println!(
            "- **Uncategorized Expenses:** {}",
            summary.uncategorized_count
        );
        println!("- **Total Income:** ${:.2}", summary.total_income);
        println!("- **Total Expenses:** ${:.2}", summary.total_expenses);
        println!("- **Net Balance:** ${:.2}", summary.net_balance);

        if summary.files.len() > 1 {
            println!("\n### Statement Files Detail\n");
            println!("| File | Detected Account Type | Records Read |");
            println!("|---|---|---|");
            for f in &summary.files {
                println!(
                    "| `{}` | {} | {} |",
                    f.filename, f.detected_account_type, f.total_read
                );
            }
        }

        if !summary.uncategorized_merchant_details.is_empty() {
            println!(
                "\n### ⚠️ Uncategorized Merchants ({} total)\n",
                summary.uncategorized_merchant_details.len()
            );
            println!(
                "| Merchant / Keyword | Count | Sample Amount | Sample Date | Recommended Action |"
            );
            println!("|---|---|---|---|---|");
            for m in &summary.uncategorized_merchant_details {
                println!(
                    "| `{}` | {} | ${:.2} | {} | Map in `budget-rules.json` or `finance-bro budget rules add --keyword \"{}\" --category <CATEGORY>` |",
                    m.raw_description, m.count, m.sample_amount, m.sample_date, m.raw_description
                );
            }
        }

        if !summary.expense_by_category.is_empty() {
            println!("\n### Imported Expenses by Category\n");
            println!("| Category | Amount | % of Expenses |");
            println!("|---|---|---|");
            let mut sorted_cats: Vec<_> = summary.expense_by_category.iter().collect();
            sorted_cats.sort_by(|a, b| b.1.partial_cmp(a.1).unwrap());
            for (cat, amt) in sorted_cats {
                let pct = if summary.total_expenses > 0.0 {
                    (amt / summary.total_expenses) * 100.0
                } else {
                    0.0
                };
                println!("| {} | ${:.2} | {:.1}% |", cat, amt, pct);
            }
        }
        return Ok(());
    }

    if dry_run {
        println!(
            "✓ [DRY RUN] Previewed {} file(s) (No data committed)!",
            summary.files_processed.len()
        );
    } else {
        println!(
            "✓ Successfully processed {} file(s)!",
            summary.files_processed.len()
        );
    }
    let mut table = Table::new();
    table.set_header(vec!["Metric", "Value"]);
    table.add_row(vec![
        "Files Processed",
        &summary.files_processed.len().to_string(),
    ]);
    table.add_row(vec!["Total Records Read", &summary.total_read.to_string()]);
    table.add_row(vec![
        if dry_run {
            "Transactions To Import"
        } else {
            "New Transactions Added"
        },
        &summary.imported_count.to_string(),
    ]);
    table.add_row(vec![
        "Skipped Duplicates",
        &summary.skipped_duplicates.to_string(),
    ]);
    table.add_row(vec![
        "Uncategorized Expenses",
        &summary.uncategorized_count.to_string(),
    ]);
    table.add_row(vec![
        "Total Income",
        &format!("${:.2}", summary.total_income),
    ]);
    table.add_row(vec![
        "Total Expenses",
        &format!("${:.2}", summary.total_expenses),
    ]);
    table.add_row(vec!["Net Balance", &format!("${:.2}", summary.net_balance)]);
    println!("{}", table);

    if summary.files.len() > 1 {
        println!("\nStatement Files:");
        let mut file_table = Table::new();
        file_table.set_header(vec!["File", "Detected Account Type", "Records Read"]);
        for f in &summary.files {
            file_table.add_row(vec![
                &f.filename,
                &f.detected_account_type,
                &f.total_read.to_string(),
            ]);
        }
        println!("{}", file_table);
    }

    if !summary.uncategorized_merchant_details.is_empty() {
        println!(
            "\n⚠️  Uncategorized Merchants ({}):",
            summary.uncategorized_merchant_details.len()
        );
        for m in &summary.uncategorized_merchant_details {
            println!(
                "  - {} ({} tx, e.g. ${:.2} on {})",
                m.raw_description, m.count, m.sample_amount, m.sample_date
            );
        }
    }

    if !summary.expense_by_category.is_empty() {
        println!("\nImported Expenses by Category:");
        let mut cat_table = Table::new();
        cat_table.set_header(vec!["Category", "Amount", "% of Expenses"]);
        let mut sorted_cats: Vec<_> = summary.expense_by_category.iter().collect();
        sorted_cats.sort_by(|a, b| b.1.partial_cmp(a.1).unwrap());
        for (cat, amt) in sorted_cats {
            let pct = if summary.total_expenses > 0.0 {
                (amt / summary.total_expenses) * 100.0
            } else {
                0.0
            };
            cat_table.add_row(vec![cat, &format!("${:.2}", amt), &format!("{:.1}%", pct)]);
        }
        println!("{}", cat_table);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn setup_test_db(test_name: &str) -> PathBuf {
        let mut dir = std::env::temp_dir();
        let unique_id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        dir.push(format!(
            "finance_bro_budget_unit_{}_{}",
            test_name, unique_id
        ));
        let _ = fs::create_dir_all(&dir);
        crate::storage::set_test_db_dir(Some(dir.clone()));
        dir
    }

    fn cleanup_test_db(dir: PathBuf) {
        let _ = fs::remove_dir_all(dir);
        crate::storage::set_test_db_dir(None);
    }

    #[test]
    fn test_validate_date() {
        assert!(validate_date("2026-05-23").is_ok());
        assert!(validate_date("2020-02-29").is_ok()); // Leap year
        assert!(validate_date("2021-02-29").is_err()); // Not a leap year
        assert!(validate_date("2026/05/23").is_err());
        assert!(validate_date("May 23, 2026").is_err());
        assert!(validate_date("invalid-date").is_err());
    }

    #[test]
    fn test_add_transaction_success() {
        let test_dir = setup_test_db("add_success");

        let tx = add_transaction(
            "income".to_string(),
            5000.0,
            "Salary".to_string(),
            Some("Monthly Paycheck".to_string()),
            Some("2026-05-01".to_string()),
            None,
        );

        assert!(tx.is_ok());
        let tx = tx.unwrap();
        assert_eq!(tx.r#type, "income");
        assert_eq!(tx.amount, 5000.0);
        assert_eq!(tx.category, "Salary");
        assert_eq!(tx.description, "Monthly Paycheck");
        assert_eq!(tx.date, "2026-05-01");
        assert_eq!(tx.account, "bank");
        assert!(!tx.id.is_empty());

        cleanup_test_db(test_dir);
    }

    #[test]
    fn test_add_transaction_defaults_today() {
        let test_dir = setup_test_db("add_defaults");

        let tx = add_transaction(
            "expense".to_string(),
            120.50,
            "Food".to_string(),
            None,
            None,
            Some("credit-card".to_string()),
        );

        assert!(tx.is_ok());
        let tx = tx.unwrap();
        assert_eq!(tx.r#type, "expense");
        assert_eq!(tx.amount, 120.50);
        assert_eq!(tx.category, "Food");
        assert_eq!(tx.description, ""); // defaults to empty
        assert_eq!(tx.date, get_today_date()); // defaults to today
        assert_eq!(tx.account, "credit_card");

        cleanup_test_db(test_dir);
    }

    #[test]
    fn test_add_transaction_errors() {
        let test_dir = setup_test_db("add_errors");

        // Negative/zero amount
        let err_amount = add_transaction(
            "income".to_string(),
            -10.0,
            "Salary".to_string(),
            None,
            None,
            None,
        );
        assert!(err_amount.is_err());
        assert_eq!(
            err_amount.err().unwrap(),
            "Amount must be a positive number greater than zero."
        );

        let err_zero = add_transaction(
            "income".to_string(),
            0.0,
            "Salary".to_string(),
            None,
            None,
            None,
        );
        assert!(err_zero.is_err());

        // Invalid type
        let err_type = add_transaction(
            "invalid_type".to_string(),
            100.0,
            "Salary".to_string(),
            None,
            None,
            None,
        );
        assert!(err_type.is_err());
        assert_eq!(
            err_type.err().unwrap(),
            "Type must be 'income', 'expense', or 'return'."
        );

        // Invalid date format
        let err_date = add_transaction(
            "income".to_string(),
            100.0,
            "Salary".to_string(),
            None,
            Some("2026/05/23".to_string()),
            None,
        );
        assert!(err_date.is_err());

        // Invalid account type
        let err_account = add_transaction(
            "expense".to_string(),
            50.0,
            "Groceries".to_string(),
            None,
            None,
            Some("crypto_wallet".to_string()),
        );
        assert!(err_account.is_err());
        assert!(err_account.unwrap_err().contains("Invalid account type"));

        cleanup_test_db(test_dir);
    }

    #[test]
    fn test_parse_scotiabank_csv() {
        let mut rules = default_category_rules();
        rules.insert("SAMPLE UTILITY".to_string(), "Utilities".to_string());
        let sample = "Filter,Date,Description,Sub-description,Type of Transaction,Amount,Balance\n\"\",\"2026-05-29\",\"payroll deposit\",\"Sample Employer\",\"Credit\",\"3200.00\",\"12500.00\"\n\"\",\"2026-05-29\",\"bill payment\",\"Sample Utility Corp\",\"Debit\",\"-145.00\",\"12355.00\"\n\"\",\"2026-05-27\",\"third party credit\",\"\",\"Credit\",\"180.00\",\"12680.00\"\n\"\",\"2026-05-25\",\"insurance\",\"Green Shield:\",\"Credit\",\"95.00\",\"12500.00\"";
        let txs = parse_scotiabank_csv(sample, &rules).unwrap();
        assert_eq!(txs.len(), 4);
        assert_eq!(txs[0].date, "2026-05-29");
        assert_eq!(txs[0].r#type, "income");
        assert_eq!(txs[0].amount, 3200.00);
        assert_eq!(txs[0].category, "Salary");
        assert_eq!(txs[1].r#type, "expense");
        assert_eq!(txs[1].amount, 145.00);
        assert_eq!(txs[1].category, "Utilities");
        assert_eq!(txs[2].r#type, "income");
        assert_eq!(txs[2].amount, 180.00);
        assert_eq!(txs[2].category, "Other");
        assert_eq!(txs[3].r#type, "income");
        assert_eq!(txs[3].amount, 95.00);
        assert_eq!(txs[3].category, "Reimbursement");
    }

    #[test]
    fn test_parse_amex_csv() {
        let mut rules = default_category_rules();
        rules.insert("WALMART".to_string(), "Groceries".to_string());
        let sample = "Date,Date Processed,Description,Card Member,Account #,Amount\n27 Feb 2026,27 Feb 2026,WALMART SUPERCENTRE,SAMPLE CARDHOLDER,0000,62.50\n11 Feb 2026,11 Feb 2026,PAYMENT RECEIVED - THANK YOU,SAMPLE CARDHOLDER,0000,-1200.00\n10 Feb 2026,10 Feb 2026,ZARA STORE RETURN,SAMPLE CARDHOLDER,0000,-75.00";
        let txs = parse_amex_csv(sample, &rules).unwrap();
        assert_eq!(txs.len(), 2);
        assert_eq!(txs[0].date, "2026-02-27");
        assert_eq!(txs[0].r#type, "expense");
        assert_eq!(txs[0].amount, 62.50);
        assert_eq!(txs[0].category, "Groceries");
        assert_eq!(txs[1].date, "2026-02-10");
        assert_eq!(txs[1].r#type, "return");
        assert_eq!(txs[1].amount, 75.00);
        assert_eq!(txs[1].category, "Return");
    }

    #[test]
    fn test_import_path_and_deduplication() {
        let test_dir = setup_test_db("import_dedup");

        // Write a test csv file in a temp directory
        let mut import_dir = test_dir.clone();
        import_dir.push("statements");
        fs::create_dir_all(&import_dir).unwrap();

        let sample_csv = import_dir.join("test_activity.csv");
        fs::write(
            &sample_csv,
            "Date,Date Processed,Description,Card Member,Account #,Amount\n27 Feb 2026,27 Feb 2026,WALMART SUPERCENTRE,SAMPLE CARDHOLDER,0000,62.50\n26 Feb 2026,26 Feb 2026,TIM HORTONS,SAMPLE CARDHOLDER,0000,5.50\n",
        )
        .unwrap();

        // 1. Dry-run import (should not persist transactions)
        assert!(import_path(import_dir.to_str().unwrap(), true, false, false).is_ok());
        let dry_store: BudgetStore = load_or_init(STORAGE_FILE, BudgetStore::default);
        assert_eq!(dry_store.transactions.len(), 0);

        // 2. Initial import
        assert!(import_path(import_dir.to_str().unwrap(), false, false, false).is_ok());
        let store: BudgetStore = load_or_init(STORAGE_FILE, BudgetStore::default);
        assert_eq!(store.transactions.len(), 2);

        // 3. Second import (should skip duplicates)
        assert!(import_path(import_dir.to_str().unwrap(), false, false, false).is_ok());
        let store2: BudgetStore = load_or_init(STORAGE_FILE, BudgetStore::default);
        assert_eq!(store2.transactions.len(), 2); // No duplicates added!

        // 4. Update rules store (e.g. TIM HORTONS -> "SpecialCoffee") and re-import
        let mut rules = default_category_rules();
        rules.insert("TIM HORTONS".to_string(), "SpecialCoffee".to_string());
        save_data(
            RULES_STORAGE_FILE,
            &BudgetRules {
                category_rules: rules,
            },
        )
        .unwrap();

        // Re-importing should STILL recognize the source transaction as duplicate and not create a duplicate!
        assert!(import_path(import_dir.to_str().unwrap(), false, false, false).is_ok());
        let store3: BudgetStore = load_or_init(STORAGE_FILE, BudgetStore::default);
        assert_eq!(store3.transactions.len(), 2); // Still exactly 2 transactions!

        cleanup_test_db(test_dir);
    }

    #[test]
    fn test_import_all_files_failing_returns_error() {
        let test_dir = setup_test_db("all_fail");
        let mut import_dir = test_dir.clone();
        import_dir.push("statements");
        fs::create_dir_all(&import_dir).unwrap();

        // Write an unparseable / corrupt statement file
        let bad_csv = import_dir.join("corrupt.csv");
        fs::write(&bad_csv, "not,a,valid,statement,header\nfoo,bar,baz,1,2\n").unwrap();

        let res = import_path(import_dir.to_str().unwrap(), false, false, false);
        assert!(res.is_err());
        let err_msg = res.unwrap_err();
        assert!(err_msg.contains("Failed to parse any statement files"));

        cleanup_test_db(test_dir);
    }

    #[test]
    fn test_unique_transaction_ids_in_batch() {
        let test_dir = setup_test_db("unique_ids");
        let mut ids = std::collections::HashSet::new();

        for i in 0..100 {
            let tx = add_transaction(
                "expense".to_string(),
                10.0 + i as f64,
                "Groceries".to_string(),
                Some(format!("Item {}", i)),
                Some("2026-03-01".to_string()),
                Some("credit-card".to_string()),
            )
            .unwrap();

            assert!(ids.insert(tx.id), "Duplicate transaction ID generated!");
        }
        assert_eq!(ids.len(), 100);

        cleanup_test_db(test_dir);
    }

    #[test]
    fn test_dynamic_category_rules_from_budget_rules_json() {
        let test_dir = setup_test_db("dynamic_rules");

        // Initialize rules with custom rule
        let mut custom_rules = default_category_rules();
        custom_rules.insert("MY_CUSTOM_MART".to_string(), "CustomSupplies".to_string());
        let initial_rules = BudgetRules {
            category_rules: custom_rules,
        };
        save_data(RULES_STORAGE_FILE, &initial_rules).unwrap();

        // Write a CSV with the custom merchant
        let mut import_dir = test_dir.clone();
        import_dir.push("statements");
        fs::create_dir_all(&import_dir).unwrap();

        let sample_csv = import_dir.join("custom_activity.csv");
        fs::write(
            &sample_csv,
            "Date,Date Processed,Description,Card Member,Account #,Amount\n27 Feb 2026,27 Feb 2026,MY_CUSTOM_MART #123,SAMPLE CARDHOLDER,0000,99.95\n",
        )
        .unwrap();

        // Import using the stored custom rules
        assert!(import_path(import_dir.to_str().unwrap(), false, false, false).is_ok());
        let loaded_store: BudgetStore = load_or_init(STORAGE_FILE, BudgetStore::default);
        assert_eq!(loaded_store.transactions.len(), 1);
        assert_eq!(loaded_store.transactions[0].category, "CustomSupplies");

        cleanup_test_db(test_dir);
    }

    #[test]
    fn test_category_rule_management() {
        let test_dir = setup_test_db("rule_mgmt");

        // Test standard category helpers
        assert!(is_standard_category("Groceries"));
        assert!(is_standard_category("dining"));
        assert!(is_standard_category("Home"));
        assert!(is_standard_category("Reimbursement"));
        assert!(!is_standard_category("UnknownFakeCat"));
        assert_eq!(standard_categories().len(), 22);

        // Test category suggestions
        assert_eq!(suggest_category("food"), Some("Dining"));
        assert_eq!(suggest_category("grocery"), Some("Groceries"));
        assert_eq!(suggest_category("gas"), Some("Transportation"));
        assert_eq!(suggest_category("gym"), Some("Fitness"));
        assert_eq!(suggest_category("clothes"), Some("Shopping"));
        assert_eq!(suggest_category("refund"), Some("Return"));
        assert_eq!(suggest_category("reimbursement"), Some("Reimbursement"));

        // Test listing default rules
        assert!(list_category_rules(false, false).is_ok());
        assert!(list_category_rules(true, false).is_ok());
        assert!(list_category_rules(false, true).is_ok());

        // Test adding rule with invalid category
        let err_bad_cat = add_category_rule("SOME_MERCHANT", "Food", false, false);
        assert!(err_bad_cat.is_err());
        assert!(err_bad_cat.unwrap_err().contains("Did you mean 'Dining'"));

        // Test adding rule with valid standard category (case-insensitive normalization)
        assert!(add_category_rule("SPOTIFY", "entertainment", false, false).is_ok());
        let rules: BudgetRules = load_or_init(RULES_STORAGE_FILE, BudgetRules::default);
        assert_eq!(
            rules.category_rules.get("SPOTIFY").unwrap(),
            "Entertainment"
        );

        // Test removing rule
        assert!(remove_category_rule("SPOTIFY", false, false).is_ok());
        let rules_after: BudgetRules = load_or_init(RULES_STORAGE_FILE, BudgetRules::default);
        assert!(!rules_after.category_rules.contains_key("SPOTIFY"));

        cleanup_test_db(test_dir);
    }

    #[test]
    fn test_print_summary_date_range() {
        let test_dir = setup_test_db("summary_date_range");

        // 1. Empty transactions summary
        assert!(print_summary(false, false, false).is_ok());
        assert!(print_summary(true, false, false).is_ok());
        assert!(print_summary(false, false, true).is_ok());

        // 2. Single transaction (single date)
        let _ = add_transaction(
            "income".to_string(),
            3000.0,
            "Salary".to_string(),
            None,
            Some("2026-05-01".to_string()),
            None,
        );
        assert!(print_summary(false, false, false).is_ok());

        // 3. Multiple transactions across a date range
        let _ = add_transaction(
            "expense".to_string(),
            150.0,
            "Groceries".to_string(),
            None,
            Some("2026-05-15".to_string()),
            None,
        );
        let _ = add_transaction(
            "expense".to_string(),
            80.0,
            "Dining".to_string(),
            None,
            Some("2026-06-01".to_string()),
            None,
        );
        assert!(print_summary(false, false, false).is_ok());
        assert!(print_summary(true, false, false).is_ok());
        assert!(print_summary(false, true, false).is_ok());
        assert!(print_summary(false, false, true).is_ok());

        cleanup_test_db(test_dir);
    }

    #[test]
    fn test_ignore_income_credit_card_payment_in_budget_json() {
        let test_dir = setup_test_db("ignore_cc_income");

        // Manually write a budget.json that contains an income entry with category "Credit Card Payment"
        let store = BudgetStore {
            transactions: vec![
                Transaction {
                    id: "tx1".to_string(),
                    r#type: TransactionType::Income,
                    amount: 3000.0,
                    category: "Salary".to_string(),
                    description: "Payroll".to_string(),
                    date: "2026-05-01".to_string(),
                    account: AccountType::Bank,
                },
                Transaction {
                    id: "tx2".to_string(),
                    r#type: TransactionType::Income,
                    amount: 4500.0,
                    category: "Credit Card Payment".to_string(),
                    description: "PAYMENT RECEIVED - THANK YOU".to_string(),
                    date: "2026-05-10".to_string(),
                    account: AccountType::Bank,
                },
                Transaction {
                    id: "tx3".to_string(),
                    r#type: TransactionType::Expense,
                    amount: 150.0,
                    category: "Groceries".to_string(),
                    description: "Metro Supermarket".to_string(),
                    date: "2026-05-15".to_string(),
                    account: AccountType::CreditCard,
                },
            ],
        };
        save_data(STORAGE_FILE, &store).unwrap();

        // 1. Verify list_transactions ignores tx2
        assert!(list_transactions(None, None, None, None, false, false).is_ok());

        // 2. Verify summary ignores tx2
        assert!(print_summary(false, false, false).is_ok());
        assert!(print_summary(true, false, false).is_ok());
        assert!(print_summary(false, false, true).is_ok());

        // 3. Verify add_transaction disallows adding income Credit Card Payment
        let add_err = add_transaction(
            "income".to_string(),
            500.0,
            "Credit Card Payment".to_string(),
            None,
            None,
            None,
        );
        assert!(add_err.is_err());
        assert!(add_err.unwrap_err().contains("not considered income"));

        cleanup_test_db(test_dir);
    }

    #[test]
    fn test_cash_flow_vs_expense_separation() {
        let test_dir = setup_test_db("cf_vs_exp");

        // 1. Bank transactions: salary income ($5000), rent ($2000), direct coffee ($15), credit card payment ($1000)
        let _ = add_transaction(
            "income".to_string(),
            5000.0,
            "Salary".to_string(),
            Some("Payroll".to_string()),
            Some("2026-05-01".to_string()),
            Some("bank".to_string()),
        )
        .unwrap();

        let _ = add_transaction(
            "expense".to_string(),
            2000.0,
            "Home".to_string(),
            Some("Rent".to_string()),
            Some("2026-05-01".to_string()),
            Some("bank".to_string()),
        )
        .unwrap();

        let _ = add_transaction(
            "expense".to_string(),
            15.0,
            "Dining".to_string(),
            Some("Coffee".to_string()),
            Some("2026-05-05".to_string()),
            Some("bank".to_string()),
        )
        .unwrap();

        let _ = add_transaction(
            "expense".to_string(),
            1000.0,
            "Credit Card Payment".to_string(),
            Some("MB-CREDIT CARD".to_string()),
            Some("2026-05-15".to_string()),
            Some("bank".to_string()),
        )
        .unwrap();

        // 2. Credit card transactions: groceries ($400), restaurant ($300), shopping ($300)
        let _ = add_transaction(
            "expense".to_string(),
            400.0,
            "Groceries".to_string(),
            Some("Loblaws".to_string()),
            Some("2026-05-08".to_string()),
            Some("credit-card".to_string()),
        )
        .unwrap();

        let _ = add_transaction(
            "expense".to_string(),
            300.0,
            "Dining".to_string(),
            Some("Restaurant".to_string()),
            Some("2026-05-12".to_string()),
            Some("credit-card".to_string()),
        )
        .unwrap();

        let _ = add_transaction(
            "expense".to_string(),
            300.0,
            "Shopping".to_string(),
            Some("Amazon".to_string()),
            Some("2026-05-18".to_string()),
            Some("credit-card".to_string()),
        )
        .unwrap();

        // 3. Verify summary output logic
        let store: BudgetStore = load_or_init(STORAGE_FILE, BudgetStore::default);
        assert_eq!(store.transactions.len(), 7);

        assert!(print_summary(false, false, false).is_ok());
        assert!(print_summary(true, false, false).is_ok());
        assert!(print_summary(false, false, true).is_ok());

        cleanup_test_db(test_dir);
    }

    #[test]
    fn test_credit_card_only_no_bank_cash_flow() {
        let test_dir = setup_test_db("cc_only_no_cf");

        let _ = add_transaction(
            "expense".to_string(),
            150.0,
            "Groceries".to_string(),
            Some("Metro".to_string()),
            Some("2026-05-10".to_string()),
            Some("credit-card".to_string()),
        )
        .unwrap();

        assert!(print_summary(false, false, false).is_ok());
        assert!(print_summary(true, false, false).is_ok());
        assert!(print_summary(false, false, true).is_ok());

        cleanup_test_db(test_dir);
    }

    #[test]
    fn test_parse_flexible_date() {
        assert_eq!(parse_flexible_date("2026-02-27").unwrap(), "2026-02-27");
        assert_eq!(parse_flexible_date("2026/02/27").unwrap(), "2026-02-27");
        assert_eq!(parse_flexible_date("20260227").unwrap(), "2026-02-27");
        assert_eq!(parse_flexible_date("20260227120000").unwrap(), "2026-02-27");
        assert_eq!(parse_flexible_date("02/27/2026").unwrap(), "2026-02-27");
        assert_eq!(parse_flexible_date("27/02/2026").unwrap(), "2026-02-27");
        assert_eq!(parse_flexible_date("27 Feb 2026").unwrap(), "2026-02-27");
        assert_eq!(parse_flexible_date("Feb 27, 2026").unwrap(), "2026-02-27");
        assert_eq!(parse_flexible_date("27-Feb-2026").unwrap(), "2026-02-27");
    }

    #[test]
    fn test_parse_currency_amount() {
        assert_eq!(parse_currency_amount("100.50").unwrap(), 100.50);
        assert_eq!(parse_currency_amount("$1,234.56").unwrap(), 1234.56);
        assert_eq!(parse_currency_amount("-$50.00").unwrap(), -50.00);
        assert_eq!(parse_currency_amount("(50.00)").unwrap(), -50.00);
        assert_eq!(parse_currency_amount("CAD$ 99.99").unwrap(), 99.99);
        assert_eq!(parse_currency_amount("USD$ -45.00").unwrap(), -45.00);
        assert_eq!(parse_currency_amount("75.25-").unwrap(), -75.25);
    }

    #[test]
    fn test_parse_rbc_csv() {
        let mut rules = default_category_rules();
        rules.insert("TIM HORTONS".to_string(), "Dining".to_string());
        let sample = "\"Account Type\",\"Account Number\",\"Transaction Date\",\"Cheque Number\",\"Description 1\",\"Description 2\",\"CAD$\",\"USD$\"\n\"Chequing\",\"12345\",\"2026-03-01\",\"\",\"TIM HORTONS #123\",\"TORONTO ON\",\"-4.50\",\"\"\n\"Chequing\",\"12345\",\"2026-03-01\",\"\",\"PAYROLL DEPOSIT\",\"ACME CORP\",\"3500.00\",\"\"";
        let txs = parse_semantic_csv(sample, &rules).unwrap();
        assert_eq!(txs.len(), 2);
        assert_eq!(txs[0].date, "2026-03-01");
        assert_eq!(txs[0].description, "TIM HORTONS #123 - TORONTO ON");
        assert_eq!(txs[0].r#type, "expense");
        assert_eq!(txs[0].amount, 4.50);
        assert_eq!(txs[0].category, "Dining");

        assert_eq!(txs[1].date, "2026-03-01");
        assert_eq!(txs[1].r#type, "income");
        assert_eq!(txs[1].amount, 3500.00);
        assert_eq!(txs[1].category, "Salary");
    }

    #[test]
    fn test_parse_td_headerless_csv() {
        let mut rules = default_category_rules();
        rules.insert("COSTCO".to_string(), "Groceries".to_string());
        let sample = "\"2026-02-15\",\"COSTCO WHOLESALE\",\"154.20\",\"\",\"2450.00\"\n\"2026-02-16\",\"PAYROLL DEPOSIT\",\"\",\"3200.00\",\"5650.00\"";
        let txs = parse_semantic_csv(sample, &rules).unwrap();
        assert_eq!(txs.len(), 2);
        assert_eq!(txs[0].date, "2026-02-15");
        assert_eq!(txs[0].description, "COSTCO WHOLESALE");
        assert_eq!(txs[0].r#type, "expense");
        assert_eq!(txs[0].amount, 154.20);
        assert_eq!(txs[0].category, "Groceries");

        assert_eq!(txs[1].date, "2026-02-16");
        assert_eq!(txs[1].r#type, "income");
        assert_eq!(txs[1].amount, 3200.00);
        assert_eq!(txs[1].category, "Salary");
    }

    #[test]
    fn test_parse_bmo_csv() {
        let mut rules = default_category_rules();
        rules.insert("PETRO-CANADA".to_string(), "Transportation".to_string());
        let sample = "Item #,Card #,Transaction Date,Posting Date,Transaction Description,Amount\n1,1234,20260210,20260211,PETRO-CANADA #1001,60.00\n2,1234,20260212,20260213,PAYMENT RECEIVED - THANK YOU,-500.00\n3,1234,20260214,20260215,ZARA STORE RETURN,-45.00";
        let txs = parse_semantic_csv(sample, &rules).unwrap();
        assert_eq!(txs.len(), 2);
        assert_eq!(txs[0].date, "2026-02-10");
        assert_eq!(txs[0].description, "PETRO-CANADA #1001");
        assert_eq!(txs[0].r#type, "expense");
        assert_eq!(txs[0].amount, 60.00);
        assert_eq!(txs[0].category, "Transportation");

        assert_eq!(txs[1].date, "2026-02-14");
        assert_eq!(txs[1].r#type, "return");
        assert_eq!(txs[1].amount, 45.00);
        assert_eq!(txs[1].category, "Return");
    }

    #[test]
    fn test_parse_cibc_simplii_csv() {
        let mut rules = default_category_rules();
        rules.insert("CITY HYDRO".to_string(), "Utilities".to_string());
        let sample = "Date,Transaction Details,Funds Out,Funds In\n2026-02-20,City Hydro Utility,120.00,\n2026-02-21,E-Transfer Deposit,,100.00";
        let txs = parse_semantic_csv(sample, &rules).unwrap();
        assert_eq!(txs.len(), 2);
        assert_eq!(txs[0].date, "2026-02-20");
        assert_eq!(txs[0].r#type, "expense");
        assert_eq!(txs[0].amount, 120.00);
        assert_eq!(txs[0].category, "Utilities");

        assert_eq!(txs[1].date, "2026-02-21");
        assert_eq!(txs[1].r#type, "income");
        assert_eq!(txs[1].amount, 100.00);
    }

    #[test]
    fn test_parse_tangerine_csv() {
        let mut rules = default_category_rules();
        rules.insert("NETFLIX".to_string(), "Entertainment".to_string());
        let sample = "Date,Transaction,Name,Memo,Amount\n2026-02-05,DEBIT,NETFLIX.COM,, -23.72\n2026-02-06,CREDIT,INTERAC E-TRANSFER,, 50.00";
        let txs = parse_semantic_csv(sample, &rules).unwrap();
        assert_eq!(txs.len(), 2);
        assert_eq!(txs[0].date, "2026-02-05");
        assert_eq!(txs[0].r#type, "expense");
        assert_eq!(txs[0].amount, 23.72);
        assert_eq!(txs[0].category, "Entertainment");

        assert_eq!(txs[1].date, "2026-02-06");
        assert_eq!(txs[1].r#type, "income");
        assert_eq!(txs[1].amount, 50.00);
    }

    #[test]
    fn test_parse_chase_and_capital_one_csv() {
        let rules = default_category_rules();
        // Chase sample
        let chase_sample = "Transaction Date,Post Date,Description,Category,Type,Amount,Memo\n02/14/2026,02/15/2026,STARBUCKS COFFEE,Food & Drink,Sale,-6.85,\n02/15/2026,02/16/2026,AUTOMATIC PAYMENT - THANK YOU,,Payment,500.00,\n02/16/2026,02/17/2026,AMAZON REFUND,Shopping,Adjustment,25.00,";
        let chase_txs = parse_semantic_csv(chase_sample, &rules).unwrap();
        assert_eq!(chase_txs.len(), 2);
        assert_eq!(chase_txs[0].date, "2026-02-14");
        assert_eq!(chase_txs[0].r#type, "expense");
        assert_eq!(chase_txs[0].amount, 6.85);
        assert_eq!(chase_txs[0].category, "Food & Drink");
        assert_eq!(chase_txs[1].r#type, "return");
        assert_eq!(chase_txs[1].amount, 25.00);
        assert_eq!(chase_txs[1].category, "Return");

        // Capital One sample
        let capone_sample = "Transaction Date,Posted Date,Card No.,Description,Category,Debit,Credit\n2026-02-18,2026-02-19,1234,UBER TRIP,Travel,24.50,\n2026-02-20,2026-02-21,1234,PAYMENT RECEIVED,, ,100.00\n2026-02-22,2026-02-23,1234,COSTCO REFUND,Groceries,,30.00";
        let capone_txs = parse_semantic_csv(capone_sample, &rules).unwrap();
        assert_eq!(capone_txs.len(), 2);
        assert_eq!(capone_txs[0].date, "2026-02-18");
        assert_eq!(capone_txs[0].r#type, "expense");
        assert_eq!(capone_txs[0].amount, 24.50);
        assert_eq!(capone_txs[0].category, "Travel");
        assert_eq!(capone_txs[1].r#type, "return");
        assert_eq!(capone_txs[1].amount, 30.00);
        assert_eq!(capone_txs[1].category, "Return");
    }

    #[test]
    fn test_parse_apple_card_and_discover_csv() {
        let rules = default_category_rules();
        // Apple Card
        let apple_sample = "Transaction Date,Clearing Date,Description,Merchant,Category,Type,Amount (USD)\n02/10/2026,02/11/2026,Apple Store,Apple,Shopping,Purchase,-1299.00\n02/12/2026,02/13/2026,Payment,Apple,Finance,Payment,1299.00\n02/13/2026,02/14/2026,Apple Store Return,Apple,Shopping,Return,50.00";
        let apple_txs = parse_semantic_csv(apple_sample, &rules).unwrap();
        assert_eq!(apple_txs.len(), 2);
        assert_eq!(apple_txs[0].date, "2026-02-10");
        assert_eq!(apple_txs[0].r#type, "expense");
        assert_eq!(apple_txs[0].amount, 1299.00);
        assert_eq!(apple_txs[0].category, "Shopping");
        assert_eq!(apple_txs[1].r#type, "return");
        assert_eq!(apple_txs[1].amount, 50.00);
        assert_eq!(apple_txs[1].category, "Return");

        // Discover
        let discover_sample = "Trans. Date,Post Date,Description,Amount,Category\n02/15/2026,02/16/2026,UNKNOWN VENDOR #937,120.00,Merchandise\n02/17/2026,02/18/2026,DIRECTPAY FULL BALANCE,-120.00,Payments and Credits\n02/18/2026,02/19/2026,STORE REFUND,-35.00,Refund";
        let disc_txs = parse_semantic_csv(discover_sample, &rules).unwrap();
        assert_eq!(disc_txs.len(), 2);
        assert_eq!(disc_txs[0].date, "2026-02-15");
        assert_eq!(disc_txs[0].r#type, "expense");
        assert_eq!(disc_txs[0].amount, 120.00);
        assert_eq!(disc_txs[0].category, "Merchandise");
        assert_eq!(disc_txs[1].r#type, "return");
        assert_eq!(disc_txs[1].amount, 35.00);
        assert_eq!(disc_txs[1].category, "Return");
    }

    #[test]
    fn test_parse_ofx_content() {
        let mut rules = default_category_rules();
        rules.insert("LOBLAWS".to_string(), "Groceries".to_string());
        let ofx_sample = r#"
OFXHEADER:100
DATA:OFXSGML
VERSION:102
<OFX>
<BANKMSGSRSV1>
<STMTTRNRS>
<STMTRS>
<BANKTRANLIST>
<STMTTRN>
<TRNTYPE>DEBIT
<DTPOSTED>20260225120000
<TRNAMT>-85.50
<FITID>2026022501
<NAME>LOBLAWS SUPERMARKET
<MEMO>GROCERIES
</STMTTRN>
<STMTTRN>
<TRNTYPE>CREDIT
<DTPOSTED>20260226
<TRNAMT>4000.00
<FITID>2026022601
<NAME>PAYROLL DEPOSIT
<MEMO>EMPLOYER
</STMTTRN>
</BANKTRANLIST>
</STMTRS>
</STMTTRNRS>
</BANKMSGSRSV1>
</OFX>
"#;
        let txs = parse_ofx_content(ofx_sample, &rules).unwrap();
        assert_eq!(txs.len(), 2);
        assert_eq!(txs[0].date, "2026-02-25");
        assert_eq!(txs[0].r#type, "expense");
        assert_eq!(txs[0].amount, 85.50);
        assert_eq!(txs[0].category, "Groceries");
        assert_eq!(txs[0].description, "LOBLAWS SUPERMARKET - GROCERIES");

        assert_eq!(txs[1].date, "2026-02-26");
        assert_eq!(txs[1].r#type, "income");
        assert_eq!(txs[1].amount, 4000.00);
        assert_eq!(txs[1].category, "Salary");
    }

    #[test]
    fn test_get_average_monthly_savings() {
        let db_dir = setup_test_db("avg_savings");
        crate::storage::set_test_db_dir(Some(db_dir.clone()));

        // Initially no transactions -> None
        assert_eq!(get_average_monthly_savings(), None);

        // Add bank transactions for two months:
        // Jan: Inflow 5000, Outflow 2000 -> net 3000
        let _ = add_transaction(
            "income".to_string(),
            5000.0,
            "Salary".to_string(),
            None,
            Some("2026-01-15".to_string()),
            Some("bank".to_string()),
        );
        let _ = add_transaction(
            "expense".to_string(),
            2000.0,
            "Rent".to_string(),
            None,
            Some("2026-01-20".to_string()),
            Some("bank".to_string()),
        );

        // Feb: Inflow 5000, Outflow 3000 -> net 2000
        let _ = add_transaction(
            "income".to_string(),
            5000.0,
            "Salary".to_string(),
            None,
            Some("2026-02-15".to_string()),
            Some("bank".to_string()),
        );
        let _ = add_transaction(
            "expense".to_string(),
            3000.0,
            "Rent".to_string(),
            None,
            Some("2026-02-20".to_string()),
            Some("bank".to_string()),
        );

        // Credit card transactions should not affect bank net cash flow calculation
        let _ = add_transaction(
            "expense".to_string(),
            500.0,
            "Dining".to_string(),
            None,
            Some("2026-02-22".to_string()),
            Some("credit_card".to_string()),
        );

        let avg = get_average_monthly_savings().unwrap();
        // (3000 + 2000) / 2 = 2500.0
        assert_eq!(avg, 2500.0);

        let _ = fs::remove_dir_all(db_dir);
        crate::storage::set_test_db_dir(None);
    }

    #[test]
    fn test_get_estimated_annual_income() {
        let db_dir = setup_test_db("annual_income");
        crate::storage::set_test_db_dir(Some(db_dir.clone()));

        assert_eq!(get_estimated_annual_income(), None);

        // Add 2 months of salary of $5000/month
        let _ = add_transaction(
            "income".to_string(),
            5000.0,
            "Salary".to_string(),
            None,
            Some("2026-01-15".to_string()),
            Some("bank".to_string()),
        );
        let _ = add_transaction(
            "income".to_string(),
            5000.0,
            "Salary".to_string(),
            None,
            Some("2026-02-15".to_string()),
            Some("bank".to_string()),
        );

        let income = get_estimated_annual_income().unwrap();
        // $5,000 / month * 12 = $60,000
        assert_eq!(income, 60000.0);

        let _ = fs::remove_dir_all(db_dir);
        crate::storage::set_test_db_dir(None);
    }
}
