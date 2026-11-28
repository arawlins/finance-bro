use crate::budget::STORAGE_FILE;
use crate::storage::{load_or_init, save_data};
use chrono::Local;
use comfy_table::Table;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransactionType {
    Income,
    Expense,
    Return,
}

impl TransactionType {
    pub fn as_str(&self) -> &'static str {
        match self {
            TransactionType::Income => "income",
            TransactionType::Expense => "expense",
            TransactionType::Return => "return",
        }
    }
}

impl std::fmt::Display for TransactionType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl std::str::FromStr for TransactionType {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "income" => Ok(TransactionType::Income),
            "expense" => Ok(TransactionType::Expense),
            "return" => Ok(TransactionType::Return),
            _ => Err("Type must be 'income', 'expense', or 'return'.".to_string()),
        }
    }
}

impl PartialEq<&str> for TransactionType {
    fn eq(&self, other: &&str) -> bool {
        self.as_str().eq_ignore_ascii_case(other.trim())
    }
}

impl PartialEq<TransactionType> for &str {
    fn eq(&self, other: &TransactionType) -> bool {
        other.as_str().eq_ignore_ascii_case(self.trim())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AccountType {
    #[default]
    #[serde(alias = "chequing", alias = "checking", alias = "savings")]
    Bank,
    #[serde(alias = "credit-card", alias = "credit", alias = "cc")]
    CreditCard,
}

impl std::str::FromStr for AccountType {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "bank" | "chequing" | "checking" | "savings" => Ok(AccountType::Bank),
            "credit_card" | "credit-card" | "credit" | "cc" => Ok(AccountType::CreditCard),
            other => Err(format!(
                "Invalid account type '{}'. Supported account types are 'bank' and 'credit-card'.",
                other
            )),
        }
    }
}

impl AccountType {
    pub fn as_str(&self) -> &'static str {
        match self {
            AccountType::Bank => "bank",
            AccountType::CreditCard => "credit_card",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            AccountType::Bank => "Bank",
            AccountType::CreditCard => "Credit Card",
        }
    }
}

impl std::fmt::Display for AccountType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl PartialEq<&str> for AccountType {
    fn eq(&self, other: &&str) -> bool {
        self.as_str().eq_ignore_ascii_case(other.trim())
    }
}

impl PartialEq<AccountType> for &str {
    fn eq(&self, other: &AccountType) -> bool {
        other.as_str().eq_ignore_ascii_case(self.trim())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub r#type: TransactionType,
    pub amount: f64,
    pub category: String,
    pub description: String,
    pub date: String, // YYYY-MM-DD
    #[serde(default)]
    pub account: AccountType,
}

#[derive(Debug, Clone)]
pub struct ParsedTransaction {
    pub date: String,
    pub r#type: String,
    pub amount: f64,
    pub category: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(transparent)]
pub struct BudgetStore {
    pub transactions: Vec<Transaction>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum BudgetStoreHelper {
    LegacyArray(Vec<Transaction>),
    Structured {
        #[serde(default)]
        transactions: Vec<Transaction>,
    },
}

impl<'de> Deserialize<'de> for BudgetStore {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let helper = BudgetStoreHelper::deserialize(deserializer)?;
        match helper {
            BudgetStoreHelper::LegacyArray(transactions) => Ok(BudgetStore { transactions }),
            BudgetStoreHelper::Structured { transactions } => Ok(BudgetStore { transactions }),
        }
    }
}

pub fn get_today_date() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn validate_date(date_str: &str) -> Result<(), String> {
    chrono::NaiveDate::parse_from_str(date_str, "%Y-%m-%d")
        .map(|_| ())
        .map_err(|_| "Invalid date format. Please use YYYY-MM-DD.".to_string())
}

pub fn parse_flexible_date(raw: &str) -> Result<String, String> {
    let clean = raw.trim().trim_matches(['"', '\'']);
    if clean.is_empty() {
        return Err("Empty date string".to_string());
    }

    // Try standard YYYY-MM-DD
    if chrono::NaiveDate::parse_from_str(clean, "%Y-%m-%d").is_ok() {
        return Ok(clean.to_string());
    }

    // If 8+ digit string starting with 20xx (e.g. OFX "20260225120000" or compact "20260225")
    if clean.len() >= 8 && clean.chars().take(8).all(|c| c.is_ascii_digit()) {
        let prefix = &clean[..8];
        if let Ok(d) = chrono::NaiveDate::parse_from_str(prefix, "%Y%m%d") {
            return Ok(d.format("%Y-%m-%d").to_string());
        }
    }

    // List of date formats to try
    let formats = [
        "%Y/%m/%d",
        "%m/%d/%Y",
        "%m-%d-%Y",
        "%d/%m/%Y",
        "%d-%m-%Y",
        "%d %b %Y",
        "%d-%b-%Y",
        "%b %d, %Y",
        "%b %d %Y",
        "%b-%d-%Y",
        "%d %B %Y",
        "%B %d, %Y",
        "%B %d %Y",
        "%Y %b %d",
        "%Y-%b-%d",
    ];

    for fmt in formats {
        if let Ok(d) = chrono::NaiveDate::parse_from_str(clean, fmt) {
            return Ok(d.format("%Y-%m-%d").to_string());
        }
    }

    // Try splitting with slash or dash and padding single digits
    // e.g. "2/5/2026" or "2026/2/5"
    let parts: Vec<&str> = clean.split(['/', '-', '.']).collect();
    if parts.len() == 3 {
        if let (Ok(p0), Ok(p1), Ok(p2)) = (
            parts[0].trim().parse::<u32>(),
            parts[1].trim().parse::<u32>(),
            parts[2].trim().parse::<i32>(),
        ) {
            // Case 1: YYYY/M/D
            if (2000..=2100).contains(&parts[0].trim().parse::<i32>().unwrap_or(0)) {
                let y = parts[0].trim().parse::<i32>().unwrap();
                let m = p1;
                let d = p2 as u32;
                if let Some(date_obj) = chrono::NaiveDate::from_ymd_opt(y, m, d) {
                    return Ok(date_obj.format("%Y-%m-%d").to_string());
                }
            }
            // Case 2: M/D/YYYY or D/M/YYYY
            if (2000..=2100).contains(&p2) {
                // If p0 > 12, it must be D/M/YYYY
                if p0 > 12 && p1 <= 12 {
                    if let Some(date_obj) = chrono::NaiveDate::from_ymd_opt(p2, p1, p0) {
                        return Ok(date_obj.format("%Y-%m-%d").to_string());
                    }
                }
                // Default to M/D/YYYY (standard in North American banking)
                if let Some(date_obj) = chrono::NaiveDate::from_ymd_opt(p2, p0, p1) {
                    return Ok(date_obj.format("%Y-%m-%d").to_string());
                }
                // Fallback to D/M/YYYY
                if let Some(date_obj) = chrono::NaiveDate::from_ymd_opt(p2, p1, p0) {
                    return Ok(date_obj.format("%Y-%m-%d").to_string());
                }
            }
        }
    }

    Err(format!("Could not parse date string '{}'", raw))
}

pub fn parse_currency_amount(raw: &str) -> Result<f64, String> {
    let mut clean = raw.trim().to_string();
    if clean.is_empty() {
        return Err("Empty amount".to_string());
    }

    // Check for parentheses indicating negative: (100.00) -> -100.00
    let mut is_negative = false;
    if clean.starts_with('(') && clean.ends_with(')') {
        is_negative = true;
        clean = clean[1..clean.len() - 1].to_string();
    }

    // Remove currencies and symbols
    clean = clean.replace(['$', ' ', ','], "");
    clean = clean.replace("CAD", "").replace("USD", "");

    // Check for trailing minus e.g. 50.00-
    if clean.ends_with('-') {
        is_negative = true;
        clean = clean[..clean.len() - 1].to_string();
    } else if clean.starts_with('-') {
        is_negative = true;
        clean = clean[1..].to_string();
    } else if clean.starts_with('+') {
        clean = clean[1..].to_string();
    }

    let val = clean
        .parse::<f64>()
        .map_err(|e| format!("Invalid currency number '{}': {}", raw, e))?;

    if is_negative {
        Ok(-val.abs())
    } else {
        Ok(val)
    }
}

pub fn add_transaction(
    tx_type: String,
    amount: f64,
    category: String,
    description: Option<String>,
    date: Option<String>,
    account: Option<String>,
) -> Result<Transaction, String> {
    if amount <= 0.0 {
        return Err("Amount must be a positive number greater than zero.".to_string());
    }

    let final_type: TransactionType = tx_type.parse()?;
    if final_type == TransactionType::Income
        && category.trim().eq_ignore_ascii_case("Credit Card Payment")
    {
        return Err(
            "Credit card payments are not considered income and cannot be added as income."
                .to_string(),
        );
    }

    let norm_account: AccountType = match account.as_deref() {
        Some(acc) => acc.parse()?,
        None => AccountType::Bank,
    };

    let final_date = match date {
        Some(d) => {
            validate_date(&d)?;
            d
        }
        None => get_today_date(),
    };

    static TX_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let now = chrono::Utc::now();
    let counter = TX_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let id = format!(
        "{}_{}_{}",
        now.timestamp_millis(),
        now.timestamp_subsec_nanos(),
        counter
    );

    let final_category = if category.trim().is_empty() && final_type == TransactionType::Return {
        "Return".to_string()
    } else {
        category.trim().to_string()
    };

    let new_tx = Transaction {
        id,
        r#type: final_type,
        amount,
        category: final_category,
        description: description.unwrap_or_default().trim().to_string(),
        date: final_date,
        account: norm_account,
    };

    let store: BudgetStore = load_or_init(STORAGE_FILE, BudgetStore::default);
    let mut db = crate::budget::db::BudgetDb::new()
        .map_err(|e| format!("Failed to initialize in-memory SQLite: {}", e))?;
    db.load_budget(&store)
        .map_err(|e| format!("Failed to load budget into SQLite: {}", e))?;
    db.add_transaction(&new_tx)
        .map_err(|e| format!("Failed to add transaction in SQLite: {}", e))?;
    let updated_store = db
        .dump_budget()
        .map_err(|e| format!("Failed to dump budget from SQLite: {}", e))?;

    save_data(STORAGE_FILE, &updated_store)
        .map_err(|e| format!("Failed to save transaction: {}", e))?;

    Ok(new_tx)
}

pub fn list_transactions(
    tx_type: Option<String>,
    category: Option<String>,
    account: Option<String>,
    limit: Option<usize>,
    json_output: bool,
    markdown_output: bool,
) -> Result<(), String> {
    let store: BudgetStore = load_or_init(STORAGE_FILE, BudgetStore::default);

    let norm_account_filter = account.as_ref().map(|acc| {
        let lower = acc.trim().to_lowercase();
        match lower.as_str() {
            "bank" | "chequing" | "checking" | "savings" => "bank".to_string(),
            "credit_card" | "credit-card" | "credit" | "cc" => "credit_card".to_string(),
            _ => lower,
        }
    });

    let mut db = crate::budget::db::BudgetDb::new()
        .map_err(|e| format!("Failed to initialize in-memory SQLite: {}", e))?;
    db.load_budget(&store)
        .map_err(|e| format!("Failed to load budget into SQLite: {}", e))?;

    let filtered = db
        .list_transactions(
            tx_type.as_deref(),
            category.as_deref(),
            norm_account_filter.as_deref(),
            limit,
        )
        .map_err(|e| format!("Failed to query transactions in SQLite: {}", e))?;

    if json_output {
        println!("{}", serde_json::to_string_pretty(&filtered).unwrap());
        return Ok(());
    }

    if markdown_output {
        if filtered.is_empty() {
            println!("No transactions found matching the filters.");
            return Ok(());
        }
        println!("| ID | Date | Account | Type | Category | Amount | Description |");
        println!("|---|---|---|---|---|---|---|");
        for t in &filtered {
            let amt_str = if t.r#type == TransactionType::Income
                || t.r#type == TransactionType::Return
                || t.category.eq_ignore_ascii_case("return")
            {
                format!("+${:.2}", t.amount)
            } else {
                format!("-${:.2}", t.amount)
            };
            let acc_str = t.account.display_name();
            let clean_desc = t.description.replace('|', "\\|");
            println!(
                "| `{}` | {} | {} | {} | {} | {} | {} |",
                t.id, t.date, acc_str, t.r#type, t.category, amt_str, clean_desc
            );
        }
        return Ok(());
    }

    if filtered.is_empty() {
        println!("No transactions found matching the filters.");
        return Ok(());
    }

    let mut table = Table::new();
    table.set_header(vec![
        "ID",
        "Date",
        "Account",
        "Type",
        "Category",
        "Amount",
        "Description",
    ]);

    for t in &filtered {
        let amt_str = if t.r#type == TransactionType::Income
            || t.r#type == TransactionType::Return
            || t.category.eq_ignore_ascii_case("return")
        {
            format!("+${:.2}", t.amount)
        } else {
            format!("-${:.2}", t.amount)
        };
        let acc_str = t.account.display_name();
        let type_str = t.r#type.to_string();
        table.add_row(vec![
            &t.id,
            &t.date,
            acc_str,
            &type_str,
            &t.category,
            &amt_str,
            &t.description,
        ]);
    }

    println!("{}", table);
    Ok(())
}
