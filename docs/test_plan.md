# Test Plan - FinanceBro Rust CLI

This document outlines the comprehensive testing strategy for the `finance-bro` CLI binary. It covers automated unit tests, manual CLI testing procedures, and systematic validation of happy paths, non-happy paths, and boundary edge cases.

---

## 1. Budgeting Module (`budget`)

### Happy Paths
* **TC-BUD-01: Add Valid Transaction (Manual)**
  * *Command:* `finance-bro budget add expense 12.50 --category "Food" --desc "Lunch at Subway" --date "2026-05-23"`
  * *Expected Output:* Confirmation message indicating the transaction was saved, displaying transaction ID and formatted details.
* **TC-BUD-02: Add Transaction with Default Date**
  * *Command:* `finance-bro budget add income 2500.00 --category "Salary"`
  * *Expected Output:* Transaction saved successfully. Date is automatically set to today's local system date (`YYYY-MM-DD`).
* **TC-BUD-03: Filtered Listings**
  * *Command:* `finance-bro budget list --type expense --category "Food" --limit 5`
  * *Expected Output:* An ASCII table displaying only the last 5 expenses categorized under "Food".
* **TC-BUD-04: Budget Summary**
  * *Command:* `finance-bro budget summary [--json] [--markdown]`
  * *Expected Output:* Aggregate financial metrics (total income, total expenses, net balance, category breakdown) along with the active date range covered by the transactions (e.g. `2026-01-10 to 2026-05-20` or `N/A` if empty).
* **TC-BUD-05: Budget Summary (Mermaid)**
  * *Command:* `finance-bro budget summary --mermaid`
  * *Expected Output:* A valid Mermaid pie chart matching the `pie title "Monthly Expenses by Category"` schema, with proportional allocations representing actual transaction totals.

### Non-Happy Paths
* **TC-BUD-05: Zero or Negative Amounts**
  * *Command:* `finance-bro budget add expense -50.00 --category "Gear"` or `finance-bro budget add expense 0.00 --category "Empty"`
  * *Expected Output:* Graceful user-facing error message: `Error: Amount must be a positive number greater than zero.` Exits with code `1`.
* **TC-BUD-06: Malformed Dates**
  * *Command:* `finance-bro budget add expense 10.00 --category "Food" --date "23-05-2026"` or `--date "not-a-date"`
  * *Expected Output:* Graceful error: `Error: Invalid date format. Please use YYYY-MM-DD.` Exits with code `1`.
* **TC-BUD-07: Missing/Corrupted File Load**
  * *Scenario:* Delete/rename `~/.finance-bro/budget.json` or write corrupt syntax like `{invalid_json}` into it, then run `budget list`.
  * *Expected Output:*
    * If missing: Silently creates a new empty transaction file and outputs a clean empty state message.
    * If corrupted: Prints `Error: Corrupt data file detected. Backing up and initializing a clean storage file.` to stderr and resets file gracefully.

### Edge Cases
* **TC-BUD-08: Extremely Large Numbers (Overflow)**
  * *Command:* `finance-bro budget add income 999999999999.99 --category "Lotto"`
  * *Expected Output:* CLI processes it safely without integer overflow or float rounding errors. Summary handles wide numbers without breaking ASCII table borders.
* **TC-BUD-09: Category Special Characters & Spaces**
  * *Command:* `finance-bro budget add expense 4.50 --category "Coffee & Tea/Cafés"`
  * *Expected Output:* Processes category correctly. Summary groupings and search queries for `"Coffee & Tea/Cafés"` match exactly.
* **TC-BUD-10: Statement Import & Multiset Deduplication (CSV & PDF) [AUTOMATED in `tests/cli_tests.rs` and `src/budget.rs`]**
  * *Command:* `finance-bro budget import <path>`
  * *Expected Output:* Parses Amex CSV, Scotiabank CSV, and PC Mastercard PDF statements. Accurately maps transactions, amounts, and dates, while skipping existing duplicates on repeated imports.
* **TC-BUD-11: Dynamic Category Rules Management [AUTOMATED in `tests/cli_tests.rs` and `src/budget.rs`]**
  * *Command:* `finance-bro budget rules add --keyword "SWEETGREEN" --category "Dining"` / `finance-bro budget rules list` / `finance-bro budget rules remove --keyword "SWEETGREEN"`
  * *Expected Output:* Correctly adds, persists to `budget-rules.json` (or `users/<username>/budget-rules.json`), lists in ASCII/JSON/Markdown, and removes merchant keyword rules.

---

## 2. Investing & Compounding Module (`invest`)

### Happy Paths
* **TC-INV-01: Basic Compounding Sim**
  * *Command:* `finance-bro invest compound --principal 10000 --monthly 500 --rate 7 --years 20`
  * *Expected Output:* ASCII table displaying progression at Year 0, Year 5, Year 10, Year 15, Year 20. Net Future Value matches within ±$1 of standard compounding formulas.
* **TC-INV-02: Compounding Sim with Mermaid**
  * *Command:* `finance-bro invest compound --principal 5000 --monthly 100 --rate 6 --years 10 --mermaid`
  * *Expected Output:* Standard Markdown with a dynamic Mermaid line chart (`xychart-beta`) depicting cumulative contribution vs. compound growth.

### Non-Happy Paths
* **TC-INV-04: Negative Rates, Principal, or Out-of-Bounds Percentages [AUTOMATED in `src/invest.rs` and `tests/cli_tests.rs`]**
  * *Command:* `finance-bro invest compound --principal -100 --monthly 10 --rate 5 --years 10` or `finance-bro invest compound --rate 150.0`
  * *Expected Output:* Graceful error: `Error: Annual rate must be between 0% and 100%.` Exits with code `1`.
* **TC-INV-05: Excessive Duration**
  * *Command:* `finance-bro invest compound --principal 1000 --monthly 100 --rate 6 --years 300`
  * *Expected Output:* Rejects inputs above 100 years to prevent unnecessary processing and float overflow: `Error: Investment duration must be between 1 and 100 years.`

### Edge Cases
* **TC-INV-06: Zero Return Rate / Zero Contribution**
  * *Command:* `finance-bro invest compound --principal 10000 --monthly 0 --rate 0 --years 10`
  * *Expected Output:* Outputs a flat growth curve where final value strictly equals initial principal ($10,000). Rounding is exact.

---

## 3. Canadian Tax Advisor Module (`accounts`)

### Happy Paths
* **TC-ACC-02: Recommendation for First Home Buyer**
  * *Command:* `finance-bro accounts recommend --income 75000 --age 25 --home-goal`
  * *Expected Output:* Recommends **FHSA** as Priority 1 (rationale details immediate tax deduction and tax-free withdrawal for home purchases), followed by TFSA, and then RRSP.
* **TC-ACC-03: Recommendation for High Earner (No Home Goal)**
  * *Command:* `finance-bro accounts recommend --income 140000 --age 40`
  * *Expected Output:* Recommends **RRSP** as Priority 1 to maximize the high-marginal tax bracket deduction, followed by TFSA.
* **TC-ACC-04: Context-Aware Recommendation with Inferred Arguments & Provincial Schedules [AUTOMATED in `tests/cli_tests.rs`]**
  * *Command:* `finance-bro accounts recommend --home-goal --province ON --json`
  * *Expected Output:* Automatically infers age from profile birth year (`profiles.json`) and gross income from historical `Salary` transactions in `budget.json`. Applies Ontario combined federal/provincial marginal tax schedule and returns metadata (`tax_year: 2026`, `province: "ON"`, `is_estimate: true`).
* **TC-ACC-05: Account Saturation & Priority Shifts**
  * *Scenario:* Execute `accounts recommend` when TFSA or FHSA is 100% maxed in `accounts.json`.
  * *Expected Output:* Marks saturated accounts as `[100% MAXED - SHIFT TO NEXT]` and shifts monthly savings surplus to subsequent priority vehicles.
* **TC-ACC-06: RRSP Tax Deduction Estimate**
  * *Scenario:* Execute `accounts recommend --markdown`
  * *Expected Output:* Previews estimated marginal tax deduction refund on planned RRSP contributions.

### Non-Happy Paths
* **TC-ACC-07: Invalid Age or Income**
  * *Command:* `finance-bro accounts recommend --income -5000 --age 20` or `--age 199`
  * *Expected Output:* Rejects inputs: `Error: Age must be between 0 and 120. Income must be positive.`

### Edge Cases
* **TC-ACC-08: Minor Under Age 18 [AUTOMATED in `src/accounts.rs`]**
  * *Command:* `finance-bro accounts recommend --income 12000 --age 16`
  * *Expected Output:* Recommendation recognizes user is under 18 (cannot legally open TFSA or FHSA in Canada). Rationale advises using standard savings accounts or parent-sponsored RESPs until age 18.
* **TC-ACC-09: Boundary Tax Bracket Income**
  * *Command:* `finance-bro accounts recommend --income 100000 --age 30`
  * *Expected Output:* Runs recommendation stably and selects appropriate prioritization based on standard low vs. high bracket heuristics.

---

## 4. CSV Holdings Parser (`invest holdings`)

### Happy Paths
* **TC-HLD-01: Parse Format A (Questrade)**
  * *Command:* `finance-bro invest holdings accountPositions.csv`
  * *Expected Output:* ASCII table listing Symbol, Description, Quantity, Market Value, Macro Category, and Sub-group. Outputs correct aggregate totals.
* **TC-HLD-02: Parse Format B (Wealthsimple Report) with Explicit FX Rate [AUTOMATED in `tests/cli_tests.rs`]**
  * *Command:* `finance-bro invest holdings holdings-report-2026-05-21.csv --fx-rate 1.36 --json`
  * *Expected Output:* Successfully parses, records position-level provenance (`original_currency`, `original_market_value`, `fx_rate_applied`, `market_value_cad`), and applies custom exchange rate to foreign USD assets.
* **TC-HLD-03: Dynamic Categorization & Mermaid Output**
  * *Command:* `finance-bro invest holdings accountPositions.csv --mermaid`
  * *Expected Output:* Produces two clean Mermaid pie charts: Portfolio Allocation (Safe vs Growth) and Detailed Asset Class Breakdown.

### Non-Happy Paths
* **TC-HLD-04: Completely Invalid File Type**
  * *Command:* `finance-bro invest holdings src/main.rs` (a Rust source file)
  * *Expected Output:* Identifies file is not a valid positions report: `Error: Could not detect a valid holdings column structure (Total QTY or Market Value columns are missing).`
* **TC-HLD-05: Missing File**
  * *Command:* `finance-bro invest holdings non_existent_file.csv`
  * *Expected Output:* Graceful error: `Error: File not found at path: non_existent_file.csv`

### Edge Cases
* **TC-HLD-06: Unclassified Assets (Tier 3 Fallback)**
  * *Scenario:* Parse a CSV containing a random custom stock symbol (e.g. `XYZ:CA` with description `XYZ INC`).
  * *Expected Output:* Classifies asset as **Growth (Other Equities)** and appends an `[Unclassified]` tag, alerting the user or LLM to customize classification in `investing.json`.
* **TC-HLD-07: Wealthsimple Footer Clean-up**
  * *Scenario:* Parse `holdings-report-2026-05-21.csv` which contains blank lines and footer info like `"As of 2026-05-21 21:26 GMT-04:00"`.
  * *Expected Output:* Skips the footer row and blank rows gracefully, only parsing actual portfolio position rows.
* **TC-HLD-08: Target Allocations & Variance Analysis [AUTOMATED in `tests/cli_tests.rs`]**
  * *Scenario:* Execute `invest holdings <path> --json` with `target_allocations` defined in `investing.json`.
  * *Expected Output:* Emits `target_allocations` and computed `variances` per asset group in the JSON/Markdown allocation summary. Warns when target allocations sum does not equal 100%.
* **TC-HLD-09: Historical Asset Group Snapshots & Holdings Date Resolution [AUTOMATED in `src/invest/holdings.rs` & `tests/cli_tests.rs`]**
  * *Scenario:* Execute `invest holdings` on brokerage CSVs with `"As of YYYY-MM-DD..."` footer rows, `YYYY-MM-DD` dated filenames (e.g. `holdings-report-2026-05-21.csv`), or standard undated filenames.
  * *Expected Output:* Resolves the holdings file date in priority order (`As of` content ➔ filename date ➔ file `mtime`), updates `last_holdings_date`, and records the actual CAD dollar values for each Macro category and Asset Sub-Group under `actual_allocations[<holdings-date>]` in `investing.json` while preserving prior historical snapshots.

---

## 5. Data Storage & File Recovery Engine (`storage`)

This section validates the robustness of our thread-safe split JSON file manager (`~/.finance-bro/`). These scenarios are **fully automated as End-to-End (E2E) integration tests** in our codebase.

### Happy Paths
* **TC-STO-01: Auto-Initialization of Directories and Files [AUTOMATED in `tests/storage_tests.rs`]**
  * *Scenario:* Completely delete the `~/.finance-bro/` directory, then run any command (e.g. `finance-bro budget list`).
  * *Expected Output:* The CLI automatically detects the directory is missing, creates `~/.finance-bro/`, creates a valid empty `budget.json` (array `[]`), and outputs a clean empty state message instead of crashing.

### Non-Happy Paths
* **TC-STO-02: Corrupted JSON Syntax Recovery (Self-Healing) [AUTOMATED in `tests/storage_tests.rs`]**
  * *Scenario:* Manually write invalid syntax (e.g., `{invalid: json_format}`) into `~/.finance-bro/budget.json`, then execute `finance-bro budget list`.
  * *Expected Output:*
    1. The CLI catches the deserialization error.
    2. To protect the user's data, it safely moves/renames the corrupted file to `budget.json.bak`.
    3. It initializes a brand new, valid clean `budget.json`.
    4. It prints a warning to `stderr`: `Warning: Corrupted JSON structure detected in budget.json. Backing up to budget.json.bak and initializing a clean database.`
    5. The command finishes executing safely.
* **TC-STO-03: Schema Mismatch Detection**
  * *Scenario:* Manually edit `~/.finance-bro/accounts.json` to have valid JSON syntax but invalid business schemas (e.g. `"age": "twenty-five"` or missing required variables), then run `finance-bro accounts recommend`.
  * *Expected Output:* The CLI parses the JSON but fails validation. It triggers the same self-healing path (renaming to `accounts.json.bak`, initializing default profile settings, and warning the user).

---

## 6. Accounts Contribution Managers & Dashboard (`accounts tfsa`, `accounts fhsa`, `accounts rrsp`, `accounts summary`)

This section documents the test plan for tracking user contribution room, FHSA lifecycle, withdrawals, and the unified portfolio dashboard.

### Happy Paths
* **TC-ACC-TFSA-01: Interactive TFSA Setup [AUTOMATED in `tests/cli_tests.rs`]**
  * *Inputs:* Birth year `1995`, total contributions so far `15000`
  * *Expected Output:* Saves profile details to `accounts.json`. Calculates total TFSA room ($89,000 for 2026) and remaining room ($74,000).
* **TC-ACC-FHSA-01: FHSA Setup & Lifecycle Management [AUTOMATED in `tests/cli_tests.rs`]**
  * *Command:* `finance-bro accounts fhsa --contributions 5000 --opened-year 2023 --json`
  * *Expected Output:* Calculates accumulated FHSA room (\$8,000/yr starting 2023 up to \$40,000 lifetime cap), updates contributions to \$5,000, and returns structured JSON with `remaining_room`.
* **TC-ACC-FHSA-02: FHSA Additions and Withdrawals [AUTOMATED in `tests/cli_tests.rs`]**
  * *Command:* `finance-bro accounts fhsa --add 2000` and `finance-bro accounts fhsa --withdraw 1500`
  * *Expected Output:* Correctly adds to contributions and decreases contributions on withdrawal, updating stored values and remaining room.
* **TC-ACC-RRSP-01: Interactive RRSP Setup [AUTOMATED in `tests/cli_tests.rs`]**
  * *Inputs:* RRSP room `25000`, total contributions so far `10000`
  * *Expected Output:* Saves profile details to `accounts.json`. Calculates remaining RRSP room ($15,000).
* **TC-ACC-RRSP-02: Auto-Estimated RRSP Room from Income [AUTOMATED in `src/accounts.rs`]**
  * *Scenario:* Execute `accounts rrsp` when earned income is present in budget history and `--room` is omitted.
  * *Expected Output:* Automatically calculates RRSP room at 18% of gross earned income up to annual CRA maximums.
* **TC-ACC-ADD-01: Add TFSA/RRSP Contributions [AUTOMATED in `tests/cli_tests.rs`]**
  * *Command:* `finance-bro accounts tfsa --add 1500` and `finance-bro accounts rrsp --add 3000`
  * *Expected Output:* Increments stored contributions in `accounts.json`, displays the newly added amount, updated total contributions, and recalculated remaining room.
* **TC-ACC-WITHDRAW-01: Subtract TFSA/RRSP Contributions [AUTOMATED in `tests/cli_tests.rs`]**
  * *Command:* `finance-bro accounts tfsa --withdraw 1000` and `finance-bro accounts rrsp --withdraw 500`
  * *Expected Output:* Decrements stored contributions in `accounts.json`, displays withdrawal confirmations, updated total contributions, and recalculated remaining room. Warns TFSA users about next-year carry-forward, and RRSP users about lost contribution room.
* **TC-ACC-SUM-01: Unified Accounts Summary Dashboard [AUTOMATED in `tests/cli_tests.rs`]**
  * *Command:* `finance-bro accounts summary [--json] [--markdown] [--mermaid]`
  * *Expected Output:* Produces a unified overview table across TFSA, RRSP, and FHSA displaying total room, contributed capital, remaining capacity, and utilization percentage. `--mermaid` renders a visual pie chart breakdown of sheltered assets vs remaining room.

### Non-Happy Paths
* **TC-ACC-ERR-01: Negative Additions or Withdrawals**
  * *Command:* `finance-bro accounts tfsa --add -500` or `finance-bro accounts tfsa --withdraw -100`
  * *Expected Output:* Graceful error: `Error: Cannot add a negative contribution amount.` / `Error: Cannot withdraw a negative amount.` Exits with code `1`.
* **TC-ACC-ERR-02: Withdraw More Than Contributed**
  * *Command:* `finance-bro accounts tfsa --withdraw 999999` (exceeds stored contributions)
  * *Expected Output:* Graceful error preventing negative contribution totals: `Error: Cannot withdraw $999999.00 because total contributions so far are only $XXXX.00.` Exits with code `1`.
* **TC-ACC-ERR-03: View Uninitialized Profile**
  * *Scenario:* Run `finance-bro --json accounts tfsa` before completing interactive setup.
  * *Expected Output:* Returns a JSON error: `Account profile not initialized. Please run 'accounts tfsa' interactively first.` Exits with code `1`.
* **TC-ACC-ERR-04: Exceeding FHSA Lifetime Limit**
  * *Scenario:* Enter contributions > \$40,000.00 for FHSA.
  * *Expected Output:* Graceful error: `Error: Lifetime FHSA contributions cannot exceed $40,000.00.` Exits with code `1`.

---

## 7. User Profiles & Multi-User Data Partitioning (`--user`, `profiles.json`)

This section documents the test plan for user profile setup, input sanitization, registry management, and user data isolation.

### Happy Paths
* **TC-USR-01: Multi-User Switching & Isolation [AUTOMATED in `tests/cli_tests.rs`]**
  * *Command:* `finance-bro --user alice budget add income 3000` and `finance-bro --user bob budget add income 4500`
  * *Expected Output:* Registers both Alice and Bob in `~/.finance-bro/profiles.json`. Creates isolated data directories `users/alice/budget.json` and `users/bob/budget.json`. Transactions and account calculations remain 100% segregated.
* **TC-USR-02: Input Sanitization on Name and Birth Year [AUTOMATED in `src/profile.rs`]**
  * *Unit Tests:* Validates usernames (`alex`, `alice_99`, `bob-smith`) and valid birth years (`1900`, `1995`, `2026`).
  * *Expected Output:* Trims whitespace cleanly and accepts valid profiles.
* **TC-USR-03: Global Birth Year CLI Parameter [AUTOMATED in `tests/cli_tests.rs`]**
  * *Command:* `finance-bro -b 1992 --json accounts tfsa -c 20000`
  * *Expected Output:* Non-interactively updates active user profile's birth year to `1992` and sets TFSA contributions to `20000`. Returns structured JSON with `birth_year: 1992`.
* **TC-ACC-NONINT-01: Non-Interactive RRSP Room & Contribution Setup [AUTOMATED in `tests/cli_tests.rs`]**
  * *Command:* `finance-bro accounts rrsp -r 30000 -c 12000 --json`
  * *Expected Output:* Non-interactively sets current year RRSP room to `30000` and contributions to `12000`. Returns structured JSON with `remaining_room: 18000`.

### Non-Happy Paths
* **TC-USR-ERR-01: Path Traversal and Illegal Characters [AUTOMATED in `tests/cli_tests.rs` and `src/profile.rs`]**
  * *Command:* `finance-bro --user "../hacker" budget summary` or inputs containing `/`, `\`, `*`, `?`
  * *Expected Output:* Graceful error: `Error: Username cannot contain path traversal sequences or slashes.` Exits with code `1`.
* **TC-USR-ERR-02: Out of Bound Birth Years [AUTOMATED in `src/profile.rs`]**
  * *Inputs:* `1899`, `2027`, `abc`, `1995.5`
  * *Expected Output:* Rejects inputs with a user-friendly message: `Error: Birth year must be between 1900 and 2026.`

---

## 8. Integration & Installation (`install`)

This section documents the test plan for the automated AI assistant skill registration and `SKILL.md` distribution.

### Happy Paths
* **TC-INS-01: Global Skill Installation (Manual)**
  * *Command:* `finance-bro install`
  * *Expected Output:* Successfully writes `SKILL.md` to global agent configuration directories (e.g. `~/.gemini/config/skills/finance-bro/SKILL.md`, `~/.agents/skills/finance-bro/SKILL.md`) and outputs a success summary detailing the number of installed locations.
* **TC-INS-02: Project-Scoped Skill Installation [AUTOMATED in `tests/cli_tests.rs`]**
  * *Command:* `finance-bro install --project`
  * *Expected Output:* Successfully writes `SKILL.md` to local workspace configuration directories (e.g. `./.agents/skills/finance-bro/SKILL.md`, `./.gemini/skills/finance-bro/SKILL.md`), creates missing parent directories gracefully, and outputs a project-scoped success message.

---

## 9. Universal Multi-Bank Statement Ingestion (`budget import`)

This section documents test cases for statement imports across Canadian and US financial institutions in CSV, PDF, and OFX/QFX/QBO formats.

### Automated Test Cases
* **TC-STMT-01: Universal Semantic CSV Parser for Canadian Banks [AUTOMATED in `src/budget.rs`]**
  * *Test:* `test_parse_rbc_csv`, `test_parse_td_headerless_csv`, `test_parse_bmo_csv`, `test_parse_cibc_simplii_csv`, `test_parse_tangerine_csv`.
  * *Expected Output:* Correctly normalizes split descriptions (RBC `Description 1` + `Description 2`), headerless formats (TD EasyWeb), custom inverted amounts (BMO), split debit/credit columns (CIBC/Simplii), and signed amounts (Tangerine).
* **TC-STMT-02: Universal Semantic CSV Parser for US Issuers [AUTOMATED in `src/budget.rs`]**
  * *Test:* `test_parse_chase_and_capital_one_csv`, `test_parse_apple_card_and_discover_csv`.
  * *Expected Output:* Normalizes Chase, Capital One, Apple Card, and Discover transactions, using native statement category fallbacks when rules return General.
* **TC-STMT-03: Universal OFX / QFX / QBO Parser [AUTOMATED in `src/budget.rs` and `tests/cli_tests.rs`]**
  * *Test:* `test_parse_ofx_content`, `test_cli_budget_import`.
  * *Expected Output:* Parses `<STMTTRN>` SGML and XML transaction records across `<DTPOSTED>`, `<TRNAMT>`, `<NAME>`, and `<MEMO>`.
* **TC-STMT-04: Multi-Format Date & Currency Sanitization [AUTOMATED in `src/budget.rs`]**
  * *Test:* `test_parse_flexible_date`, `test_parse_currency_amount`.
  * *Expected Output:* Handles ISO, YYYYMMDD, compact OFX, slash/dash formats, textual dates, currency signs (`$`, `CAD$`, `USD$`), and accounting parentheses.
* **TC-STMT-05: Category-Agnostic Multiset Deduplication [AUTOMATED in `src/budget.rs` and `tests/cli_tests.rs`]**
  * *Test:* `test_import_path_and_deduplication`, `test_cli_budget_import`.
  * *Expected Output:* Deduplication is keyed by immutable source identity `(date, type, cents, description, account)`. Modifying category rules or re-importing statements skips duplicates without generating redundant rows. Genuine duplicate charges with identical amounts on the same day are preserved via multiset frequency counting.
* **TC-STMT-06: Statement Import Failure Diagnostics [AUTOMATED in `src/budget.rs` and `tests/cli_tests.rs`]**
  * *Test:* `test_import_all_files_failing_returns_error`, `test_cli_budget_import_all_failing_error`.
  * *Expected Output:* `ImportSummary` tracks `files_failed` (`filename` and `error` strings). If all statement files fail to parse, the command exits with a non-zero exit status and descriptive error message.
* **TC-STMT-07: Monotonic Collision-Resistant Transaction IDs [AUTOMATED in `src/budget.rs`]**
  * *Test:* `test_unique_transaction_ids_in_batch`.
  * *Expected Output:* Transaction IDs use nanosecond timestamps and monotonic atomic sequence counters (`{ms}_{ns}_{counter}`), preventing collisions during high-speed batch imports.

