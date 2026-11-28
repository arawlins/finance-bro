use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn get_test_dir(test_name: &str) -> PathBuf {
    let mut dir = std::env::temp_dir();
    let unique_id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    dir.push(format!("finance_bro_{}_{}", test_name, unique_id));
    let _ = fs::create_dir_all(&dir);
    dir
}

fn get_bin_path() -> PathBuf {
    fs::canonicalize(env!("CARGO_BIN_EXE_finance-bro"))
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_BIN_EXE_finance-bro")))
}

#[test]
fn test_e2e_missing_file_recovery() {
    let test_dir = get_test_dir("missing_file");

    let output = Command::new(get_bin_path())
        .args(&["budget", "list"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute finance-bro");

    let stdout = String::from_utf8_lossy(&output.stdout);

    // Assert 1: Verify output matches clean empty list state
    assert!(
        stdout.contains("No transactions found matching the filters."),
        "Stdout was expected to indicate empty listings, got: {}",
        stdout
    );

    // Assert 2: Verify budget.json was auto-created in user partition directory
    let budget_path = test_dir.join("users").join("default").join("budget.json");
    assert!(
        budget_path.exists(),
        "Expected budget.json to be initialized on disk inside user partition."
    );

    let content = fs::read_to_string(&budget_path).expect("Failed to read created budget.json");
    assert!(
        content.contains("[]"),
        "Expected clean budget.json to contain an empty array."
    );

    // Cleanup temp files
    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_e2e_corrupt_file_recovery() {
    let test_dir = get_test_dir("corrupt_file");
    let user_dir = test_dir.join("users").join("default");
    let _ = fs::create_dir_all(&user_dir);

    // Write corrupted JSON structure to budget.json
    let budget_path = user_dir.join("budget.json");
    fs::write(&budget_path, "{corrupt_json: [").expect("Failed to write corrupt test file");

    let output = Command::new(get_bin_path())
        .args(&["budget", "list"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute finance-bro");

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);

    // Assert 1: Stderr warning was logged
    assert!(
        stderr.contains("Warning: Corrupted JSON structure detected in budget.json"),
        "Expected stderr to log self-healing warning, got: {}",
        stderr
    );

    // Assert 2: Finishes executing list command cleanly
    assert!(
        stdout.contains("No transactions found matching the filters."),
        "Expected clean fallback listings, got: {}",
        stdout
    );

    // Assert 3: budget.json was rebuilt to a clean state
    let content = fs::read_to_string(&budget_path).expect("Failed to read budget.json");
    assert!(
        content.contains("[]"),
        "Expected budget.json to be reset to empty array, got: {}",
        content
    );

    // Assert 4: backup file was created successfully
    let bak_path = user_dir.join("budget.json.bak");
    assert!(
        bak_path.exists(),
        "Expected corrupted file to be backed up to budget.json.bak"
    );

    let bak_content = fs::read_to_string(&bak_path).expect("Failed to read backup file");
    assert_eq!(
        bak_content, "{corrupt_json: [",
        "Backup file should preserve original corrupt contents."
    );

    // Cleanup temp files
    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_e2e_rules_missing_file_recovery() {
    let test_dir = get_test_dir("rules_missing_file");

    let output = Command::new(get_bin_path())
        .args(&["budget", "rules", "list", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute finance-bro");

    assert!(output.status.success());

    // Verify budget-rules.json was auto-created in user partition directory
    let rules_path = test_dir
        .join("users")
        .join("default")
        .join("budget-rules.json");
    assert!(
        rules_path.exists(),
        "Expected budget-rules.json to be initialized on disk inside user partition."
    );

    let content =
        fs::read_to_string(&rules_path).expect("Failed to read created budget-rules.json");
    assert!(
        content.contains("category_rules"),
        "Expected clean budget-rules.json to contain category_rules."
    );

    // Cleanup temp files
    let _ = fs::remove_dir_all(test_dir);
}

#[test]
fn test_e2e_rules_corrupt_file_recovery() {
    let test_dir = get_test_dir("rules_corrupt_file");
    let user_dir = test_dir.join("users").join("default");
    let _ = fs::create_dir_all(&user_dir);

    // Write corrupted JSON structure to budget-rules.json
    let rules_path = user_dir.join("budget-rules.json");
    fs::write(&rules_path, "{corrupt_json: [").expect("Failed to write corrupt test file");

    let output = Command::new(get_bin_path())
        .args(&["budget", "rules", "list", "--json"])
        .env("FINANCE_BRO_DB_DIR", &test_dir)
        .output()
        .expect("Failed to execute finance-bro");

    let stderr = String::from_utf8_lossy(&output.stderr);

    // Assert 1: Stderr warning was logged
    assert!(
        stderr.contains("Warning: Corrupted JSON structure detected in budget-rules.json"),
        "Expected stderr to log self-healing warning, got: {}",
        stderr
    );

    // Assert 2: Finishes executing rules list command cleanly
    assert!(output.status.success());

    // Assert 3: budget-rules.json was rebuilt to a clean state
    let content = fs::read_to_string(&rules_path).expect("Failed to read budget-rules.json");
    assert!(
        content.contains("category_rules"),
        "Expected budget-rules.json to be reset with category_rules, got: {}",
        content
    );

    // Assert 4: backup file was created successfully
    let bak_path = user_dir.join("budget-rules.json.bak");
    assert!(
        bak_path.exists(),
        "Expected corrupted file to be backed up to budget-rules.json.bak"
    );

    let bak_content = fs::read_to_string(&bak_path).expect("Failed to read backup file");
    assert_eq!(
        bak_content, "{corrupt_json: [",
        "Backup file should preserve original corrupt contents."
    );

    // Cleanup temp files
    let _ = fs::remove_dir_all(test_dir);
}
