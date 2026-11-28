# Detailed Implementation Plan: Multi-Bank Statement Ingestion Engine

**Project:** `finance-bro`  
**Module:** `budget import <file-or-dir-path>`  
**Status:** Ready for Execution  

---

## 🎯 Executive Summary & Objectives

The goal is to expand the `finance-bro budget import` engine beyond the initial Amex, Scotiabank, and PC Mastercard parsers to support **any major Canadian or US credit card and bank account export** seamlessly.

### Core Deliverables
1. **Universal Semantic CSV Parser with Bank Profiles & Headerless Fallback:**
   - Automatically detects and parses CSV exports from **RBC, TD, BMO, CIBC, Simplii, Tangerine, Rogers Bank, Canadian Tire (Triangle), Desjardins, Chase, Capital One, Citi, Apple Card, and Discover**.
   - Handles multi-column descriptions (e.g., RBC `Description 1` + `Description 2`), split `Debit`/`Credit` or `Funds Out`/`Funds In` columns, inverted sign conventions, and headerless CSVs (e.g., TD EasyWeb).
2. **Native Universal OFX / QFX / QBO Parser:**
   - Parses `<STMTTRN>` SGML/XML data blocks supported by 99% of North American banking institutions, providing out-of-the-box compatibility without brittle header matching.
3. **Robust Date & Amount Normalization Engine:**
   - Normalizes various date patterns (`YYYY-MM-DD`, `YYYYMMDD`, `DD/MM/YYYY`, `MM/DD/YYYY`, `D MMM YYYY`).
   - Normalizes currency formats (`$`, `CAD$`, `USD$`, European commas, debit/credit flags).
4. **Integration with Multiset Deduplication & Dynamic Categorization:**
   - Feeds all parsed records into the active user's `BudgetStore` in `budget.json` and classifies them against user-editable `category_rules` in `budget-rules.json`.

---

## 📐 Architecture & Data Flow

```mermaid
flowchart TD
    A["finance-bro budget import <path>"] --> B{"Input Path Resolution"}
    B -->|Directory| C["Discover all .csv, .pdf, .ofx, .qfx, .qbo files"]
    B -->|Single File| D["Process Target File"]
    C --> E["Statement Dispatcher: parse_statement_file"]
    D --> E

    E -->|Extension .ofx / .qfx / .qbo| F["Universal OFX / QFX Parser"]
    E -->|Extension .csv| G{"CSV Header Detection"}
    G -->|Known Bank Signature| H["Bank-Specific Profile (RBC / Chase / BMO / etc.)"]
    G -->|Generic Headers| I["Universal Semantic Fuzzy Header Matcher"]
    G -->|No Headers Found| J["Headerless Heuristic Parser (TD EasyWeb)"]
    E -->|Extension .pdf| K{"PDF Signature Detection"}
    K -->|American Express| L["Amex PDF Parser"]
    K -->|PC Financial| M["PC Mastercard PDF Parser"]

    F --> N["Standardized Vec<ParsedTransaction>"]
    H --> N
    I --> N
    J --> N
    L --> N
    M --> N

    N --> O["Dynamic Categorizer (budget-rules.json rules)"]
    O --> P["Multiset Deduplication Engine"]
    P --> Q["Update budget.json & Output Structured Summary"]
```

---

## 🔍 Supported Statement Schemas & Parsing Rules

### 1. Canadian Financial Institutions

| Institution | Supported Formats | Expected CSV Headers / Patterns | Normalization Rules |
|---|---|---|---|
| **RBC Royal Bank** | CSV, OFX, PDF | `"Account Type","Account Number","Transaction Date","Cheque Number","Description 1","Description 2","CAD$","USD$"` | Concatenate `Description 1` and `Description 2`. Use `CAD$` (fallback `USD$`). Amount is signed (negative = debit). |
| **TD Canada Trust** | CSV, OFX, PDF | Headerless or `Date,Description,Debit,Credit,Balance` | If headerless: Col 0 = Date, Col 1 = Description, Col 2 = Debit (outflow), Col 3 = Credit (inflow). |
| **BMO (Bank of Montreal)** | CSV, OFX, PDF | `Item #,Card #,Transaction Date,Posting Date,Transaction Description,Amount` | Date is `YYYYMMDD` or `MM/DD/YYYY`. Positive amount = expense, negative amount = payment/credit. |
| **CIBC / Simplii** | CSV, OFX, PDF | CIBC: `Date,Description,Debit,Credit`<br>Simplii: `Date,Transaction Details,Funds Out,Funds In` | Parse separate debit/credit or funds out/funds in columns into signed amount. |
| **Tangerine Bank** | CSV, OFX | `Date,Transaction,Name,Memo,Amount` or `Date,Description,Amount` | Negative amount = expense, positive = income/payment. Join `Name` + `Memo` if both present. |
| **Rogers Bank** | CSV, OFX, PDF | `Date,Description,Activity,Amount` or `Transaction Date,Posting Date,Description,Amount` | Standard signed amount or debit/credit. |
| **Canadian Tire (Triangle)** | CSV, PDF | `Transaction Date,Posting Date,Description,Amount` | Standard signed amount. |
| **Desjardins / National Bank** | CSV, PDF | `Date,Description,Débit,Crédit,Solde` / `Montant` | Support French header aliases (`Montant`, `Débit`, `Crédit`). |

### 2. US Financial Institutions

| Issuer | Supported Formats | Expected CSV Headers | Normalization Rules |
|---|---|---|---|
| **Chase** | CSV, QFX, PDF | `Transaction Date,Post Date,Description,Category,Type,Amount,Memo` | Negative = expense/charge, positive = payment/refund. |
| **Capital One** | CSV, QFX, PDF | `Transaction Date,Posted Date,Card No.,Description,Category,Debit,Credit` | Col `Debit` = expense, Col `Credit` = income/payment. |
| **Citi** | CSV, QFX, PDF | `Status,Date,Description,Debit,Credit` | Filter cleared transactions, map Debit vs Credit. |
| **Apple Card** | CSV, OFX, PDF | `Transaction Date,Clearing Date,Description,Merchant,Category,Type,Amount (USD)` | Join `Merchant` or `Description`. Negative/Positive sign mapping. |
| **Discover** | CSV, OFX, PDF | `Trans. Date,Post Date,Description,Amount,Category` | Positive = expense, negative = payment/refund. |

### 3. Universal OFX / QFX / QBO Specification

```xml
<OFX>
  <BANKMSGSRSV1>
    <STMTTRNRS>
      <STMTRS>
        <BANKTRANLIST>
          <STMTTRN>
            <TRNTYPE>DEBIT</TRNTYPE>
            <DTPOSTED>20260225120000</DTPOSTED>
            <TRNAMT>-62.50</TRNAMT>
            <FITID>20260225001</FITID>
            <NAME>COSTCO WHOLESALE</NAME>
            <MEMO>TORONTO ON</MEMO>
          </STMTTRN>
        </BANKTRANLIST>
      </STMTRS>
    </STMTTRNRS>
  </BANKMSGSRSV1>
</OFX>
```

---

## 🛠️ Step-by-Step Implementation Strategy

### Phase 1: Robust Date & Amount Parsing Utilities
- Create a multi-format date parser `parse_flexible_date(date_str: &str) -> Result<String, String>` capable of parsing:
  - ISO: `YYYY-MM-DD`
  - Compact: `YYYYMMDD`
  - Slash/Dash: `DD/MM/YYYY`, `MM/DD/YYYY`, `DD-MM-YYYY`
  - Textual: `DD Mon YYYY` (e.g. `27 Feb 2026`), `Mon DD, YYYY` (e.g. `Feb 27, 2026`)
- Create a currency amount cleaner `parse_currency_amount(amt_str: &str) -> Result<f64, String>` stripping `$`, `CAD$`, `USD$`, and commas.

### Phase 2: Universal Semantic CSV Parser
- Implement `parse_semantic_csv(contents: &str, rules: &BTreeMap<String, String>) -> Result<Vec<ParsedTransaction>, String>`:
  - **Fuzzy Header Matcher:** Match case-insensitive column names against fuzzy synonym sets:
    - **Date:** `date`, `transaction date`, `trans date`, `posting date`, `posted date`, `clearing date`, `date processed`
    - **Description:** `description`, `details`, `transaction description`, `transaction details`, `merchant`, `name`, `payee`, `memo`, `activity` (also support combined `description 1` + `description 2`)
    - **Single Amount:** `amount`, `amount (usd)`, `amount ($)`, `cad$`, `usd$`, `montant`
    - **Split Amounts:** `debit` & `credit`, `funds out` & `funds in`, `débit` & `crédit`, `withdrawals` & `deposits`
  - **Headerless Detection Fallback (e.g., TD EasyWeb):**
    - If no header row is detected, inspect the first 3 rows: if Col 0 parses as a date and Col 2/3 parse as numbers, parse using positional indexing.

### Phase 3: Universal OFX / QFX / QBO Parser
- Implement `parse_ofx_content(contents: &str, rules: &BTreeMap<String, String>) -> Result<Vec<ParsedTransaction>, String>`:
  - Extract `<STMTTRN>...</STMTTRN>` blocks using regex / tag stream extractor.
  - Parse `<DTPOSTED>`, `<TRNAMT>`, `<NAME>`, `<MEMO>`, `<TRNTYPE>`.
  - Handle both XML-compliant (`<TAG>value</TAG>`) and legacy SGML (`<TAG>value\n`) OFX syntax.

### Phase 4: Dispatcher Integration & Format Router
- Update `parse_statement_file(path: &Path, rules: &BTreeMap<String, String>)`:
  - Route `.ofx`, `.qfx`, `.qbo` to `parse_ofx_content`.
  - Route `.csv` to specialized parsers (Amex, Scotiabank, or Universal Semantic CSV fallback).
  - Route `.pdf` to Amex PDF or PC Mastercard PDF (with extensible hooks for future bank PDF layouts).

### Phase 5: Comprehensive Automated Testing & Quality Gates
- **Unit Tests:**
  - Test RBC CSV with split descriptions (`Description 1` + `Description 2`) and signed `CAD$`.
  - Test TD headerless CSV (`Date,Description,Debit,Credit,Balance`).
  - Test BMO CSV with `Item #,Card #,Transaction Date,Posting Date,...`.
  - Test CIBC / Simplii CSV with `Funds Out` / `Funds In`.
  - Test Tangerine CSV (`Date,Transaction,Name,Memo,Amount`).
  - Test Chase CSV (`Transaction Date,Post Date,Description,Category,Type,Amount`).
  - Test Capital One CSV (`Debit`, `Credit`).
  - Test Apple Card CSV (`Merchant`, `Category`, `Amount (USD)`).
  - Test OFX/QFX SGML and XML file imports.
  - Test statement import failure diagnostics (`test_import_all_files_failing_returns_error`).
  - Test category-agnostic source-identity deduplication across merchant rule updates.
  - Test batch ID generation uniqueness with atomic monotonic sequence counters.
- **Integration Tests:**
  - Add end-to-end CLI integration test in `tests/cli_tests.rs` testing directory import with mixed formats (CSV, OFX, PDF).
  - Add integration test for total file failure exit code and error messaging (`test_cli_budget_import_all_failing_error`).
- **Quality Gates:**
  - `cargo fmt --check`
  - `cargo clippy -- -D warnings`
  - `cargo test`
  - `cargo build --release`

---

## 📈 Success Criteria & Verification

| Milestone | Verification Method | Pass Condition |
|---|---|---|
| **Universal Date & Amount Engine** | Unit tests in `budget.rs` | Correctly parses all 6 date formats and currency strings. |
| **Canadian & US CSV Formats** | Unit tests for RBC, TD, BMO, CIBC, Chase, Capital One, Apple Card | 100% accurate extraction of dates, descriptions, and net balances. |
| **Universal OFX/QFX Support** | Sample OFX / QFX unit test | Correctly parses transactions from SGML and XML formats. |
| **Category-Agnostic Deduplication** | Repeated import & rule change tests | Deduplication keys on immutable source identity `(date, type, cents, description, account)`. Modifying rules never produces duplicates. Genuine same-day duplicate charges are preserved. |
| **Import Diagnostics** | Directory failure tests | Detailed per-file failure metrics (`files_failed`) in `ImportSummary`. Non-zero exit on total file failure. |
| **Quality Gates** | `cargo test && cargo clippy -- -D warnings` | Zero compiler warnings, 100% test pass rate. |
