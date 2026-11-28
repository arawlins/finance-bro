# LLM Testing Agent Manual - FinanceBro

Welcome, AI Testing Agent! This manual instructs you on how to execute, verify, and design tests for the **FinanceBro Rust CLI** codebase. 

As an AI agent, you must verify code changes systematically. Use this manual to ensure all code additions, bug fixes, or performance refactors are perfectly validated before concluding your work.

---

## 🎯 1. Core Testing Principles

When testing this codebase, you must adhere to the following rules:
1. **Zero Production Contamination:** Never execute CLI write commands or tests using the user's active database at `~/.finance-bro/`. Always isolate tests using environment variables.
2. **Double Verification (Unit + E2E):** Every new feature must be accompanied by both inline unit tests for business logic and E2E integration tests for CLI output and file system interactions.
3. **Self-Healing Assertions:** If you alter any storage logic, you must write test assertions ensuring the recovery engine safely moves corrupted schemas to `.bak` files and reconstructs a clean state.
4. **Mermaid Syntax Validation:** Visual outputs generated via `--mermaid` flags must have their syntax validated to avoid rendering failures in markdown viewers.

---

## 🛠️ 2. Executing Automated Tests

### Sandboxed Terminal Execution
Because `cargo` requires access to your home directory toolchain and libraries (e.g., `~/.cargo` and `~/.rustup`), standard sandboxed terminal commands will fail.
> [!IMPORTANT]
> When executing test commands in your terminal tool, you **must set `BypassSandbox: true`** to allow Cargo to access the local compiler and registries.

### Automated Test Suite Commands
* **Run all tests:**
  ```bash
  cargo test
  ```
* **Run specific unit tests (e.g., Accounts):**
  ```bash
  cargo test accounts::tests
  ```
* **Run specific integration tests:**
  ```bash
  cargo test --test storage_tests
  ```
* **Run tests while showing stdout (useful for debugging):**
  ```bash
  cargo test -- --nocapture
  ```

---

## 🧪 3. Existing Test Architecture

Before writing new tests, familiarize yourself with the existing test locations and scopes:

### A. Unit Tests (Internal Module Logic)
* **`src/accounts.rs` (mod tests):**
  * `test_tfsa_limit_calculation`: Validates accurate annual and cumulative TFSA room limits based on birth year.
  * `test_fhsa_limit_calculation`: Validates annual \$8k room accumulation starting in 2023 up to \$40,000 lifetime cap.
  * `test_rrsp_room_and_tax_estimation`: Validates 18% earned income formula up to CRA cap, marginal tax rates, and tax deduction refund math.
  * `test_canadian_recommendation_underage`: Validates that age limit restrictions correctly block account priorities and recommend alternative structures.
  * `test_canadian_recommendation_high_income_home`: Validates tax prioritizing for first-home buyers in the high-income bracket (`FHSA` ➔ `RRSP` ➔ `TFSA`).
  * `test_canadian_recommendation_low_income_no_home`: Validates tax prioritizing for low-income brackets without home goals (`TFSA` ➔ `RRSP`).
  * `test_us_tax_engine_recommendations`: Validates high-income and low-income prioritization for US vehicles (`HSA`, `Traditional IRA`, `Roth IRA`).
  * `test_account_info_lookups`: Validates account info retrievals and unknown account error handling across CA and US engines.
* **`src/budget.rs` (mod tests):**
  * Multi-format statement parsers: `test_parse_amex_csv`, `test_parse_scotiabank_csv`, `test_parse_rbc_csv`, `test_parse_td_headerless_csv`, `test_parse_bmo_csv`, `test_parse_cibc_simplii_csv`, `test_parse_tangerine_csv`, `test_parse_chase_and_capital_one_csv`, `test_parse_apple_card_and_discover_csv`, `test_parse_ofx_content`, `test_parse_amex_pdf_files`.
  * Sanitization & validation: `test_parse_flexible_date`, `test_validate_date`, `test_parse_currency_amount`.
  * Ledger operations: `test_add_transaction_success`, `test_add_transaction_errors`, `test_add_transaction_defaults_today`, `test_print_summary_date_range`, `test_import_path_and_deduplication`.
  * Income & Cash Flow metrics: `test_get_estimated_annual_income`, `test_get_average_monthly_savings`, `test_credit_card_only_no_bank_cash_flow`, `test_cash_flow_vs_expense_separation`, `test_ignore_income_credit_card_payment_in_budget_json`.
  * Rule management: `test_category_rule_management`, `test_dynamic_category_rules_from_budget_rules_json`.
* **`src/invest/` (mod tests):**
  * `test_compound_interest_calculation` & `test_compound_interest_validation`: Verifies compound formula precision and argument boundaries.
  * `test_subgroup_macro_mapping` & `test_clean_ticker_symbol`: Validates classification maps and ticker symbol sanitization.
  * `test_resolve_holdings_date` & `test_analyze_holdings_stores_actual_allocations_by_date`: Validates holdings file date resolution (`"As of YYYY-MM-DD"`, filename `YYYY-MM-DD`, and `mtime` fallback) and historical CAD dollar snapshot persistence per Macro category and asset sub-group in `investing.json`.
  * `test_init_investing_config_on_startup`: Validates default configuration initialization in `investing.json`.
  * `test_context_aware_resolution`: Validates automatic context resolution using latest imported holdings and budget savings surplus.
* **`src/profile.rs` (mod tests):**
  * `test_sanitize_username_valid` & `test_sanitize_username_invalid`: Validates username formatting and rejects path traversal sequences.
  * `test_validate_birth_year_valid` & `test_validate_birth_year_invalid`: Validates birth year boundary constraints.

### B. E2E Integration Tests (CLI & File System Bounds)
* **`tests/cli_tests.rs`:**
  * Budget lifecycle & rules: `test_cli_budget_lifecycle`, `test_cli_budget_rules_and_dry_run`, `test_cli_budget_import`, `test_cli_budget_summary_date_range`, `test_cli_budget_account_flag_and_filters`, `test_cli_budget_bank_cash_flow_vs_credit_card_expenses`, `test_cli_budget_credit_card_only_no_cash_flow`, `test_cli_budget_ignore_income_credit_card_payment_in_json`.
  * Investing & portfolio analysis: `test_cli_invest_compound`, `test_cli_invest_holdings`, `test_cli_invest_holdings_sum_warning`, `test_cli_invest_holdings_targets`, `test_cli_invest_context_aware_simulation`, `test_cli_invest_missing_data_errors`.
  * Registered accounts & advisor: `test_cli_accounts_recommend`, `test_cli_accounts_recommend_context_aware`, `test_cli_accounts_recommend_us_and_saturation`, `test_cli_accounts_info_us_and_errors`, `test_cli_accounts_tfsa_interactive`, `test_cli_accounts_fhsa_lifecycle`, `test_cli_accounts_fhsa_error_handling`, `test_cli_accounts_rrsp_interactive`, `test_cli_accounts_non_interactive_rrsp`, `test_cli_accounts_add_contributions`, `test_cli_accounts_withdraw_contributions`, `test_cli_accounts_summary`.
  * User profiles & global options: `test_cli_user_profile_creation_and_switching`, `test_cli_user_profile_sanitization`, `test_cli_global_birth_year_option`, `test_cli_markdown_flag`, `test_cli_invalid_args`.
  * Skill installer: `test_cli_install_project`.
* **`tests/storage_tests.rs`:**
  * `test_e2e_missing_file_recovery`: Mocks a clean database environment, runs a list command, and verifies that `budget.json` is auto-initialized cleanly with an empty JSON array `[]`.
  * `test_e2e_corrupt_file_recovery`: Writes broken JSON to the target directory, runs the CLI, and asserts that a warning is logged to `stderr`, `budget.json.bak` preserves the corruption, and `budget.json` is reset safely.
  * `test_e2e_rules_missing_file_recovery` & `test_e2e_rules_corrupt_file_recovery`: Verifies self-healing recovery for `budget-rules.json`.

---

## 🔒 4. Isolating Your Testing Environment

Always direct tests to a temporary directory. The application's database manager respects the `FINANCE_BRO_DB_DIR` environment variable.

### Mockey/Isolated Execution Example
To manual-test the CLI safely without modifying the user's active ledger, run:
```bash
# Create a local test directory
mkdir -p ./scratch/test_db

# Run budget commands pointing to the isolated database
FINANCE_BRO_DB_DIR=./scratch/test_db cargo run -- budget add income 5000 --category Salary

# List transactions from the isolated database
FINANCE_BRO_DB_DIR=./scratch/test_db cargo run -- budget list --json
```

---

## 📋 5. Manual Testing Checklists

When implementing code changes, follow these step-by-step verification checklists to guarantee system integrity.

### Checklist A: Budget Ledger Command Verification
- [ ] **Valid Amount Handling:** Add positive float amounts (e.g., `1200.50`). Ensure negative values or non-numeric strings are rejected with clean error logs.
- [ ] **Date Auto-population:** Add an expense without a `--date` flag. Verify that the saved transaction timestamp matches today's local date (`YYYY-MM-DD`).
- [ ] **Category Filtering:** Add transactions to "Rent" and "Food" categories. Search using `budget list --category Rent` and verify that other categories are filtered out.
- [ ] **JSON Schema Validation:** Run `budget list --json` and verify the output is a valid JSON array matching the structure:
  ```json
  [
    {
      "id": "uuid-or-sequential-id",
      "entry_type": "expense",
      "amount": 1200.5,
      "category": "Rent",
      "desc": "May Rent",
      "date": "2026-05-01"
    }
  ]
  ```

### Checklist B: Investing & Tax Simulator Verification
- [ ] **Compound Interest Math:** Run `invest compound --principal 1000 --monthly 100 --rate 10 --years 10 --json`. Spot check mathematical alignment (compound interest formulas applied monthly).
- [ ] **Holdings File Ingestion:** Create a mock brokerage CSV containing mixed columns. Verify that fuzzy matching parsesQuestrade or Wealthsimple formats.
- [ ] **USD to CAD Conversion:** Supply a ticker priced in USD (e.g., `VOO`). Verify that the asset valuation converts to unified CAD based on the parser's active exchange rate.
- [ ] **Fuzzy Header Mapping:** Ensure headers like "Symbol", "Ticker", "Asset Name", "Book Value", "Market Value" are mapped dynamically.

### Checklist C: Self-Healing Exception Loops
- [ ] **Corrupt JSON Recovery:** Write an invalid file containing `{invalid_syntax}` to `FINANCE_BRO_DB_DIR`. Execute `cargo run -- budget list`.
  - Verify that a `Warning: Corrupted JSON structure detected` is printed to `stderr`.
  - Verify that a `<filename>.json.bak` is written containing the original corrupt text.
  - Verify that a fresh `<filename>.json` containing `[]` is created and the command succeeds cleanly.
- [ ] **Schema Expansion Recovery:** Manually inject old schemas (missing expected JSON fields) and ensure standard default values auto-initialize upon loading.

---

## 🎨 6. Visual Output (Mermaid) Verification

Any command outputting a `--mermaid` visual chart must be strictly checked for format anomalies.
* **Flowcharts (`accounts recommend --mermaid`):** Ensure every text node containing parentheses or special characters is properly quoted.
  * **Correct:** `node1["TFSA (Tax-Free)"]`
  * **Incorrect:** `node1[TFSA (Tax-Free)]` (triggers syntax error)
* **Compound interest curves (`invest compound --mermaid`):** Ensure the `xychart-beta` syntax is respected, defining discrete title, X-axis labels, and series data correctly.
* **Allocation Graphs (`budget summary --mermaid`):** Verify standard `pie` syntax:
  ```mermaid
  pie title Budget Allocations
      "Salary" : 5000.00
      "Rent" : 1200.50
  ```
