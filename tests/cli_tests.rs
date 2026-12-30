use chrono::Datelike;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn get_bin_path() -> PathBuf {
    static BIN_PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    BIN_PATH
        .get_or_init(|| {
            let p = PathBuf::from(env!("CARGO_BIN_EXE_finance-bro"));
            fs::canonicalize(&p).unwrap_or(p)
        })
        .clone()
}

fn get_test_dir(test_name: &str) -> PathBuf {
    let mut dir = std::env::temp_dir();
    let unique_id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    dir.push(format!("finance_bro_cli_test_{}_{}", test_name, unique_id));
    let _ = fs::create_dir_all(&dir);
    dir
}

#[test]
fn test_cli_budget_lifecycle() {
    let test_dir = get_test_dir("budget_lifecycle");

    // 1. Add income transaction
    let output1 = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "income",
            "5000.0",
            "--category",
            "Salary",
            "--desc",
            "Monthly paycheck",
            "--date",
            "2026-05-01",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to run budget add");

    assert!(output1.status.success());
    let stdout1 = String::from_utf8_lossy(&output1.stdout);
    assert!(stdout1.contains("Salary"));
    assert!(stdout1.contains("5000.0"));

    // 2. Add expense transaction (omitting date and description to test default behavior)
    let output2 = Command::new(get_bin_path())
        .args(&["budget", "add", "expense", "1500.0", "--category", "Rent"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to run budget add");

    assert!(output2.status.success());
    let stdout2 = String::from_utf8_lossy(&output2.stdout);
    assert!(stdout2.contains("Rent"));
    assert!(stdout2.contains("1500.0"));

    // 3. List transactions using --json flag
    let output3 = Command::new(get_bin_path())
        .args(&["budget", "list", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to run budget list");

    assert!(output3.status.success());
    let stdout3 = String::from_utf8_lossy(&output3.stdout);

    // Parse list JSON array
    let txs: serde_json::Value =
        serde_json::from_str(&stdout3).expect("Failed to parse JSON response");
    let txs_array = txs
        .as_array()
        .expect("Expected a JSON array of transactions");
    assert_eq!(txs_array.len(), 2);

    // Verify fields (newest should be first)
    let expense_tx = &txs_array[0];
    assert_eq!(expense_tx["type"], "expense");
    assert_eq!(expense_tx["amount"], 1500.0);
    assert_eq!(expense_tx["category"], "Rent");
    assert_eq!(expense_tx["description"], "");
    // Date should be today's date formatted as YYYY-MM-DD
    let today_str = chrono::Local::now().format("%Y-%m-%d").to_string();
    assert_eq!(expense_tx["date"], today_str);

    let income_tx = &txs_array[1];
    assert_eq!(income_tx["type"], "income");
    assert_eq!(income_tx["amount"], 5000.0);
    assert_eq!(income_tx["category"], "Salary");
    assert_eq!(income_tx["description"], "Monthly paycheck");
    assert_eq!(income_tx["date"], "2026-05-01");

    // 4. Test category-specific list filtering
    let output4 = Command::new(get_bin_path())
        .args(&["budget", "list", "--category", "Rent", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to run filtered budget list");

    assert!(output4.status.success());
    let stdout4 = String::from_utf8_lossy(&output4.stdout);
    let filtered_txs: serde_json::Value = serde_json::from_str(&stdout4).unwrap();
    let filtered_array = filtered_txs.as_array().unwrap();
    assert_eq!(filtered_array.len(), 1);
    assert_eq!(filtered_array[0]["category"], "Rent");

    // 5. Test budget summary in --json format
    let output5 = Command::new(get_bin_path())
        .args(&["budget", "summary", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to run budget summary");

    assert!(output5.status.success());
    let stdout5 = String::from_utf8_lossy(&output5.stdout);
    let summary: serde_json::Value = serde_json::from_str(&stdout5).unwrap();
    assert_eq!(summary["total_income"], 5000.0);
    assert_eq!(summary["total_expenses"], 1500.0);
    assert_eq!(summary["net_balance"], 3500.0);
    assert_eq!(summary["expense_by_category"]["Rent"], 1500.0);
    assert_eq!(summary["start_date"], "2026-05-01");
    assert_eq!(summary["end_date"], today_str);
    assert_eq!(
        summary["date_range"],
        if "2026-05-01" == today_str {
            "2026-05-01".to_string()
        } else if "2026-05-01" < today_str.as_str() {
            format!("2026-05-01 to {}", today_str)
        } else {
            format!("{} to 2026-05-01", today_str)
        }
    );

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_invalid_args() {
    let test_dir = get_test_dir("invalid_args");

    // 1. Negative amount validation
    let output1 = Command::new(get_bin_path())
        .args(&["budget", "add", "income", "0.0", "--category", "Refund"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute invalid amount cmd");

    // Rust CLI command handles error cleanly but returns an error status
    assert!(!output1.status.success());
    let stderr1 = String::from_utf8_lossy(&output1.stderr);
    let stdout1 = String::from_utf8_lossy(&output1.stdout);
    let err_msg = format!("{}{}", stdout1, stderr1);
    assert!(err_msg.contains("Amount must be a positive number greater than zero."));

    // 2. Malformed date validation
    let output2 = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "income",
            "100.0",
            "--category",
            "Salary",
            "--date",
            "2026/05/01",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute invalid date cmd");

    assert!(!output2.status.success());
    let stderr2 = String::from_utf8_lossy(&output2.stderr);
    let stdout2 = String::from_utf8_lossy(&output2.stdout);
    let err_msg2 = format!("{}{}", stdout2, stderr2);
    assert!(err_msg2.contains("Invalid date format. Please use YYYY-MM-DD."));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_invest_compound() {
    // principal: 10000, monthly: 500, rate: 7.0, years: 10
    let output = Command::new(get_bin_path())
        .args(&[
            "invest",
            "compound",
            "--principal",
            "10000",
            "--monthly",
            "500",
            "--rate",
            "7.0",
            "--years",
            "10",
            "--json",
        ])
        .output()
        .expect("Failed to execute invest compound");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let points: serde_json::Value =
        serde_json::from_str(&stdout).expect("Failed to parse compound JSON");
    let points_array = points
        .as_array()
        .expect("Expected a list of compounding points");

    // Year 0 to 10 makes 11 entries
    assert_eq!(points_array.len(), 11);
    assert_eq!(points_array[0]["year"], 0);
    assert_eq!(points_array[0]["future_value"], 10000.0);
    assert_eq!(points_array[10]["year"], 10);
    assert!(points_array[10]["future_value"].as_f64().unwrap() > 10000.0);
}

#[test]
fn test_cli_invest_context_aware_simulation() {
    let test_dir = get_test_dir("invest_context_sim");

    // 1. Create a mock holdings CSV
    let csv_content = "Symbol,Description,Quantity,Market Value (CAD)\nVFV,Vanguard S&P 500,100,12000.00\nXIU,iShares S&P/TSX 60,200,8000.00\n";
    let csv_path = test_dir.join("holdings.csv");
    fs::write(&csv_path, csv_content).unwrap();

    // Run invest holdings to save portfolio snapshot (total CAD = 20,000.00)
    let holdings_output = Command::new(get_bin_path())
        .args(&["invest", "holdings", csv_path.to_str().unwrap()])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute invest holdings");
    assert!(holdings_output.status.success());

    // 2. Add bank transactions to establish a monthly savings surplus (e.g. 5000 - 3500 = 1500)
    let _ = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "income",
            "5000.0",
            "--category",
            "Salary",
            "--account",
            "bank",
            "--date",
            "2026-03-01",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to add income");

    let _ = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "expense",
            "3500.0",
            "--category",
            "Rent",
            "--account",
            "bank",
            "--date",
            "2026-03-05",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to add expense");

    // 3. Run invest compound using --use-portfolio and --use-savings
    let compound_output = Command::new(get_bin_path())
        .args(&[
            "invest",
            "compound",
            "--use-portfolio",
            "--use-savings",
            "--rate",
            "7.0",
            "--years",
            "10",
            "--json",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute invest compound");

    assert!(compound_output.status.success());
    let stdout = String::from_utf8_lossy(&compound_output.stdout);
    let points: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let points_array = points.as_array().unwrap();
    assert_eq!(points_array[0]["future_value"], 20000.0); // Uses portfolio 20000.0 as starting principal

    // 4. Test markdown output includes context annotations
    let md_output = Command::new(get_bin_path())
        .args(&[
            "invest",
            "compound",
            "--use-portfolio",
            "--use-savings",
            "--rate",
            "7.0",
            "--years",
            "10",
            "--markdown",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute invest compound --markdown");

    assert!(md_output.status.success());
    let md_stdout = String::from_utf8_lossy(&md_output.stdout);
    assert!(md_stdout.contains("imported portfolio"));
    assert!(md_stdout.contains("budget average monthly surplus"));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_invest_missing_data_errors() {
    let test_dir = get_test_dir("invest_missing_err");

    // Running compound without arguments and without database data should fail with descriptive error
    let output = Command::new(get_bin_path())
        .args(&["invest", "compound", "--rate", "7.0", "--years", "10"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to run invest compound");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Missing initial principal") || stderr.contains("Error"));
}

#[test]
fn test_cli_accounts_recommend() {
    // 1. High income Canadian prospect buyer
    let output1 = Command::new(get_bin_path())
        .args(&[
            "accounts",
            "recommend",
            "--income",
            "120000",
            "--age",
            "30",
            "--home-goal",
            "--json",
        ])
        .output()
        .expect("Failed to execute accounts recommend");

    assert!(output1.status.success());
    let stdout1 = String::from_utf8_lossy(&output1.stdout);
    let rec1: serde_json::Value = serde_json::from_str(&stdout1).unwrap();
    let priority_list1 = rec1["priority_list"].as_array().unwrap();
    assert_eq!(priority_list1.len(), 3);
    assert_eq!(priority_list1[0], "FHSA");
    assert_eq!(priority_list1[1], "TFSA");
    assert_eq!(priority_list1[2], "RRSP");

    // 2. Modest income Canadian no home goal
    let output2 = Command::new(get_bin_path())
        .args(&[
            "accounts",
            "recommend",
            "--income",
            "45000",
            "--age",
            "25",
            "--json",
        ])
        .output()
        .expect("Failed to execute accounts recommend");

    assert!(output2.status.success());
    let stdout2 = String::from_utf8_lossy(&output2.stdout);
    let rec2: serde_json::Value = serde_json::from_str(&stdout2).unwrap();
    let priority_list2 = rec2["priority_list"].as_array().unwrap();
    assert_eq!(priority_list2.len(), 2);
    assert_eq!(priority_list2[0], "TFSA");
    assert_eq!(priority_list2[1], "RRSP");

    // 3. High income recommendation (still prioritizes TFSA over RRSP)
    let output3 = Command::new(get_bin_path())
        .args(&[
            "accounts",
            "recommend",
            "--income",
            "120000",
            "--age",
            "30",
            "--json",
        ])
        .output()
        .expect("Failed to execute accounts recommend for high income");

    assert!(output3.status.success());
    let stdout3 = String::from_utf8_lossy(&output3.stdout);
    let rec3: serde_json::Value = serde_json::from_str(&stdout3).unwrap();
    assert_eq!(rec3["country"].as_str().unwrap(), "CA");
    let priority_list3 = rec3["priority_list"].as_array().unwrap();
    assert_eq!(priority_list3[0], "TFSA");
    assert_eq!(priority_list3[1], "RRSP");
}

#[test]
fn test_cli_invest_holdings() {
    let test_dir = get_test_dir("invest_holdings");
    let csv_path = test_dir.join("holdings.csv");

    // Write a mock CSV positions file
    let csv_content = "\
Symbol,Account Type,Description,Quantity,Market Value,Currency
XSP,TFSA,iShares Core S&P 500 Index ETF,100,5000.00,CAD
CASH,RRSP,Horizon High Interest Savings,200,2000.00,CAD
XYZ,TFSA,Niche Unknown Fund,50,1500.00,CAD
";
    fs::write(&csv_path, csv_content).expect("Failed to write mock CSV file");

    let output = Command::new(get_bin_path())
        .args(&["invest", "holdings", csv_path.to_str().unwrap()])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute invest holdings");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);

    // Check that Account Type is printed in the table
    assert!(stdout.contains("TFSA"));
    assert!(stdout.contains("RRSP"));

    // Check that Macro categories and Group categories are printed and nested properly
    assert!(stdout.contains("Macro: Growth"));
    assert!(stdout.contains("  ↳ Group: US"));
    assert!(stdout.contains("Macro: Safe"));
    assert!(stdout.contains("  ↳ Group: Cash"));
    assert!(stdout.contains("Macro: Unclassified"));
    assert!(stdout.contains("  ↳ Group: Unclassified (Other Equities)"));
    assert!(stdout.contains("XYZ [Unclassified]"));

    // Ensure they appear in the correct hierarchical/nested order
    let growth_idx = stdout.find("Macro: Growth").unwrap();
    let us_idx = stdout.find("  ↳ Group: US").unwrap();
    let safe_idx = stdout.find("Macro: Safe").unwrap();
    let cash_idx = stdout.find("  ↳ Group: Cash").unwrap();
    let unclassified_macro_idx = stdout.find("Macro: Unclassified").unwrap();
    let unclassified_gp_idx = stdout
        .find("  ↳ Group: Unclassified (Other Equities)")
        .unwrap();

    assert!(growth_idx < us_idx, "Growth macro must precede US subgroup");
    assert!(us_idx < safe_idx, "US subgroup must precede Safe macro");
    assert!(safe_idx < cash_idx, "Safe macro must precede Cash subgroup");
    assert!(
        cash_idx < unclassified_macro_idx,
        "Cash subgroup must precede Unclassified macro"
    );
    assert!(
        unclassified_macro_idx < unclassified_gp_idx,
        "Unclassified macro must precede Unclassified (Other Equities) subgroup"
    );

    // Verify investing.json stores actual_allocations keyed by holdings file date (mtime fallback here)
    let config_path = test_dir
        .join("users")
        .join("default")
        .join("investing.json");
    let config_str = fs::read_to_string(&config_path).expect("Failed to read investing.json");
    let config_json: serde_json::Value = serde_json::from_str(&config_str).unwrap();
    let today_str = chrono::Local::now().format("%Y-%m-%d").to_string();
    let today_alloc = &config_json["actual_allocations"][&today_str];
    assert_eq!(today_alloc["Macro: Growth"], 5000.0);
    assert_eq!(today_alloc["US"], 5000.0);
    assert_eq!(today_alloc["Macro: Safe"], 2000.0);
    assert_eq!(today_alloc["Cash"], 2000.0);
    assert_eq!(today_alloc["Macro: Unclassified"], 1500.0);
    assert_eq!(today_alloc["Unclassified (Other Equities)"], 1500.0);
    assert_eq!(today_alloc["Canadian"], 0.0);

    // Run a second holdings file with an explicit date in its filename and verify both dates exist
    let dated_csv_path = test_dir.join("holdings-report-2026-05-21.csv");
    fs::write(&dated_csv_path, csv_content).expect("Failed to write dated CSV file");
    let output2 = Command::new(get_bin_path())
        .args(&["invest", "holdings", dated_csv_path.to_str().unwrap()])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute invest holdings on dated file");
    assert!(output2.status.success());

    let config_str2 = fs::read_to_string(&config_path).expect("Failed to read investing.json");
    let config_json2: serde_json::Value = serde_json::from_str(&config_str2).unwrap();
    assert_eq!(config_json2["last_holdings_date"], "2026-05-21");
    assert_eq!(
        config_json2["actual_allocations"]["2026-05-21"]["Macro: Growth"],
        5000.0
    );
    assert_eq!(
        config_json2["actual_allocations"][&today_str]["Macro: Growth"],
        5000.0
    );

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_invest_holdings_completion_not_us() {
    let test_dir = get_test_dir("invest_completion_not_us");
    let csv_path = test_dir.join("holdings.csv");

    let csv_content = "\
Symbol,Account Type,Description,Quantity,Market Value,Currency
COMP1,TFSA,Completion Index Fund,10,1000.00,CAD
";
    fs::write(&csv_path, csv_content).expect("Failed to write mock CSV file");

    let output = Command::new(get_bin_path())
        .args(&["invest", "holdings", csv_path.to_str().unwrap(), "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute invest holdings");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let positions = parsed["positions"].as_array().unwrap();
    assert_eq!(positions.len(), 1);
    assert_ne!(positions[0]["subgroup"], "US");
    assert_eq!(positions[0]["subgroup"], "Unclassified (Other Equities)");

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_invest_holdings_explicit_currency_and_fx_rate() {
    let test_dir = get_test_dir("invest_holdings_fx");
    let csv_path = test_dir.join("holdings_fx.csv");

    // USD position and CAD position
    let csv_content = "\
Symbol,Account Type,Description,Quantity,Market Value,Currency
VOO,TFSA,Vanguard S&P 500 ETF,10,4000.00,USD
XIU,TFSA,iShares S&P/TSX 60 ETF,100,3500.00,CAD
";
    fs::write(&csv_path, csv_content).expect("Failed to write mock CSV file");

    let output = Command::new(get_bin_path())
        .args(&[
            "invest",
            "holdings",
            csv_path.to_str().unwrap(),
            "--fx-rate",
            "1.40",
            "--json",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute invest holdings with custom fx-rate");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let val: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["fx_rate_applied"].as_f64().unwrap(), 1.40);
    // VOO: 4000.00 * 1.40 = 5600.00 CAD
    // XIU: 3500.00 * 1.00 = 3500.00 CAD
    // Total = 9100.00 CAD
    assert_eq!(val["total_portfolio_value_cad"].as_f64().unwrap(), 9100.00);

    let positions = val["positions"].as_array().unwrap();
    let voo_pos = positions.iter().find(|p| p["symbol"] == "VOO").unwrap();
    assert_eq!(voo_pos["original_currency"].as_str().unwrap(), "USD");
    assert_eq!(voo_pos["original_market_value"].as_f64().unwrap(), 4000.00);
    assert_eq!(voo_pos["fx_rate_applied"].as_f64().unwrap(), 1.40);
    assert_eq!(voo_pos["market_value_cad"].as_f64().unwrap(), 5600.00);

    let xiu_pos = positions.iter().find(|p| p["symbol"] == "XIU").unwrap();
    assert_eq!(xiu_pos["original_currency"].as_str().unwrap(), "CAD");
    assert_eq!(xiu_pos["original_market_value"].as_f64().unwrap(), 3500.00);
    assert_eq!(xiu_pos["fx_rate_applied"].as_f64().unwrap(), 1.00);
    assert_eq!(xiu_pos["market_value_cad"].as_f64().unwrap(), 3500.00);

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_invest_holdings_targets() {
    let test_dir = get_test_dir("invest_holdings_targets");
    let csv_path = test_dir.join("holdings.csv");

    // Write a mock CSV positions file
    let csv_content = "\
Symbol,Account Type,Description,Quantity,Market Value,Currency
XSP,TFSA,iShares Core S&P 500 Index ETF,100,5000.00,CAD
CASH,RRSP,Horizon High Interest Savings,200,2000.00,CAD
";
    fs::write(&csv_path, csv_content).expect("Failed to write mock CSV file");

    // 1. Run default ASCII output
    let output = Command::new(get_bin_path())
        .args(&["invest", "holdings", csv_path.to_str().unwrap()])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute invest holdings");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);

    // Verify ASCII summary table columns
    assert!(stdout.contains("Target %"));
    assert!(stdout.contains("Variance %"));
    assert!(stdout.contains("Macro: Growth"));
    assert!(stdout.contains("60.0%"));
    assert!(stdout.contains("+11.4%"));
    assert!(stdout.contains("Macro: Safe"));
    assert!(stdout.contains("40.0%"));
    assert!(stdout.contains("-11.4%"));

    // 2. Run JSON output
    let output_json = Command::new(get_bin_path())
        .args(&["invest", "holdings", csv_path.to_str().unwrap(), "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute invest holdings --json");

    assert!(output_json.status.success());
    let stdout_json = String::from_utf8_lossy(&output_json.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout_json).expect("Failed to parse JSON response");

    let summary = parsed["allocation_summary"]
        .as_array()
        .expect("allocation_summary must be an array");
    // Verify first is Macro: Growth
    let growth_summary = summary
        .iter()
        .find(|x| x["name"] == "Macro: Growth")
        .expect("Macro: Growth not found");
    assert!((growth_summary["actual_pct"].as_f64().unwrap() - 71.42).abs() < 0.1);
    assert_eq!(growth_summary["target_pct"], 60.0);
    assert!((growth_summary["variance_pct"].as_f64().unwrap() - 11.42).abs() < 0.1);
    assert_eq!(growth_summary["category_type"], "macro");

    // Verify Safe
    let safe_summary = summary
        .iter()
        .find(|x| x["name"] == "Macro: Safe")
        .expect("Macro: Safe not found");
    assert!((safe_summary["actual_pct"].as_f64().unwrap() - 28.57).abs() < 0.1);
    assert_eq!(safe_summary["target_pct"], 40.0);
    assert!((safe_summary["variance_pct"].as_f64().unwrap() - (-11.42)).abs() < 0.1);
    assert_eq!(safe_summary["category_type"], "macro");

    // 3. Run Markdown output
    let output_md = Command::new(get_bin_path())
        .args(&[
            "invest",
            "holdings",
            csv_path.to_str().unwrap(),
            "--markdown",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute invest holdings --markdown");

    assert!(output_md.status.success());
    let stdout_md = String::from_utf8_lossy(&output_md.stdout);
    assert!(stdout_md
        .contains("| Asset Class / Group | Value (CAD) | Allocation % | Target % | Variance % |"));
    assert!(stdout_md
        .contains("| **Macro: Growth** | **$5000.00** | **71.4%** | **60.0%** | **+11.4%** |"));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_invest_holdings_sum_warning() {
    let test_dir = get_test_dir("invest_holdings_warning");
    let csv_path = test_dir.join("holdings.csv");
    let config_dir = test_dir.join("users").join("default");
    let _ = fs::create_dir_all(&config_dir);
    let config_path = config_dir.join("investing.json");

    // Write mock CSV positions file
    let csv_content = "\
Symbol,Account Type,Description,Quantity,Market Value,Currency
XSP,TFSA,iShares Core S&P 500 Index ETF,100,5000.00,CAD
CASH,RRSP,Horizon High Interest Savings,200,2000.00,CAD
";
    fs::write(&csv_path, csv_content).expect("Failed to write mock CSV file");

    // Write a mock config with incorrect target sums
    let config_content = "\
{
  \"holdings_overrides\": {},
  \"target_allocations\": {
    \"Macro: Growth\": 50.0,
    \"Macro: Safe\": 40.0,
    \"US\": 20.0,
    \"Cash\": 70.0
  }
}
";
    fs::write(&config_path, config_content).expect("Failed to write mock config");

    // Run invest holdings
    let output = Command::new(get_bin_path())
        .args(&["invest", "holdings", csv_path.to_str().unwrap()])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute invest holdings with warnings");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);

    // Verify ASCII warning logs
    assert!(stdout
        .contains("⚠️ Warning: The sum of Macro target allocations (90.0%) does not equal 100%!"));
    assert!(stdout
        .contains("⚠️ Warning: The sum of Group target allocations (90.0%) does not equal 100%!"));

    // Run JSON mode to verify warnings array
    let output_json = Command::new(get_bin_path())
        .args(&["invest", "holdings", csv_path.to_str().unwrap(), "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute invest holdings --json with warnings");

    assert!(output_json.status.success());
    let stdout_json = String::from_utf8_lossy(&output_json.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout_json).unwrap();
    let warnings = parsed["warnings"]
        .as_array()
        .expect("warnings must be an array");
    assert_eq!(warnings.len(), 2);
    assert!(warnings[0]
        .as_str()
        .unwrap()
        .contains("Macro target allocations (90.0%)"));
    assert!(warnings[1]
        .as_str()
        .unwrap()
        .contains("Group target allocations (90.0%)"));

    // Run Markdown mode to verify warning markdown alert block
    let output_md = Command::new(get_bin_path())
        .args(&[
            "invest",
            "holdings",
            csv_path.to_str().unwrap(),
            "--markdown",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute invest holdings --markdown with warnings");

    assert!(output_md.status.success());
    let stdout_md = String::from_utf8_lossy(&output_md.stdout);
    assert!(stdout_md.contains("> [!WARNING]"));
    assert!(stdout_md.contains("Macro target allocations (90.0%)"));
    assert!(stdout_md.contains("Group target allocations (90.0%)"));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_markdown_flag() {
    let test_dir = get_test_dir("markdown_flag");

    // 1. Add some transactions so we can test budget listing and summary in markdown
    let _ = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "income",
            "5000.0",
            "--category",
            "Salary",
            "--desc",
            "Job paycheck",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    let _ = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "expense",
            "1200.0",
            "--category",
            "Rent",
            "--desc",
            "Apartment rent",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    // 2. Verify budget list with --markdown
    let output_list = Command::new(get_bin_path())
        .args(&["budget", "list", "--markdown"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute budget list --markdown");

    assert!(output_list.status.success());
    let stdout_list = String::from_utf8_lossy(&output_list.stdout);
    assert!(
        stdout_list.contains("| ID | Date | Account | Type | Category | Amount | Description |")
    );
    assert!(stdout_list.contains("Salary"));
    assert!(stdout_list.contains("Rent"));

    // 3. Verify budget summary with --markdown
    let output_summary = Command::new(get_bin_path())
        .args(&["budget", "summary", "--markdown"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute budget summary --markdown");

    assert!(output_summary.status.success());
    let stdout_summary = String::from_utf8_lossy(&output_summary.stdout);
    assert!(stdout_summary.contains("| Metric | Value |"));
    assert!(stdout_summary.contains("Date Range"));
    assert!(stdout_summary.contains("Bank Inflow"));
    assert!(stdout_summary.contains("Total Expenses"));
    assert!(stdout_summary.contains("Net Cash Flow"));
    assert!(stdout_summary.contains("### Expenses by Category"));

    // 4. Verify invest compound with --markdown
    let output_compound = Command::new(get_bin_path())
        .args(&[
            "invest",
            "compound",
            "--principal",
            "1000",
            "--monthly",
            "100",
            "--rate",
            "5.0",
            "--years",
            "5",
            "--markdown",
        ])
        .output()
        .expect("Failed to execute invest compound --markdown");

    assert!(output_compound.status.success());
    let stdout_compound = String::from_utf8_lossy(&output_compound.stdout);
    assert!(stdout_compound.contains("# Compound Growth Simulation"));
    assert!(stdout_compound.contains("## Summary"));
    assert!(stdout_compound.contains("## Growth Timeline"));
    assert!(stdout_compound.contains("| Year | Contributions | Interest Earned | Future Value |"));

    // 5. Verify accounts recommend with --markdown
    let output_rec = Command::new(get_bin_path())
        .args(&[
            "accounts",
            "recommend",
            "--income",
            "80000",
            "--age",
            "25",
            "--markdown",
        ])
        .output()
        .expect("Failed to execute accounts recommend --markdown");

    assert!(output_rec.status.success());
    let stdout_rec = String::from_utf8_lossy(&output_rec.stdout);
    assert!(stdout_rec.contains("# Savings Vehicle Priority Plan"));
    assert!(stdout_rec.contains("## Summary Metrics"));
    assert!(stdout_rec.contains("## Prioritization Flowchart"));
    assert!(stdout_rec.contains("## Advisor Rationale"));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_accounts_tfsa_interactive() {
    let test_dir = get_test_dir("accounts_tfsa_interactive");

    // We will spawn the child process with piped stdin and stdout
    let mut child = Command::new(get_bin_path())
        .args(&["accounts", "tfsa"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("Failed to spawn accounts tfsa command");

    // Write input to child's stdin (contributions so far = 15000)
    {
        use std::io::Write;
        let mut stdin = child.stdin.take().expect("Failed to open stdin");
        stdin
            .write_all(b"15000\n")
            .expect("Failed to write to stdin");
    }

    let output = child.wait_with_output().expect("Failed to read output");
    assert!(output.status.success());

    let stdout = String::from_utf8_lossy(&output.stdout);

    // Check prompts and confirmations
    assert!(stdout.contains("Enter your total TFSA contributions so far"));
    assert!(stdout.contains("Contributions saved"));

    // Check calculations (default birth year 2004 -> $33,500 TFSA room in 2026)
    assert!(stdout.contains("33500.00"));
    assert!(stdout.contains("18500.00"));

    // Verify accounts.json exists in user partition
    let accounts_json_path = test_dir.join("users").join("default").join("accounts.json");
    assert!(accounts_json_path.exists());
    let accounts_json_content =
        fs::read_to_string(&accounts_json_path).expect("Failed to read accounts.json");
    let profile: serde_json::Value =
        serde_json::from_str(&accounts_json_content).expect("Failed to parse accounts.json");
    assert_eq!(profile["contributions_so_far"], 15000.0);

    // Now test --json flag
    let json_output = Command::new(get_bin_path())
        .args(&["--json", "accounts", "tfsa"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to run accounts tfsa --json");

    assert!(json_output.status.success());
    let stdout_json = String::from_utf8_lossy(&json_output.stdout);
    let parsed_json: serde_json::Value =
        serde_json::from_str(&stdout_json).expect("Failed to parse JSON stdout");
    assert_eq!(parsed_json["birth_year"], 2004);
    assert_eq!(parsed_json["total_room"], 33500.0);
    assert_eq!(parsed_json["contributions_so_far"], 15000.0);
    assert_eq!(parsed_json["remaining_room"], 18500.0);

    // Now test --markdown flag
    let md_output = Command::new(get_bin_path())
        .args(&["--markdown", "accounts", "tfsa"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to run accounts tfsa --markdown");

    assert!(md_output.status.success());
    let stdout_md = String::from_utf8_lossy(&md_output.stdout);
    assert!(stdout_md.contains("# TFSA Contribution Room Summary"));
    assert!(stdout_md.contains("Birth Year:** 2004"));
    assert!(stdout_md.contains("Total TFSA Contribution Room:** $33500.00"));
    assert!(stdout_md.contains("Total Contributed So Far:** $15000.00"));
    assert!(stdout_md.contains("Remaining TFSA Contribution Room:** $18500.00"));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_accounts_rrsp_interactive() {
    let test_dir = get_test_dir("accounts_rrsp_interactive");

    let mut child = Command::new(get_bin_path())
        .args(&["accounts", "rrsp"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("Failed to spawn accounts rrsp command");

    {
        use std::io::Write;
        let mut stdin = child.stdin.take().expect("Failed to open stdin");
        stdin
            .write_all(b"25000\n10000\n")
            .expect("Failed to write to stdin");
    }

    let output = child.wait_with_output().expect("Failed to read output");
    assert!(output.status.success());

    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(stdout.contains("Enter your RRSP contribution room for the current year"));
    assert!(stdout.contains("RRSP contribution room saved"));
    assert!(stdout.contains("Enter your RRSP contributions made so far this year"));
    assert!(stdout.contains("Contributions saved"));
    assert!(stdout.contains("15000.00"));

    let accounts_json_path = test_dir.join("users").join("default").join("accounts.json");
    assert!(accounts_json_path.exists());
    let accounts_json_content =
        fs::read_to_string(&accounts_json_path).expect("Failed to read accounts.json");
    let profile: serde_json::Value =
        serde_json::from_str(&accounts_json_content).expect("Failed to parse accounts.json");
    assert_eq!(profile["rrsp_room_current_year"], 25000.0);
    assert_eq!(profile["rrsp_contributions_so_far"], 10000.0);

    let json_output = Command::new(get_bin_path())
        .args(&["--json", "accounts", "rrsp"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to run accounts rrsp --json");

    assert!(json_output.status.success());
    let stdout_json = String::from_utf8_lossy(&json_output.stdout);
    let parsed_json: serde_json::Value =
        serde_json::from_str(&stdout_json).expect("Failed to parse JSON stdout");
    assert_eq!(parsed_json["rrsp_room_current_year"], 25000.0);
    assert_eq!(parsed_json["rrsp_contributions_so_far"], 10000.0);
    assert_eq!(parsed_json["remaining_room"], 15000.0);

    let md_output = Command::new(get_bin_path())
        .args(&["--markdown", "accounts", "rrsp"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to run accounts rrsp --markdown");

    assert!(md_output.status.success());
    let stdout_md = String::from_utf8_lossy(&md_output.stdout);
    assert!(stdout_md.contains("# RRSP Contribution Room Summary"));
    assert!(stdout_md.contains("RRSP Room for Current Year:** $25000.00"));
    assert!(stdout_md.contains("Total Contributed So Far:** $10000.00"));
    assert!(stdout_md.contains("Remaining RRSP Contribution Room:** $15000.00"));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_accounts_add_contributions() {
    let test_dir = get_test_dir("accounts_add_contributions");

    let mut tfsa_child = Command::new(get_bin_path())
        .args(&["accounts", "tfsa"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        let mut stdin = tfsa_child.stdin.take().unwrap();
        stdin.write_all(b"5000\n").unwrap();
    }
    assert!(tfsa_child.wait().unwrap().success());

    let mut rrsp_child = Command::new(get_bin_path())
        .args(&["accounts", "rrsp"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        let mut stdin = rrsp_child.stdin.take().unwrap();
        stdin.write_all(b"10000\n2000\n").unwrap();
    }
    assert!(rrsp_child.wait().unwrap().success());

    let tfsa_add_output = Command::new(get_bin_path())
        .args(&["accounts", "tfsa", "--add", "1500"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(tfsa_add_output.status.success());
    let tfsa_stdout = String::from_utf8_lossy(&tfsa_add_output.stdout);
    assert!(tfsa_stdout.contains("Added $1500.00 to TFSA contributions"));
    assert!(tfsa_stdout.contains("New total contributions: $6500.00"));

    let rrsp_add_output = Command::new(get_bin_path())
        .args(&["accounts", "rrsp", "--add", "3000"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(rrsp_add_output.status.success());
    let rrsp_stdout = String::from_utf8_lossy(&rrsp_add_output.stdout);
    assert!(rrsp_stdout.contains("Added $3000.00 to RRSP contributions"));
    assert!(rrsp_stdout.contains("New total contributions: $5000.00"));

    let accounts_json_path = test_dir.join("users").join("default").join("accounts.json");
    let content = fs::read_to_string(&accounts_json_path).unwrap();
    let profile: serde_json::Value = serde_json::from_str(&content).unwrap();
    assert_eq!(profile["contributions_so_far"], 6500.0);
    assert_eq!(profile["rrsp_contributions_so_far"], 5000.0);

    let tfsa_json_output = Command::new(get_bin_path())
        .args(&["--json", "accounts", "tfsa", "--add", "500"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(tfsa_json_output.status.success());
    let tfsa_json_stdout = String::from_utf8_lossy(&tfsa_json_output.stdout);
    let parsed_tfsa: serde_json::Value = serde_json::from_str(&tfsa_json_stdout).unwrap();
    assert_eq!(parsed_tfsa["contributions_so_far"], 7000.0);

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_accounts_withdraw_contributions() {
    let test_dir = get_test_dir("accounts_withdraw_contributions");

    let mut tfsa_child = Command::new(get_bin_path())
        .args(&["accounts", "tfsa"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        let mut stdin = tfsa_child.stdin.take().unwrap();
        stdin.write_all(b"5000\n").unwrap();
    }
    assert!(tfsa_child.wait().unwrap().success());

    let mut rrsp_child = Command::new(get_bin_path())
        .args(&["accounts", "rrsp"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        let mut stdin = rrsp_child.stdin.take().unwrap();
        stdin.write_all(b"10000\n2000\n").unwrap();
    }
    assert!(rrsp_child.wait().unwrap().success());

    let tfsa_withdraw_output = Command::new(get_bin_path())
        .args(&["accounts", "tfsa", "--withdraw", "1500"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(tfsa_withdraw_output.status.success());
    let tfsa_stdout = String::from_utf8_lossy(&tfsa_withdraw_output.stdout);
    assert!(tfsa_stdout.contains("Recorded TFSA withdrawal of $1500.00"));
    assert!(tfsa_stdout.contains("Total contributions remain $5000.00"));
    assert!(tfsa_stdout
        .contains("TFSA withdrawal room is officially added back in the following calendar year"));

    let rrsp_withdraw_output = Command::new(get_bin_path())
        .args(&["accounts", "rrsp", "--withdraw", "500"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(rrsp_withdraw_output.status.success());
    let rrsp_stdout = String::from_utf8_lossy(&rrsp_withdraw_output.stdout);
    assert!(rrsp_stdout.contains("Recorded RRSP withdrawal of $500.00"));
    assert!(rrsp_stdout.contains("Total contributions remain $2000.00"));
    assert!(rrsp_stdout.contains("RRSP contribution room is lost permanently upon withdrawal"));

    let accounts_json_path = test_dir.join("users").join("default").join("accounts.json");
    let content = fs::read_to_string(&accounts_json_path).unwrap();
    let profile: serde_json::Value = serde_json::from_str(&content).unwrap();
    assert_eq!(profile["contributions_so_far"], 5000.0);
    assert_eq!(profile["rrsp_contributions_so_far"], 2000.0);
    assert_eq!(
        profile["tfsa_withdrawals_by_year"][chrono::Local::now().year().to_string()],
        1500.0
    );
    assert_eq!(profile["rrsp_withdrawals_so_far"], 500.0);

    let tfsa_json_output = Command::new(get_bin_path())
        .args(&["--json", "accounts", "tfsa", "--withdraw", "500"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(tfsa_json_output.status.success());
    let tfsa_json_stdout = String::from_utf8_lossy(&tfsa_json_output.stdout);
    let parsed_tfsa: serde_json::Value = serde_json::from_str(&tfsa_json_stdout).unwrap();
    assert_eq!(parsed_tfsa["contributions_so_far"], 5000.0);

    let tfsa_err_output = Command::new(get_bin_path())
        .args(&["accounts", "tfsa", "--withdraw", "5000"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(!tfsa_err_output.status.success());
    let tfsa_err_stderr = String::from_utf8_lossy(&tfsa_err_output.stderr);
    let tfsa_err_stdout = String::from_utf8_lossy(&tfsa_err_output.stdout);
    assert!(format!("{}{}", tfsa_err_stdout, tfsa_err_stderr).contains("Cannot withdraw"));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_investing_config_is_user_scoped() {
    let test_dir = get_test_dir("user_scoped_investing_config");
    let output = Command::new(get_bin_path())
        .args(&["--user", "alice", "budget", "list", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(test_dir.join("users/alice/investing.json").exists());
    assert!(!test_dir.join("investing.json").exists());
    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_user_profile_creation_and_switching() {
    let test_dir = get_test_dir("user_profile_switching");

    // 1. Run command for user Alice
    let alice_out = Command::new(get_bin_path())
        .args(&[
            "--user",
            "alice",
            "budget",
            "add",
            "income",
            "3000.0",
            "--category",
            "Consulting",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(alice_out.status.success());

    // 2. Run command for user Bob
    let bob_out = Command::new(get_bin_path())
        .args(&[
            "--user",
            "bob",
            "budget",
            "add",
            "income",
            "4500.0",
            "--category",
            "Design",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(bob_out.status.success());

    // Verify user partition directories exist
    let alice_budget = test_dir.join("users").join("alice").join("budget.json");
    let bob_budget = test_dir.join("users").join("bob").join("budget.json");
    assert!(alice_budget.exists());
    assert!(bob_budget.exists());

    // Verify profile registry
    let registry_path = test_dir.join("profiles.json");
    assert!(registry_path.exists());
    let reg_content = fs::read_to_string(&registry_path).unwrap();
    let registry: serde_json::Value = serde_json::from_str(&reg_content).unwrap();
    assert!(registry["profiles"].get("alice").is_some());
    assert!(registry["profiles"].get("bob").is_some());

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_user_profile_sanitization() {
    let test_dir = get_test_dir("user_profile_sanitization");

    // Test path traversal attempt
    let err_out = Command::new(get_bin_path())
        .args(&["--user", "../hacker", "budget", "summary"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(!err_out.status.success());
    let err_msg = format!(
        "{}{}",
        String::from_utf8_lossy(&err_out.stdout),
        String::from_utf8_lossy(&err_out.stderr)
    );
    assert!(err_msg.contains("path traversal"));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_global_birth_year_option() {
    let test_dir = get_test_dir("global_birth_year");

    let out = Command::new("cargo")
        .args(&[
            "run", "--", "-b", "1992", "--json", "accounts", "tfsa", "-c", "20000",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let json_val: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(json_val["birth_year"], 1992);
    assert_eq!(json_val["contributions_so_far"], 20000.0);

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_accounts_non_interactive_rrsp() {
    let test_dir = get_test_dir("non_interactive_rrsp");

    let out = Command::new("cargo")
        .args(&[
            "run", "--", "--json", "accounts", "rrsp", "-r", "30000", "-c", "12000",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let json_val: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(json_val["rrsp_room_current_year"], 30000.0);
    assert_eq!(json_val["rrsp_contributions_so_far"], 12000.0);
    assert_eq!(json_val["remaining_room"], 18000.0);

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_install_project() {
    let test_dir = get_test_dir("install_project");
    let bin_path = get_bin_path();

    // 1. Run in empty directory: should not install to non-existent LLM directories
    let out_empty = Command::new(&bin_path)
        .current_dir(&test_dir)
        .args(&["install", "--project"])
        .output()
        .unwrap();

    assert!(out_empty.status.success());
    let stdout_empty = String::from_utf8_lossy(&out_empty.stdout);
    assert!(stdout_empty.contains("No existing LLM directories found"));

    let agents_path = test_dir
        .join(".agents")
        .join("skills")
        .join("finance-bro")
        .join("SKILL.md");
    let gemini_path = test_dir
        .join(".gemini")
        .join("skills")
        .join("finance-bro")
        .join("SKILL.md");
    let claude_path = test_dir
        .join(".claude")
        .join("skills")
        .join("finance-bro")
        .join("SKILL.md");

    assert!(!agents_path.exists());
    assert!(!gemini_path.exists());
    assert!(!claude_path.exists());

    // 2. Create specific LLM directories and run install again
    fs::create_dir_all(test_dir.join(".agents")).unwrap();
    fs::create_dir_all(test_dir.join(".gemini")).unwrap();

    let out_existing = Command::new(&bin_path)
        .current_dir(&test_dir)
        .args(&["install", "--project"])
        .output()
        .unwrap();

    if !out_existing.status.success() {
        println!("stdout: {}", String::from_utf8_lossy(&out_existing.stdout));
        println!("stderr: {}", String::from_utf8_lossy(&out_existing.stderr));
    }
    assert!(out_existing.status.success());
    let stdout_existing = String::from_utf8_lossy(&out_existing.stdout);
    assert!(stdout_existing.contains("Successfully installed finance-bro skill to 2 locations"));
    assert!(stdout_existing.contains("Project-scoped install complete"));

    assert!(agents_path.exists());
    assert!(gemini_path.exists());
    // Claude was not created before, so it must not have been created
    assert!(!claude_path.exists());
    assert!(!test_dir.join(".claude").exists());

    // 3. Run uninstall --project
    let out_uninstall = Command::new(&bin_path)
        .current_dir(&test_dir)
        .args(&["install", "--project", "--uninstall"])
        .output()
        .unwrap();

    assert!(out_uninstall.status.success());
    let stdout_uninstall = String::from_utf8_lossy(&out_uninstall.stdout);
    assert!(
        stdout_uninstall.contains("Successfully uninstalled finance-bro skill from 2 locations")
    );
    assert!(!agents_path.exists());
    assert!(!gemini_path.exists());

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_budget_import() {
    let test_dir = get_test_dir("budget_import");
    let statements_dir = test_dir.join("statements");
    fs::create_dir_all(&statements_dir).unwrap();

    // Create test Amex CSV
    let amex_path = statements_dir.join("activity.csv");
    fs::write(
        &amex_path,
        "Date,Date Processed,Description,Card Member,Account #,Amount\n27 Feb 2026,27 Feb 2026,WALMART SUPERCENTRE,SAMPLE CARDHOLDER,0000,62.50\n11 Feb 2026,11 Feb 2026,PAYMENT RECEIVED - THANK YOU,SAMPLE CARDHOLDER,0000,-1200.00\n10 Feb 2026,10 Feb 2026,ZARA STORE RETURN,SAMPLE CARDHOLDER,0000,-50.00\n",
    )
    .unwrap();

    // Create test Scotiabank CSV
    let scotia_path = statements_dir.join("Ultimate_Package.csv");
    fs::write(
        &scotia_path,
        "Filter,Date,Description,Sub-description,Type of Transaction,Amount,Balance\n\"\",\"2026-05-29\",\"payroll deposit\",\"Sample Employer\",\"Credit\",\"3200.00\",\"12500.00\"\n\"\",\"2026-05-29\",\"bill payment\",\"Sample Utility\",\"Debit\",\"-145.00\",\"12355.00\"\n",
    )
    .unwrap();

    // Create test OFX file
    let ofx_path = statements_dir.join("test_statement.ofx");
    fs::write(
        &ofx_path,
        "<OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS><BANKTRANLIST><STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20260601<TRNAMT>-55.00<FITID>1<NAME>PETRO-CANADA</STMTTRN></BANKTRANLIST></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>",
    )
    .unwrap();

    // 1. Run budget import with directory in JSON mode
    let out1 = Command::new(get_bin_path())
        .args(&[
            "budget",
            "import",
            statements_dir.to_str().unwrap(),
            "--json",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    assert!(out1.status.success());
    let stdout1 = String::from_utf8_lossy(&out1.stdout);
    let json_val: serde_json::Value = serde_json::from_str(&stdout1).unwrap();
    assert_eq!(json_val["total_read"], 5); // 2 from Amex (payment ignored), 2 from Scotia, 1 from OFX
    assert_eq!(json_val["imported_count"], 5);
    assert_eq!(json_val["skipped_duplicates"], 0);

    // 2. Run budget import again on same directory (deduplication check)
    let out2 = Command::new(get_bin_path())
        .args(&[
            "budget",
            "import",
            statements_dir.to_str().unwrap(),
            "--json",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    assert!(out2.status.success());
    let stdout2 = String::from_utf8_lossy(&out2.stdout);
    let json_val2: serde_json::Value = serde_json::from_str(&stdout2).unwrap();
    assert_eq!(json_val2["total_read"], 5);
    assert_eq!(json_val2["imported_count"], 0);
    assert_eq!(json_val2["skipped_duplicates"], 5);

    // 3. Run budget list and verify transactions
    let out3 = Command::new(get_bin_path())
        .args(&["budget", "list", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    assert!(out3.status.success());
    let stdout3 = String::from_utf8_lossy(&out3.stdout);
    let list_val: serde_json::Value = serde_json::from_str(&stdout3).unwrap();
    let tx_arr = list_val.as_array().unwrap();
    assert_eq!(tx_arr.len(), 5);
    let return_tx = tx_arr
        .iter()
        .find(|t| t["description"].as_str().unwrap().contains("ZARA"))
        .unwrap();
    assert_eq!(return_tx["type"], "return");
    assert_eq!(return_tx["category"], "Return");
    assert_eq!(return_tx["amount"], 50.0);

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_budget_import_all_failing_error() {
    let test_dir = get_test_dir("budget_import_fail");
    let statements_dir = test_dir.join("bad_statements");
    fs::create_dir_all(&statements_dir).unwrap();

    let bad_file = statements_dir.join("corrupt_file.csv");
    fs::write(&bad_file, "invalid,header,row\n1,2,3\n").unwrap();

    let out = Command::new(get_bin_path())
        .args(&[
            "budget",
            "import",
            statements_dir.to_str().unwrap(),
            "--json",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute budget import");

    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("Failed to parse any statement files"));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_budget_summary_date_range() {
    let test_dir = get_test_dir("budget_summary_date_range");

    // 1. Empty ledger summary
    let out_empty = Command::new(get_bin_path())
        .args(&["budget", "summary", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to run budget summary");
    assert!(out_empty.status.success());
    let json_empty: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out_empty.stdout)).unwrap();
    assert_eq!(json_empty["date_range"], "N/A");
    assert!(json_empty["start_date"].is_null());
    assert!(json_empty["end_date"].is_null());

    let out_empty_text = Command::new(get_bin_path())
        .args(&["budget", "summary"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to run budget summary");
    assert!(out_empty_text.status.success());
    let text_empty = String::from_utf8_lossy(&out_empty_text.stdout);
    assert!(text_empty.contains("Date Range"));
    assert!(text_empty.contains("N/A"));

    // 2. Add single transaction (2026-03-15)
    let _ = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "income",
            "2500.0",
            "--category",
            "Salary",
            "--date",
            "2026-03-15",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    let out_single = Command::new(get_bin_path())
        .args(&["budget", "summary", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_single.status.success());
    let json_single: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out_single.stdout)).unwrap();
    assert_eq!(json_single["start_date"], "2026-03-15");
    assert_eq!(json_single["end_date"], "2026-03-15");
    assert_eq!(json_single["date_range"], "2026-03-15");

    let out_single_md = Command::new(get_bin_path())
        .args(&["budget", "summary", "--markdown"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_single_md.status.success());
    let md_single = String::from_utf8_lossy(&out_single_md.stdout);
    assert!(md_single.contains("| Date Range | 2026-03-15 |"));

    // 3. Add earlier and later transactions to create a date range
    let _ = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "expense",
            "120.0",
            "--category",
            "Groceries",
            "--date",
            "2026-01-10",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    let _ = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "expense",
            "45.0",
            "--category",
            "Dining",
            "--date",
            "2026-05-20",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    let out_multi = Command::new(get_bin_path())
        .args(&["budget", "summary", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_multi.status.success());
    let json_multi: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out_multi.stdout)).unwrap();
    assert_eq!(json_multi["start_date"], "2026-01-10");
    assert_eq!(json_multi["end_date"], "2026-05-20");
    assert_eq!(json_multi["date_range"], "2026-01-10 to 2026-05-20");
    let monthly_arr = json_multi["monthly_summary"].as_array().unwrap();
    assert_eq!(monthly_arr.len(), 3);
    assert_eq!(monthly_arr[0]["month"], "2026-01");
    assert_eq!(monthly_arr[0]["expenses"], 120.0);
    assert_eq!(monthly_arr[1]["month"], "2026-03");
    assert_eq!(monthly_arr[1]["income"], 2500.0);
    assert_eq!(monthly_arr[2]["month"], "2026-05");
    assert_eq!(monthly_arr[2]["expenses"], 45.0);

    let out_multi_text = Command::new(get_bin_path())
        .args(&["budget", "summary"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_multi_text.status.success());
    let text_multi = String::from_utf8_lossy(&out_multi_text.stdout);
    assert!(text_multi.contains("2026-01-10 to 2026-05-20"));
    assert!(text_multi.contains("Monthly Summary:"));
    assert!(text_multi.contains("2026-01"));
    assert!(text_multi.contains("2026-03"));
    assert!(text_multi.contains("2026-05"));

    let out_multi_md = Command::new(get_bin_path())
        .args(&["budget", "summary", "--markdown"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_multi_md.status.success());
    let md_multi = String::from_utf8_lossy(&out_multi_md.stdout);
    assert!(md_multi.contains("| Date Range | 2026-01-10 to 2026-05-20 |"));
    assert!(md_multi.contains("### Monthly Summary"));
    assert!(md_multi.contains("| 2026-01 |"));
    assert!(md_multi.contains("| 2026-03 |"));
    assert!(md_multi.contains("| 2026-05 |"));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_budget_rules_and_dry_run() {
    let test_dir = get_test_dir("budget_rules_dry_run");
    let statements_dir = test_dir.join("statements");
    fs::create_dir_all(&statements_dir).unwrap();

    let sample_csv = statements_dir.join("activity.csv");
    fs::write(
        &sample_csv,
        "Date,Date Processed,Description,Card Member,Account #,Amount\n27 Feb 2026,27 Feb 2026,UNKNOWN_COFFEE_SHOP,SAMPLE CARDHOLDER,0000,5.75\n",
    )
    .unwrap();

    // 1. Dry run on unknown merchant
    let out_dry = Command::new(get_bin_path())
        .args(&[
            "budget",
            "import",
            statements_dir.to_str().unwrap(),
            "--dry-run",
            "--json",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    assert!(out_dry.status.success());
    let dry_json: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out_dry.stdout)).unwrap();
    assert_eq!(dry_json["is_dry_run"], true);
    assert_eq!(dry_json["imported_count"], 1);
    assert_eq!(dry_json["uncategorized_count"], 1);
    assert!(dry_json["uncategorized_merchants"]
        .as_array()
        .unwrap()
        .contains(&serde_json::json!("UNKNOWN_COFFEE_SHOP")));
    assert_eq!(dry_json["files"][0]["detected_account_type"], "Credit Card");
    assert_eq!(
        dry_json["uncategorized_merchant_details"][0]["raw_description"],
        "UNKNOWN_COFFEE_SHOP"
    );
    assert_eq!(
        dry_json["uncategorized_merchant_details"][0]["sample_amount"],
        5.75
    );
    assert!(dry_json["valid_categories"]
        .as_array()
        .unwrap()
        .contains(&serde_json::json!("Dining")));

    // 2a. Attempt adding invalid category -> should fail with did-you-mean suggestion
    let out_bad_cat = Command::new(get_bin_path())
        .args(&[
            "budget",
            "rules",
            "add",
            "--keyword",
            "UNKNOWN_COFFEE_SHOP",
            "--category",
            "Food",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(!out_bad_cat.status.success());
    let err_stderr = String::from_utf8_lossy(&out_bad_cat.stderr);
    let err_stdout = String::from_utf8_lossy(&out_bad_cat.stdout);
    assert!(format!("{}{}", err_stdout, err_stderr).contains("Did you mean 'Dining'"));

    // 2b. Add valid rule for the unknown merchant via CLI
    let out_add_rule = Command::new(get_bin_path())
        .args(&[
            "budget",
            "rules",
            "add",
            "--keyword",
            "UNKNOWN_COFFEE_SHOP",
            "--category",
            "Dining",
            "--json",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    assert!(out_add_rule.status.success());
    let add_rule_json: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out_add_rule.stdout)).unwrap();
    assert_eq!(add_rule_json["status"], "success");
    assert_eq!(add_rule_json["rule"]["keyword"], "UNKNOWN_COFFEE_SHOP");
    assert_eq!(add_rule_json["rule"]["category"], "Dining");

    // Verify budget-rules.json exists in user partition
    let rules_file = test_dir
        .join("users")
        .join("default")
        .join("budget-rules.json");
    assert!(
        rules_file.exists(),
        "Expected budget-rules.json to be created"
    );
    let rules_content = fs::read_to_string(&rules_file).unwrap();
    let parsed_rules: serde_json::Value = serde_json::from_str(&rules_content).unwrap();
    assert_eq!(
        parsed_rules["category_rules"]["UNKNOWN_COFFEE_SHOP"],
        "Dining"
    );

    // 3. List rules via CLI
    let out_list_rules = Command::new(get_bin_path())
        .args(&["budget", "rules", "list", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    assert!(out_list_rules.status.success());
    let rules_json: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out_list_rules.stdout)).unwrap();
    assert_eq!(rules_json["rules"]["UNKNOWN_COFFEE_SHOP"], "Dining");
    assert_eq!(
        rules_json["match_semantics"]["collision_resolution"],
        "longest_keyword_wins"
    );
    assert!(rules_json["valid_categories"]
        .as_array()
        .unwrap()
        .contains(&serde_json::json!("Dining")));

    // 4. Run import now with rule active
    let out_import = Command::new(get_bin_path())
        .args(&[
            "budget",
            "import",
            statements_dir.to_str().unwrap(),
            "--json",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    assert!(out_import.status.success());
    let import_json: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out_import.stdout)).unwrap();
    assert_eq!(import_json["is_dry_run"], false);
    assert_eq!(import_json["imported_count"], 1);
    assert_eq!(import_json["uncategorized_count"], 0);
    assert_eq!(import_json["expense_by_category"]["Dining"], 5.75);

    // 5. Remove rule via CLI
    let out_rm_rule = Command::new(get_bin_path())
        .args(&[
            "budget",
            "rules",
            "remove",
            "--keyword",
            "UNKNOWN_COFFEE_SHOP",
            "--json",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    assert!(out_rm_rule.status.success());

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_budget_ignore_income_credit_card_payment_in_json() {
    let test_dir = get_test_dir("budget_ignore_cc_income");
    let user_dir = test_dir.join("users").join("default");
    fs::create_dir_all(&user_dir).unwrap();

    // Manually create budget.json with an income credit card payment entry
    let budget_json_content = serde_json::json!({
        "category_rules": {},
        "transactions": [
            {
                "id": "1",
                "type": "income",
                "amount": 3500.0,
                "category": "Salary",
                "description": "Payroll Deposit",
                "date": "2026-05-01"
            },
            {
                "id": "2",
                "type": "income",
                "amount": 4500.0,
                "category": "Credit Card Payment",
                "description": "PAYMENT RECEIVED - THANK YOU",
                "date": "2026-05-10"
            },
            {
                "id": "3",
                "type": "expense",
                "amount": 150.0,
                "category": "Groceries",
                "description": "Supermarket",
                "date": "2026-05-15"
            }
        ]
    });
    fs::write(
        user_dir.join("budget.json"),
        serde_json::to_string_pretty(&budget_json_content).unwrap(),
    )
    .unwrap();

    // 1. Verify summary ignores transaction 2
    let out_summary = Command::new(get_bin_path())
        .args(&["budget", "summary", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_summary.status.success());
    let summary: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out_summary.stdout)).unwrap();
    assert_eq!(summary["total_income"], 3500.0); // NOT 8000.0!
    assert_eq!(summary["total_expenses"], 150.0);
    assert_eq!(summary["net_balance"], 3350.0);
    assert_eq!(summary["start_date"], "2026-05-01");
    assert_eq!(summary["end_date"], "2026-05-15");

    // 2. Verify list ignores transaction 2
    let out_list = Command::new(get_bin_path())
        .args(&["budget", "list", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_list.status.success());
    let list: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out_list.stdout)).unwrap();
    let txs = list.as_array().unwrap();
    assert_eq!(txs.len(), 2);
    assert!(txs.iter().all(|t| t["category"] != "Credit Card Payment"));

    // 3. Verify add disallows income Credit Card Payment
    let out_add = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "income",
            "100.0",
            "--category",
            "Credit Card Payment",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(!out_add.status.success());
    let err_msg = format!(
        "{}{}",
        String::from_utf8_lossy(&out_add.stdout),
        String::from_utf8_lossy(&out_add.stderr)
    );
    assert!(err_msg.contains("not considered income"));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_budget_account_flag_and_filters() {
    let test_dir = get_test_dir("budget_account_flag");

    // 1. Add transaction defaulting to bank
    let out1 = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "income",
            "4000.0",
            "--category",
            "Salary",
            "--desc",
            "Direct Deposit",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out1.status.success());
    let stdout1 = String::from_utf8_lossy(&out1.stdout);
    assert!(stdout1.contains("Account: Bank"));

    // 2. Add transaction explicitly with --account credit-card
    let out2 = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "expense",
            "150.0",
            "--category",
            "Groceries",
            "--desc",
            "Costco",
            "--account",
            "credit-card",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out2.status.success());
    let stdout2 = String::from_utf8_lossy(&out2.stdout);
    assert!(stdout2.contains("Account: Credit Card"));

    // 3. Filter list by --account bank
    let out_list_bank = Command::new(get_bin_path())
        .args(&["budget", "list", "--account", "bank", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_list_bank.status.success());
    let list_bank: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out_list_bank.stdout)).unwrap();
    let txs_bank = list_bank.as_array().unwrap();
    assert_eq!(txs_bank.len(), 1);
    assert_eq!(txs_bank[0]["account"], "bank");
    assert_eq!(txs_bank[0]["category"], "Salary");

    // 4. Filter list by --account credit-card
    let out_list_cc = Command::new(get_bin_path())
        .args(&["budget", "list", "--account", "credit-card", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_list_cc.status.success());
    let list_cc: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out_list_cc.stdout)).unwrap();
    let txs_cc = list_cc.as_array().unwrap();
    assert_eq!(txs_cc.len(), 1);
    assert_eq!(txs_cc[0]["account"], "credit_card");
    assert_eq!(txs_cc[0]["category"], "Groceries");

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_budget_bank_cash_flow_vs_credit_card_expenses() {
    let test_dir = get_test_dir("bank_cf_vs_cc_exp");

    // Add bank transactions
    let _ = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "income",
            "5000.0",
            "--category",
            "Salary",
            "--desc",
            "Payroll Deposit",
            "--date",
            "2026-05-01",
            "--account",
            "bank",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    let _ = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "expense",
            "2000.0",
            "--category",
            "Home",
            "--desc",
            "Rent direct debit",
            "--date",
            "2026-05-02",
            "--account",
            "bank",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    let _ = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "expense",
            "1000.0",
            "--category",
            "Credit Card Payment",
            "--desc",
            "MB-CREDIT CARD payment",
            "--date",
            "2026-05-15",
            "--account",
            "bank",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    // Add credit card transactions
    let _ = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "expense",
            "400.0",
            "--category",
            "Groceries",
            "--desc",
            "Costco",
            "--date",
            "2026-05-05",
            "--account",
            "credit-card",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    let _ = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "expense",
            "300.0",
            "--category",
            "Dining",
            "--desc",
            "Restaurant",
            "--date",
            "2026-05-10",
            "--account",
            "credit-card",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    let _ = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "expense",
            "300.0",
            "--category",
            "Shopping",
            "--desc",
            "Amazon",
            "--date",
            "2026-05-12",
            "--account",
            "credit-card",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    // Check summary in JSON
    let out_summary = Command::new(get_bin_path())
        .args(&["budget", "summary", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_summary.status.success());
    let summary: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out_summary.stdout)).unwrap();

    assert_eq!(summary["has_bank_statements"], true);
    assert_eq!(summary["cash_flow"]["inflow"], 5000.0);
    assert_eq!(summary["cash_flow"]["outflow"], 3000.0); // 2000 rent + 1000 CC payment
    assert_eq!(summary["cash_flow"]["net_cash_flow"], 2000.0); // 5000 - 3000

    // Expenses: 2000 rent + 400 groceries + 300 dining + 300 shopping = 3000 (CC payment 1000 excluded)
    assert_eq!(summary["total_expenses"], 3000.0);
    assert_eq!(summary["expense_by_category"]["Home"], 2000.0);
    assert_eq!(summary["expense_by_category"]["Groceries"], 400.0);
    assert_eq!(summary["expense_by_category"]["Dining"], 300.0);
    assert_eq!(summary["expense_by_category"]["Shopping"], 300.0);
    assert!(summary["expense_by_category"]
        .get("Credit Card Payment")
        .is_none());

    // Check summary in Markdown
    let out_md = Command::new(get_bin_path())
        .args(&["budget", "summary", "--markdown"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_md.status.success());
    let stdout_md = String::from_utf8_lossy(&out_md.stdout);
    assert!(stdout_md.contains("| Bank Inflow (Income) | $5000.00 |"));
    assert!(stdout_md.contains("| Bank Outflow (Cash Out) | $3000.00 |"));
    assert!(stdout_md.contains("| Net Cash Flow | $2000.00 |"));
    assert!(stdout_md.contains("| Total Expenses | $3000.00 |"));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_budget_credit_card_only_no_cash_flow() {
    let test_dir = get_test_dir("cc_only_no_cf");

    // Add only credit card expenses
    let _ = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "expense",
            "250.0",
            "--category",
            "Groceries",
            "--desc",
            "Metro",
            "--date",
            "2026-05-10",
            "--account",
            "credit-card",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    let _ = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "expense",
            "75.0",
            "--category",
            "Dining",
            "--desc",
            "Uber Eats",
            "--date",
            "2026-05-12",
            "--account",
            "credit-card",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    // 1. JSON output: cash_flow is null, has_bank_statements is false, total_expenses is 325.0
    let out_json = Command::new(get_bin_path())
        .args(&["budget", "summary", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_json.status.success());
    let summary: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out_json.stdout)).unwrap();
    assert_eq!(summary["has_bank_statements"], false);
    assert!(summary["cash_flow"].is_null());
    assert_eq!(summary["total_expenses"], 325.0);

    // 2. Markdown output: Shows "Not calculated (no bank statements imported)"
    let out_md = Command::new(get_bin_path())
        .args(&["budget", "summary", "--markdown"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_md.status.success());
    let md = String::from_utf8_lossy(&out_md.stdout);
    assert!(md.contains("Not calculated (no bank statements imported)"));
    assert!(md.contains("| Total Expenses | $325.00 |"));

    // 3. Plain table output: Shows "Not calculated (no bank statements imported)"
    let out_text = Command::new(get_bin_path())
        .args(&["budget", "summary"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_text.status.success());
    let text = String::from_utf8_lossy(&out_text.stdout);
    assert!(text.contains("Not calculated (no bank statements imported)"));
    assert!(text.contains("325.00"));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_accounts_fhsa_lifecycle() {
    let test_dir = get_test_dir("fhsa_lifecycle");

    // Initialize user profile with birth year 1998
    let _ = Command::new(get_bin_path())
        .args(&["-b", "1998", "accounts", "fhsa", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    // 1. Set FHSA contributions to 5000 with opened year 2023
    let out1 = Command::new(get_bin_path())
        .args(&[
            "accounts",
            "fhsa",
            "--contributions",
            "5000",
            "--opened-year",
            "2023",
            "--json",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out1.status.success());
    let json1: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out1.stdout)).unwrap();
    assert_eq!(json1["contributions_so_far"], 5000.0);
    assert_eq!(json1["opened_year"], 2023);
    assert!(json1["total_room"].as_f64().unwrap() >= 32000.0);

    // 2. Add 2000 to FHSA
    let out2 = Command::new(get_bin_path())
        .args(&["accounts", "fhsa", "--add", "2000", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out2.status.success());
    let json2: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out2.stdout)).unwrap();
    assert_eq!(json2["contributions_so_far"], 7000.0);

    // 3. Withdraw 1500 from FHSA
    let out3 = Command::new(get_bin_path())
        .args(&["accounts", "fhsa", "--withdraw", "1500", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out3.status.success());
    let json3: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out3.stdout)).unwrap();
    assert_eq!(json3["contributions_so_far"], 7000.0);

    // 4. Markdown format
    let out_md = Command::new(get_bin_path())
        .args(&["accounts", "fhsa", "--markdown"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_md.status.success());
    let md = String::from_utf8_lossy(&out_md.stdout);
    assert!(md.contains("# FHSA Contribution Room Summary"));
    assert!(md.contains("$7000.00"));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_accounts_summary() {
    let test_dir = get_test_dir("accounts_summary");

    // Initialize user profile with birth year 1995
    let _ = Command::new(get_bin_path())
        .args(&["-b", "1995", "accounts", "tfsa", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    // Set TFSA contributions
    let _ = Command::new(get_bin_path())
        .args(&["accounts", "tfsa", "--contributions", "50000"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    // Set RRSP room and contributions
    let _ = Command::new(get_bin_path())
        .args(&[
            "accounts",
            "rrsp",
            "--room",
            "25000",
            "--contributions",
            "15000",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    // Set FHSA contributions
    let _ = Command::new(get_bin_path())
        .args(&[
            "accounts",
            "fhsa",
            "--contributions",
            "8000",
            "--opened-year",
            "2024",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    // 1. JSON output
    let out_json = Command::new(get_bin_path())
        .args(&["accounts", "summary", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_json.status.success());
    let json_val: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out_json.stdout)).unwrap();
    assert_eq!(json_val["total_sheltered_assets"], 73000.0); // 50k + 15k + 8k
    assert_eq!(json_val["accounts"].as_array().unwrap().len(), 3);

    // 2. Markdown output
    let out_md = Command::new(get_bin_path())
        .args(&["accounts", "summary", "--markdown"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_md.status.success());
    let md = String::from_utf8_lossy(&out_md.stdout);
    assert!(md.contains("# Registered Accounts Portfolio Summary"));
    assert!(md.contains("| **TFSA** |"));
    assert!(md.contains("| **RRSP** |"));
    assert!(md.contains("| **FHSA** |"));

    // 3. Mermaid output
    let out_mermaid = Command::new(get_bin_path())
        .args(&["accounts", "summary", "--mermaid"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_mermaid.status.success());
    let mermaid = String::from_utf8_lossy(&out_mermaid.stdout);
    assert!(mermaid.contains("pie title \"Registered Accounts Utilization (CAD)\""));
    assert!(mermaid.contains("TFSA Sheltered"));

    // 4. Plain table output
    let out_plain = Command::new(get_bin_path())
        .args(&["accounts", "summary"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_plain.status.success());
    let plain = String::from_utf8_lossy(&out_plain.stdout);
    assert!(plain.contains("Registered Accounts Portfolio Summary"));
    assert!(plain.contains("Total Sheltered Assets: $73000.00"));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_accounts_recommend_context_aware() {
    let test_dir = get_test_dir("accounts_recommend_ctx");

    // Initialize user profile with birth year 1996
    let _ = Command::new(get_bin_path())
        .args(&["-b", "1996", "accounts", "tfsa", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    // Add budget bank transactions for salary & expense to generate income and monthly surplus
    let _ = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "income",
            "8000",
            "--category",
            "Salary",
            "--desc",
            "Employer Payroll",
            "--date",
            "2026-03-01",
            "--account",
            "bank",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    let _ = Command::new(get_bin_path())
        .args(&[
            "budget",
            "add",
            "expense",
            "5000",
            "--category",
            "Rent",
            "--desc",
            "Rent",
            "--date",
            "2026-03-05",
            "--account",
            "bank",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    // Call accounts recommend with NO arguments (inferred age and income from budget)
    let out_rec = Command::new(get_bin_path())
        .args(&["accounts", "recommend", "--home-goal", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_rec.status.success());
    let json_rec: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out_rec.stdout)).unwrap();

    // Inferred age from 1996 birth year (2026 - 1996 = 30)
    assert_eq!(json_rec["age"], 30);
    assert!(json_rec["age_source"]
        .as_str()
        .unwrap()
        .contains("birth year 1996"));

    // Inferred income from $8,000/mo salary = $96,000/yr
    assert_eq!(json_rec["income"], 96000.0);
    assert!(json_rec["income_source"]
        .as_str()
        .unwrap()
        .contains("budget salary history"));

    // Monthly surplus is $3,000 ($8,000 - $5,000)
    assert_eq!(json_rec["monthly_savings_surplus"], 3000.0);

    // Monthly allocations created
    let allocations = json_rec["monthly_allocations"].as_array().unwrap();
    assert!(!allocations.is_empty());

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_accounts_fhsa_error_handling() {
    let test_dir = get_test_dir("accounts_fhsa_err");

    // Setup initial FHSA contribution of $2,000
    let _ = Command::new(get_bin_path())
        .args(&[
            "accounts",
            "fhsa",
            "--contributions",
            "2000",
            "--opened-year",
            "2024",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    // 1. Cannot withdraw more than existing contributions
    let out_overdraw = Command::new(get_bin_path())
        .args(&["accounts", "fhsa", "--withdraw", "5000"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(!out_overdraw.status.success());
    let err1 = String::from_utf8_lossy(&out_overdraw.stderr);
    assert!(err1.contains("Cannot withdraw $5000.00"));

    // 2. Negative add amount rejected
    let out_neg_add = Command::new(get_bin_path())
        .args(&["accounts", "fhsa", "--add", "-500"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(!out_neg_add.status.success());

    // 3. Negative withdraw amount rejected
    let out_neg_withdraw = Command::new(get_bin_path())
        .args(&["accounts", "fhsa", "--withdraw", "-200"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(!out_neg_withdraw.status.success());

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_accounts_recommend_us_and_saturation() {
    let test_dir = get_test_dir("accounts_rec_us_sat");

    // 1. US Tax Engine recommendation
    let out_us = Command::new(get_bin_path())
        .args(&[
            "accounts",
            "recommend",
            "--income",
            "160000",
            "--age",
            "32",
            "--country",
            "US",
            "--json",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_us.status.success());
    let us_json: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out_us.stdout)).unwrap();
    let us_priority = us_json["priority_list"].as_array().unwrap();
    assert_eq!(us_priority[0], "HSA");
    assert_eq!(us_priority[1], "Traditional IRA");
    assert_eq!(us_priority[2], "Roth IRA");
    assert!(us_json["account_statuses"].as_array().unwrap().is_empty());
    assert!(us_json["monthly_allocations"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(us_json["disclaimer"]
        .as_str()
        .unwrap()
        .contains("does not calculate US contribution room"));

    // 2. Canadian Saturation Check (TFSA & FHSA maxed)
    let _ = Command::new(get_bin_path())
        .args(&["-b", "2000", "accounts", "tfsa", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    // Max out TFSA (total room for 2000 birth year in 2026 is $57,000)
    let _ = Command::new(get_bin_path())
        .args(&["accounts", "tfsa", "--contributions", "57000"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    // Max out FHSA (opened 2024 -> $24,000 room)
    let _ = Command::new(get_bin_path())
        .args(&[
            "accounts",
            "fhsa",
            "--contributions",
            "24000",
            "--opened-year",
            "2024",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();

    let out_sat = Command::new(get_bin_path())
        .args(&[
            "accounts",
            "recommend",
            "--income",
            "90000",
            "--home-goal",
            "--markdown",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .unwrap();
    assert!(out_sat.status.success());
    let md_sat = String::from_utf8_lossy(&out_sat.stdout);
    assert!(md_sat.contains("[100% MAXED - SHIFT TO NEXT]"));

    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_cli_invest_holdings_comprehensive_allocations() {
    let test_dir = get_test_dir("invest_comprehensive_alloc");
    let csv_path = test_dir.join("holdings.csv");

    // Portfolio of $10,000 CAD matching target allocations exactly:
    // Safe (40%): Bonds $2100 (21%), Preferred Shares $1700 (17%), Cash $200 (2%)
    // Growth (60%): US $2300 (23%), Canadian $2200 (22%), International $1500 (15%)
    let csv_content = "\
Symbol,Account Type,Description,Quantity,Market Value,Currency
XGB,RRSP,iShares Government Bond Index ETF,100,2100.00,CAD
XPF,TFSA,iShares Canadian Preferred Share ETF,100,1700.00,CAD
CASH,TFSA,Horizon High Interest Savings,10,200.00,CAD
VOO,RRSP,Vanguard S&P 500 ETF,5,1500.00,CAD
VNQ,RRSP,Vanguard Real Estate REIT ETF,5,800.00,CAD
XIU,TFSA,iShares S&P/TSX 60 ETF,50,1500.00,CAD
XRE,TFSA,iShares S&P/TSX Capped REIT Index,50,700.00,CAD
XIN,TFSA,iShares MSCI EAFE Index ETF,30,1000.00,CAD
XEM,TFSA,iShares MSCI Emerging Markets ETF,20,500.00,CAD
";
    fs::write(&csv_path, csv_content).expect("Failed to write mock CSV");

    // 1. Run JSON output
    let output_json = Command::new(get_bin_path())
        .args(&["invest", "holdings", csv_path.to_str().unwrap(), "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute invest holdings --json");

    assert!(output_json.status.success());
    let stdout_json = String::from_utf8_lossy(&output_json.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout_json).unwrap();

    assert_eq!(parsed["total_portfolio_value_cad"], 10000.0);
    let warnings = parsed["warnings"].as_array().unwrap();
    assert!(warnings.is_empty(), "Expected no target sum warnings");

    let summary = parsed["allocation_summary"].as_array().unwrap();

    // Verify macro targets
    let growth_macro = summary
        .iter()
        .find(|x| x["name"] == "Macro: Growth")
        .unwrap();
    assert_eq!(growth_macro["actual_pct"], 60.0);
    assert_eq!(growth_macro["target_pct"], 60.0);
    assert_eq!(growth_macro["variance_pct"], 0.0);

    let safe_macro = summary.iter().find(|x| x["name"] == "Macro: Safe").unwrap();
    assert_eq!(safe_macro["actual_pct"], 40.0);
    assert_eq!(safe_macro["target_pct"], 40.0);
    assert_eq!(safe_macro["variance_pct"], 0.0);

    // Verify group targets
    let us_group = summary.iter().find(|x| x["name"] == "US").unwrap();
    assert_eq!(us_group["actual_pct"], 23.0);
    assert_eq!(us_group["target_pct"], 23.0);
    assert_eq!(us_group["variance_pct"], 0.0);

    let cad_group = summary.iter().find(|x| x["name"] == "Canadian").unwrap();
    assert_eq!(cad_group["actual_pct"], 22.0);
    assert_eq!(cad_group["target_pct"], 22.0);
    assert_eq!(cad_group["variance_pct"], 0.0);

    let intl_group = summary
        .iter()
        .find(|x| x["name"] == "International")
        .unwrap();
    assert_eq!(intl_group["actual_pct"], 15.0);
    assert_eq!(intl_group["target_pct"], 15.0);
    assert_eq!(intl_group["variance_pct"], 0.0);

    let bond_group = summary.iter().find(|x| x["name"] == "Bonds").unwrap();
    assert_eq!(bond_group["actual_pct"], 21.0);
    assert_eq!(bond_group["target_pct"], 21.0);
    assert_eq!(bond_group["variance_pct"], 0.0);

    let pref_group = summary
        .iter()
        .find(|x| x["name"] == "Preferred Shares")
        .unwrap();
    assert_eq!(pref_group["actual_pct"], 17.0);
    assert_eq!(pref_group["target_pct"], 17.0);
    assert_eq!(pref_group["variance_pct"], 0.0);

    let cash_group = summary.iter().find(|x| x["name"] == "Cash").unwrap();
    assert_eq!(cash_group["actual_pct"], 2.0);
    assert_eq!(cash_group["target_pct"], 2.0);
    assert_eq!(cash_group["variance_pct"], 0.0);

    // 2. Run Markdown output
    let output_md = Command::new(get_bin_path())
        .args(&[
            "invest",
            "holdings",
            csv_path.to_str().unwrap(),
            "--markdown",
        ])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute invest holdings --markdown");

    assert!(output_md.status.success());
    let stdout_md = String::from_utf8_lossy(&output_md.stdout);
    assert!(stdout_md
        .contains("| **Macro: Growth** | **$6000.00** | **60.0%** | **60.0%** | **+0.0%** |"));
    assert!(stdout_md
        .contains("| **Macro: Safe** | **$4000.00** | **40.0%** | **40.0%** | **+0.0%** |"));
    assert!(stdout_md.contains("| &nbsp;&nbsp;↳ Group: US | $2300.00 | 23.0% | 23.0% | +0.0% |"));
    assert!(
        stdout_md.contains("| &nbsp;&nbsp;↳ Group: Canadian | $2200.00 | 22.0% | 22.0% | +0.0% |")
    );
    assert!(stdout_md
        .contains("| &nbsp;&nbsp;↳ Group: International | $1500.00 | 15.0% | 15.0% | +0.0% |"));
    assert!(stdout_md.contains("| &nbsp;&nbsp;↳ Group: Bonds | $2100.00 | 21.0% | 21.0% | +0.0% |"));
    assert!(stdout_md
        .contains("| &nbsp;&nbsp;↳ Group: Preferred Shares | $1700.00 | 17.0% | 17.0% | +0.0% |"));
    assert!(stdout_md.contains("| &nbsp;&nbsp;↳ Group: Cash | $200.00 | 2.0% | 2.0% | +0.0% |"));

    let _ = fs::remove_dir_all(test_dir);
}
