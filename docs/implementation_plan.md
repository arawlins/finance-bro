# Implementation Plan - Rust Financial CLI with Holdings Analysis & Multi-OS CI/CD

This plan outlines the design and architecture for building a robust, high-performance command-line interface (CLI) in **Rust**. This CLI is optimized for LLM "skill/plugin" execution and manual developer usage.

In addition to core budgeting, registered accounts, and a dynamic holdings analyzer, this plan incorporates a production-grade **CI/CD deployment pipeline using GitHub Actions** to compile and distribute native binaries for **macOS (Intel & Apple Silicon), Windows, and Linux**.

---

## Technical Architecture & Decisions

> [!IMPORTANT]
> **1. Language Choice:** Rust
> We use Rust to compile a single, fast, self-contained binary with sub-millisecond startup times. This eliminates environment dependencies for the LLM execution environment.

> [!NOTE]
> **2. Visualization Strategy:** Markdown + Mermaid.js
> Instead of rendering static images to the disk, the CLI formats and outputs standard Mermaid.js syntax. When the LLM parses the output, it wraps this inside a standard ````mermaid```` codeblock, allowing the chat UI to dynamically render full vector-graphic charts of compounding curves, expense categories, or portfolio holdings asset allocations.

> [!TIP]
> **3. Split JSON Data Persistence & Multi-User Partitioning:**
> User profile registries and split data persistence files prevent bloat and corruption:
> * `~/.finance-bro/profiles.json` (Centralized user registry tracking usernames and birth years)
> * `~/.finance-bro/users/<username>/budget.json` (User transaction history)
> * `~/.finance-bro/users/<username>/investing.json` (Custom ticker overrides, target allocations, and historical CAD snapshots per asset group keyed by holdings file date)
> * `~/.finance-bro/users/<username>/accounts.json` (Saved registered account contribution room metadata)

---

## Command Architecture

The Rust binary is named `finance-bro`.

```
finance-bro [global options: -u/--user <name>, -b/--birth-year <year>, -j/--json, --markdown, -V/--version]
├── budget
│   ├── add <income|expense|return> <amount> --category <cat> [--desc <desc>] [--date <YYYY-MM-DD>] [--account <bank|credit-card>]
│   ├── import <file-or-dir-path> [--dry-run] [-j/--json] [--markdown]
│   ├── rules <list|add|remove> [--keyword <KW>] [--category <CAT>] [-j/--json] [--markdown]
│   ├── list [--type <income|expense|return>] [--category <cat>] [--account <bank|credit-card>] [--limit <n>] [-j/--json] [--markdown]
│   └── summary [-j/--json] [--markdown] [-m/--mermaid]
├── invest
│   ├── compound [--principal <number>] [--monthly <number>] --rate <percent> --years <number> [--use-portfolio] [--use-savings] [-j/--json] [--markdown] [-m/--mermaid]
│   └── holdings <csv-file-path> [--fx-rate <rate>] [-j/--json] [--markdown] [-m/--mermaid]
├── accounts
│   ├── info <tfsa|rrsp|fhsa|roth_ira|traditional_ira|hsa> [--country <CA|US>] [-j/--json] [--markdown]
│   ├── recommend [--income <number>] [--age <number>] [--home-goal] [--country <CA|US>] [--province <ON|BC|AB|QC>] [-j/--json] [--markdown]
│   ├── tfsa [--add <amount>] [--withdraw <amount>] [--contributions <amount>] [-j/--json] [--markdown]
│   ├── fhsa [--add <amount>] [--withdraw <amount>] [--contributions <amount>] [--opened-year <year>] [-j/--json] [--markdown]
│   ├── rrsp [--add <amount>] [--withdraw <amount>] [--room <amount>] [--contributions <amount>] [-j/--json] [--markdown]
│   └── summary [-j/--json] [--markdown] [-m/--mermaid]
└── install [--project] [--uninstall]
```

> [!NOTE]
> For the comprehensive multi-bank statement ingestion plan (Universal Semantic CSV, OFX/QFX/QBO, and Modular PDF statement parsing), see [`docs/statement_import_plan.md`](statement_import_plan.md).

---

## Context-Aware Accounts Advisor & Cash Flow Engine

The `accounts` subsystem provides intelligent, personalized savings recommendations by bridging personal budget data and registered tax account utilization:

### 1. Parameter Auto-Inference
* **Age Resolution:** When `--age` is omitted, the engine infers current age from the registered profile birth year (`profiles.json`).
* **Gross Income Resolution:** When `--income` is omitted, the engine computes annualized earned income by analyzing historical `Salary` / payroll deposits in `budget.json` via `budget::get_estimated_annual_income()`.

### 2. Live Saturation & Overflow Priority Shifting
* Tracks current contributions and limits across **TFSA**, **RRSP**, and **FHSA** in `accounts.json`.
* Flags accounts with depleted contribution capacity as `[100% MAXED - SHIFT TO NEXT]`, dynamically routing subsequent savings into remaining tax-sheltered or non-registered vehicles.

### 3. Actionable Monthly Dollar Allocations
* Extracts net monthly savings surplus (`budget::get_average_monthly_savings()`) from bank statements.
* Generates concrete monthly dollar contribution targets per vehicle (e.g. FHSA up to \$8,000/yr annual limit, TFSA up to annual CRA limit, RRSP up to available room, and remaining surplus to taxable accounts).

### 4. RRSP Room Auto-Estimation & Tax Refund Calculation
* Auto-estimates current-year RRSP room at 18% of gross earned income up to statutory CRA maximums (\$33,810 for 2026).
* Computes estimated marginal tax savings on planned RRSP contributions using 2026 progressive combined federal and provincial marginal tax schedules (`ON`, `BC`, `AB`, `QC`) or blended Canadian and US single federal schedules.

### 5. Unified Accounts Dashboard (`accounts summary`)
* Generates cross-vehicle portfolio overviews displaying Total Room, Contributed Assets, Remaining Room, and Utilization Percentages across TFSA, RRSP, and FHSA.
* Emits ASCII tables, Markdown tables, structured JSON, and Mermaid pie charts (`pie title "Registered Accounts Utilization (CAD)"`).

---

### 1. Classification Database (Static Symbol Maps)
The engine maintains an internal lookup dictionary for standard Canadian and US ETFs/Equities:

| Symbol (Base) | Macro Category | Sub-group | Description |
| :--- | :--- | :--- | :--- |
| **CASH** | Safe | Cash | High Interest Savings ETF |
| **XIG**, **XGB**, **XCB**, **XRB**, **XHY**, **LQD**, **BND**, **AGG**, **TLT**, **VAB**, **ZAG** | Safe | Bonds | Government & Corporate Bonds |
| **XPF**, **CPD**, **PFF**, **ZPR** | Safe | Preferred Shares | Preferred Stock Investments |
| **XIU**, **EWC**, **VCN**, **XIC**, **VDY**, **XRE**, **REI.UN**, **ZRE**, **VRE** | Growth | Canadian | Canadian Equities, Dividends & REITs |
| **XSP**, **XQQ**, **CUD**, **ILCB**, **XMC**, **FUTY**, **UTES**, **VOO**, **SPY**, **QQQ**, **VTI**, **IVV**, **IYR**, **VNQ**, **XLRE**, **XMD**, **XCS**, **IWM** | Growth | US | US Equities, Dividends, REITs & Sectors |
| **XIN**, **XEF**, **VIU**, **VXUS**, **IXUS**, **IEFA**, **EFA**, **XEM**, **VEE**, **VWO**, **EEM**, **IEMG**, **CGR**, **WREI**, **VNQI** | Growth | International | International Equities, Dividends, REITs & Emerging Markets |

*Unidentified symbols default to **Growth (Other Equities)***.

### 2. Universal Semantic Column Mapper & Currency Provenance
The parser dynamically reads the first line of the target CSV file to detect the schema layout:
* **Fuzzy headers mapping:** Standardizes columns dynamically based on synonyms (e.g. `QTY`, `Units`, `Shares` -> Quantity).
* **Sanitization:** Cleans dollar signs, quotes, and commas to prevent parsing failures.
* **Explicit Currency Conversion:** Converts foreign USD assets to CAD using an explicit, user-customizable exchange rate (`--fx-rate`, defaulting to `1.36`). Tracks position-level currency provenance (`original_currency`, `original_market_value`, `fx_rate_applied`, `market_value_cad`) and emits warnings when currency headers are missing.

### 3. Visual Visualizations (Mermaid Output)
When run with `--mermaid`, the tool generates two adjacent Mermaid diagrams:
1. **Asset Allocation (Safe vs Growth Split)**
   ```text
   pie title "Portfolio Allocation: Safe vs Growth"
       "Safe" : 40.0
       "Growth" : 60.0
   ```
2. **Sub-group Breakdown**
   ```text
   pie title "Detailed Asset Class Breakdown"
       "Bonds" : 21.0
       "Preferred Shares" : 17.0
       "Cash" : 2.0
       "US" : 23.0
       "Canadian" : 22.0
       "International" : 15.0
   ```

---

## Multi-OS Binary Distribution (GitHub Actions CI/CD)

To make it incredibly easy for users and LLM sandbox environments to download and run `finance-bro` natively, we establish a GitHub Actions workflow `.github/workflows/release.yml`.

### Target Build Matrix
* **Linux (x86_64):** Target `x86_64-unknown-linux-musl` (Statically linked standalone binary for any Linux distro).
* **Windows (x86_64):** Target `x86_64-pc-windows-msvc` (Compiles standalone `.exe` with static CRT).
* **macOS (Intel - x86_64):** Target `x86_64-apple-darwin`.
* **macOS (Apple Silicon - aarch64):** Target `aarch64-apple-darwin` (Native execution for M1/M2/M3/M4 chips).

### CI/CD Workflow Triggers
* **Release creation:** Runs when a tag matching `v*` (e.g. `v0.1.0`) is pushed, creating a published GitHub Release and attaching all compiled binaries automatically.
* **Manual execution:** `workflow_dispatch` allows developers to trigger builds manually at any time.

---

## Project Structure

```
finance-bro/
├── .cargo/
│   └── config.toml            <-- Windows static CRT compiler configuration
├── .github/
│   └── workflows/
│       ├── ci.yml             <-- Automated formatting, clippy, test, and doc quality gates
│       └── release.yml        <-- Multi-OS cross-compilation & GitHub Release publisher
├── Cargo.toml                 <-- Package publishing metadata & dependencies
├── LICENSE                    <-- MIT License
├── AGENTS.md                  <-- Core operational manual & JSON schema for AI agents
├── SKILL.md                   <-- AI assistant skill definition & step-by-step playbooks
├── docs-agent.md              <-- LLM Documentation Agent operational manual & standards
├── test-agent.md              <-- Test Agent operational manual & quality gate protocols
├── src/
│   ├── main.rs                <-- Main binary router & global argument setup
│   ├── profile.rs             <-- User profile registry, input sanitization & birth year validation
│   ├── budget.rs              <-- Budget ledger model, statement importer & summary logic
│   ├── invest.rs              <-- Compounding formulas, holdings parser & Mermaid builders
│   ├── accounts.rs            <-- Tax engines, FHSA/TFSA/RRSP managers & recommendation advisor
│   ├── install.rs             <-- Automated AI assistant skill registration & removal logic
│   └── storage.rs             <-- File system DB helpers with self-healing file recovery
├── tests/
│   ├── cli_tests.rs           <-- End-to-End CLI command integration tests
│   └── storage_tests.rs       <-- Database persistence & corruption recovery E2E tests
└── docs/
    ├── implementation_plan.md    <-- System architecture & implementation blueprint
    ├── statement_import_plan.md  <-- Multi-bank statement ingestion specifications
    └── test_plan.md              <-- Comprehensive test matrix & verification criteria
```
