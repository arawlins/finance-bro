# FinanceBro Architecture Document

## 1. System Overview

**FinanceBro** is a high-performance, modular personal finance CLI and autonomous AI agent skill plugin written in Rust. It provides financial ledger management, bank/credit-card statement parsing, portfolio analysis, compounding investment simulations, and regional tax-sheltered account optimization (Canada & USA).

The binary supports dual operational modes:
1. **Interactive Shell for Humans:** Rich terminal tables, structured Markdown cards, and Mermaid.js vector visualizers.
2. **Machine-Readable Interface for AI Agents:** Strict JSON output (`--json` / `-j`) across all subcommands, enabling reliable reasoning chains and programmatic tool use.

```mermaid
flowchart TD
    CLI["CLI Command Input (main.rs)"] --> Dispatch{"Command Dispatch"}
    
    Dispatch -->|"budget"| BudgetMod["Budget Module (src/budget)"]
    Dispatch -->|"invest"| InvestMod["Invest Module (src/invest)"]
    Dispatch -->|"accounts"| AccountsMod["Accounts Module (src/accounts)"]
    Dispatch -->|"profile"| ProfileMod["Profile Module (src/profile)"]
    Dispatch -->|"install"| InstallMod["Install Module (src/install)"]
    
    BudgetMod --> InMemDB[("In-Memory SQLite Engine (BudgetDb)")]
    InMemDB <--> BudgetJSON["budget.json & budget-rules.json"]
    
    InvestMod <--> InvestJSON["investing.json"]
    AccountsMod <--> AccountsJSON["accounts.json"]
    ProfileMod <--> ProfilesJSON["profiles.json"]
```

---

## 2. Architectural Principles

1. **Clean Domain Modeling & Type Safety:** Strongly-typed enums (`TransactionType`, `AccountType`, `MacroCategory`) enforce strict validation at domain boundaries, eliminating fragile stringly-typed logic.
2. **Hybrid Storage Architecture:** 
   - **Persistent Tier:** Clean, human-readable JSON files on disk ensure universal interoperability with external editors, version control, and shell tools.
   - **Compute Tier:** Ephemeral in-memory SQLite tables (`rusqlite`) provide indexed multi-key filtering, multiset deduplication, and declarative SQL aggregations without persistent database locking or migration overhead.
3. **Self-Healing Resilience:** If any persistent storage file is corrupted or structurally malformed, the system creates a timestamped `.bak` snapshot, logs an alert to `stderr`, and initializes a clean schema without terminating the application.
4. **Decoupled, Focused Submodules:** Monolithic files are broken into single-responsibility submodules (`parsers/`, `ledger.rs`, `db.rs`, `rules.rs`, `reporting.rs`, `simulation.rs`, `holdings.rs`) united via clean public module boundaries.
5. **Zero Speculative Logic:** Calculations rely strictly on statutory limits and verifiable math; non-future-proof marginal tax schedules and speculative refund predictions are explicitly omitted.

---

## 3. Codebase Organization

```
src/
├── main.rs                  # CLI entry point, clap argument parsing, lazy user profile routing
├── profile.rs               # Multi-user profile management, birth year validation, username sanitization
├── install.rs               # Skill integration installer (~/.gemini/config/skills/, .agents/skills/)
│
├── budget/                  # Transaction ledger, statement parsing, and cash-flow reporting
│   ├── mod.rs               # Import pipeline orchestrator, public re-exports, test suite
│   ├── db.rs                # In-memory SQLite engine (BudgetDb), indexed tables, SQL aggregations
│   ├── ledger.rs            # Transaction data models, validation, TransactionType & AccountType enums
│   ├── reporting.rs         # Cash flow metrics, date range evaluation, Markdown & Mermaid summaries
│   ├── rules.rs             # Dynamic keyword-to-category rules, user customization (budget rules)
│   └── parsers/             # Statement ingestion engine
│       ├── mod.rs           # Format detector, file dispatch, ParsedTransaction structures
│       ├── csv.rs           # Bank & credit card CSV parsing (Amex, Scotia, RBC, TD, BMO, CIBC, Chase, etc.)
│       ├── ofx.rs           # Open Financial Exchange (OFX/QFX/QBO) SGML parser
│       └── pdf.rs           # Statement PDF text extraction (Amex, PC Financial)
│
├── invest/                  # Portfolio holdings analysis & compounding simulations
│   ├── mod.rs               # InvestingConfig definition, MacroCategory asset rules, public re-exports
│   ├── holdings.rs          # Brokerage CSV parser, fuzzy column matcher, FX converter, asset allocations
│   └── simulation.rs        # Compound interest growth model (CompoundInput)
│
└── accounts/                # Regional tax-sheltered account optimizer (TFSA, RRSP, FHSA, 401k, IRA)
    ├── mod.rs               # Accounts CLI handlers, contribution room interactive flows, test suite
    ├── rules.rs             # Statutory contribution limit engines, ordering prioritizer, saturation check
    └── reporting.rs         # Utilization progress bars, account breakdown cards, Mermaid charts
```

---

## 4. Subsystem Details

### 4.1 Budgeting & In-Memory SQLite Engine (`src/budget`)

The budgeting module maintains transaction histories and categorizes statements from banks and credit card issuers.

```mermaid
flowchart LR
    File["Statement File (CSV, OFX, PDF)"] --> Parser["Statement Parser"]
    Parser --> ParsedTxs["Parsed Transactions"]
    
    subgraph IngestPipeline["Ingestion Pipeline"]
        RulesMatch{"Merchant Rule Match"}
        ParsedTxs --> RulesMatch
        RulesMatch -->|"Custom Rule"| AssignedCat["Assigned Category"]
        RulesMatch -->|"Fallback Keyword"| FallbackCat["Fallback Category"]
        RulesMatch -->|"No Match"| Uncat["Uncategorized Merchant"]
        
        AssignedCat --> MultiSetDedup["Multiset Deduplication (SQL Key Match)"]
        FallbackCat --> MultiSetDedup
        Uncat --> MultiSetDedup
    end
    
    MultiSetDedup --> BudgetDb["In-Memory BudgetDb (SQLite)"]
    BudgetDb --> Dump["db.dump_budget()"]
    Dump --> DiskStore[("budget.json (on disk)")]
```

#### In-Memory SQLite Engine (`BudgetDb`)
- Built using `rusqlite` with the embedded `bundled` feature (no external C library dependencies).
- When a budget operation is invoked:
  1. `budget.json` and `budget-rules.json` are loaded from disk into memory.
  2. `BudgetDb::open_or_load` populates in-memory indexed tables:
     - `transactions` (indexed on `date`, `type`, `category`, and `account`).
     - `category_rules` (indexed on `keyword`).
  3. Queries (filtering, aggregations, deduplication, monthly cash flow) execute entirely in SQLite.
  4. State changes are dumped via `dump_budget()` or `dump_rules()` and serialized back to disk atomically.

#### Deduplication & Multi-Account Segregation
- Deduplication uses an immutable 5-tuple source identity multiset: `(date, type, amount_cents, description, account)`.
- Bank cash-flows (`account: bank`) are strictly segregated from credit card expenses (`account: credit_card`). Credit card payments recorded on credit card statements are ignored to prevent double-counting income or expenses.

---

### 4.2 Investment Simulator & Holdings Classifier (`src/invest`)

The investing subsystem models portfolio growth and analyzes brokerage holdings statements.

#### Multi-Tier Holdings Classification
When ingesting brokerage CSV files (Questrade, Wealthsimple, TD, BMO, etc.), tickers are mapped into asset allocations through a 4-tier resolution pipeline:
1. **Tier 1 (Static Registry):** Recognized major broad-market ETFs (e.g., `VFV`, `XEQT`, `ZAG`, `CASH.TO`).
2. **Tier 2 (Text Heuristics):** Substring analysis of security descriptions (e.g., "Treasury", "Bond", "Index").
3. **Tier 3 (User Overrides):** Custom user-defined ticker-to-category mappings stored in `investing.json` under `holdings_overrides`.
4. **Tier 4 (Unclassified Fallback):** Unmatched tickers default to `Growth: Other Equities` and are flagged with `[Unclassified]`, prompting autonomous agents to register an override.

#### Simulation Engine
- Parameter objects (`CompoundInput`, `OutputOptions`) encapsulate calculation parameters.
- Context-aware defaults: If principal or monthly contributions are omitted, the simulation can auto-resolve them from live portfolio assets (`--use-portfolio`) and budget monthly savings surplus (`--use-savings`).

---

### 4.3 Regional Accounts Advisor (`src/accounts`)

The accounts engine tracks tax-sheltered contribution rooms and generates prioritized savings recommendations based on statutory limits:

#### Supported Regimes
- **Canada (CA):**
  - **TFSA:** Cumulative statutory room based on age (since 2009 / age 18) with prior year withdrawal restoration.
  - **FHSA:** \$8,000 annual accumulation up to a \$40,000 lifetime limit, with home-buying intent prioritization.
  - **RRSP:** Earned income accumulation (18% up to the statutory CRA cap) with deduction savings.
- **United States (US):**
  - **401(k):** Employer-sponsored pre-tax retirement plan.
  - **IRA / Roth IRA:** Individual retirement accounts evaluated based on income phase-outs.
  - **HSA:** Triple-tax-advantaged healthcare savings account for qualifying high-deductible plans.

#### Ordering Engine
Prioritization follows an institutional waterfall:
1. Employer Matching (Instant 100% return).
2. First Home Savings Account (FHSA) if homeownership is a goal.
3. TFSA vs. RRSP/Traditional vs. Roth, prioritized dynamically based on current income level and account saturation.
4. Taxable / Non-Registered Brokerage Accounts.

---

## 5. Storage Architecture & Directory Layout

Data is isolated per user profile within standard application data paths:

```
~/.finance-bro/
├── profiles.json                      # User profile registry (username, birth_year)
└── users/
    └── <username>/                    # Isolated user directory (default: "default")
        ├── budget.json                # Transaction ledger records
        ├── budget-rules.json          # User-defined merchant category keyword rules
        ├── investing.json             # Holdings overrides, target allocations & historical actual_allocations by holdings file date
        └── accounts.json              # Saved contribution room and balances
```

### Self-Healing Data Access Flow

```mermaid
flowchart TD
    Read["Read JSON from Disk"] --> Parse{"JSON Parse Valid?"}
    Parse -- Yes --> Memory["Hydrate In-Memory Structs"]
    Parse -- No --> Backup["Rename file to <filename>.json.bak"]
    Backup --> Warn["Emit Warning to stderr"]
    Warn --> Default["Initialize Clean Default Struct"]
    Default --> WriteClean["Save Clean JSON to Disk"]
```

---

## 6. Verification & Quality Gates

Every code change in this repository is strictly validated against four automated quality gates:

```bash
# 1. Formatting standard
cargo fmt --check

# 2. Zero-warning compiler & linter gate
cargo clippy -- -D warnings

# 3. Complete test suite (Unit, CLI E2E, and Storage Recovery)
cargo test

# 4. Optimized release compilation
cargo build --release
```
