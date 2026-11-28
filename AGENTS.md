# Agent Instructions - Utilizing the FinanceBro Skill Crate

Welcome, AI Agent! This repository is a dedicated **Rust-based financial command-line interface (CLI)**. The `finance-bro` binary is designed to serve as a fast, reliable "skill" or "plugin" for you to perform financial simulations, manage ledgers, and analyze brokerage files for users.

Here is your manual on how to interface with and run this tool autonomously.

---

## 🤖 Core Agent Guidelines

1. **Always Use JSON Mode (`--json` or `-j`) or Markdown Mode (`--markdown`):** 
   * When executing subcommands to retrieve data for your own reasoning chains or downstream processing, pass the `-j` or `--json` flags. This guarantees pure machine-readable structured output instead of ASCII tables.
   * When displaying responses to the user directly, you can pass the `--markdown` flag. This outputs clean, pre-formatted Markdown tables and metadata cards ready for native display in chat streams.
2. **Utilize Mermaid.js Mode (`--mermaid` or `-m`) for User Displays:**
   * When the user asks for a visual summary (cash flows, growth curves, or asset distributions), execute the command with the `--mermaid` flag. **You must wrap the resulting output in a standard ````mermaid```` markdown block in your final chat response** so the user's chat window renders it as a native visual vector graph.
3. **Check Version information:**
   * Pass `-V` or `--version` globally to retrieve the active binary build version (`finance-bro 1.0.0`).
4. **Execute in the Repository Root:**
   * The Rust codebase is located at the root of the project. Run your cargo tests or compilation directly at the root (`cargo run -- <args>`).
5. **Enforce Rust Quality Gates on Code Changes:**
   * Whenever you modify or expand the Rust source code, you **must** execute our local quality gates before concluding your work to guarantee zero warnings, formatting errors, or regression bugs:
     * **Formatting Check:** Run `cargo fmt --check` (or `cargo fmt` to auto-format your changes).
     * **Clippy Linter:** Run `cargo clippy -- -D warnings` (the codebase must compile with absolutely zero warnings or lints).
     * **Test Suites:** Run `cargo test` (both internal unit tests and file-system E2E integration tests must pass 100% successfully).
     * **Release Build:** Run `cargo build --release` after your changes are complete.
6. **Project Structure**
   - The project is organized as a unified, modular Rust crate (`finance-bro`):
     - `src/main.rs`: CLI argument parsing, clap command definitions, and subcommand dispatch.
     - `src/budget/`: Budgeting ledger, SQLite persistent storage, category rules engine, and format parsers (CSV, OFX/QFX/QBO, PDF).
     - `src/invest/`: Compounding interest simulations, portfolio holdings analysis, fuzzy CSV header resolution, and currency conversion.
     - `src/accounts/`: Regional tax-advantaged account estimators (TFSA, FHSA, RRSP), contribution room tracking, and account recommendation engine.
     - `src/profile.rs`: Multi-user profile management, active user registry, and input sanitization.
     - `src/storage.rs`: Atomic JSON file persistence with recovery engine and Unix permission hardening.
     - `src/install.rs`: Agent skill installer and project-level skill manager.
   - Update documentation using `docs-agent.md` as a guideline.
   - Update tests using `test-agent.md` as a guideline.


---

## 🛠️ CLI Schema & Command Interface

Invoke commands using: `cargo run --release -- [global options] <command> <subcommand> [options]` (or call the precompiled binary `./target/release/finance-bro`).

### Global Options:
* **`-u, --user <username>`**: Target a specific user profile (isolates stored budget, investing, and account data under `users/<username>/`).
* **`-b, --birth-year <year>`**: Set or update active user profile's birth year in `profiles.json`.
* **`-j, --json`**: Output strictly as machine-readable JSON (available on all subcommands).
* **`--markdown`**: Output formatted in Markdown (available on all subcommands).
* **`-V, --version`**: Print binary version.

### 1. Budgeting Ledger (`budget`)
* **`budget add <income|expense|return> <amount> --category <cat> [--desc <desc>] [--date <YYYY-MM-DD>] [--account <bank|credit-card>]`**
  * *Notes:* Date defaults automatically to today's local system date if omitted. Account defaults to `bank`. Amount must be positive.
* **`budget import <file-or-dir-path> [--dry-run]`**
  * *Notes:* Imports statement files from CSV (Amex, Scotiabank, RBC, TD, BMO, CIBC, Tangerine, Chase, Capital One, etc.), OFX/QFX/QBO, or PDF (Amex, PC Financial Mastercard). Pass `--dry-run` (`-d`) to preview extracted records and inspect `uncategorized_merchants` without writing to disk. Automatically categorizes records to their source accounts (`bank` vs `credit_card`), ignores credit card payments on credit card statements (preventing double-counted income), categorizes merchant refunds/credits as `Return`, resolves transaction dates and categories, and prevents duplicate entries using multiset deduplication. Supports `--json` and `--markdown`.
* **`budget rules <list|add|remove>`**
  * *Notes:* Manage dynamic merchant categorization rules:
    * `budget rules list [--json|--markdown]`: View all registered keyword-to-category mappings.
    * `budget rules add --keyword <KW> --category <CAT>`: Register a new merchant keyword mapping in `budget-rules.json`.
    * `budget rules remove --keyword <KW>`: Delete an existing keyword rule.
* **`budget list [--type <income|expense|return>] [--category <cat>] [--account <bank|credit-card>] [--limit <n>]`**
  * *Notes:* Used to search, filter, and paginate ledger transaction histories by type, category, and account. Supports `--json` and `--markdown`.
* **`budget summary [--mermaid]`**
  * *Notes:* Computes monthly cash flow based on bank statements (if imported; otherwise omitted/marked as not calculated), and calculates categorized monthly expenses across credit card statements and bank statements (excluding credit card bill payment transfers to avoid double-counting). Supports `--json` and `--markdown`. Use `--mermaid` to trigger a category allocation pie chart.

### 2. Investing Simulator (`invest`)
* **`invest compound [--principal <number>] [--monthly <number>] --rate <percent> --years <number> [--use-portfolio] [--use-savings] [--mermaid]`**
  * *Notes:* Simulates compounding deposits (rates constrained to 0-100%). Context-aware: automatically pulls starting principal from latest imported portfolio holdings (`--use-portfolio`) and monthly contributions from budget average savings surplus (`--use-savings`) if omitted. Supports `--json` and `--markdown`. Use `--mermaid` to output a dynamic timeline growth curve (`xychart-beta`).
* **`invest holdings <csv-file-path> [--fx-rate <rate>] [--mermaid]`**
  * *Notes:* Dynamic holdings parser. Fuzzy matches column headers to resolve Questrade, Wealthsimple, TD, BMO, and Excel sheets natively. Explicitly tracks original currency, applied FX rate, and CAD market value. Pass `--fx-rate <rate>` to specify custom USD/CAD exchange rate (defaults to 1.36). Saves total portfolio balance (`last_portfolio_value_cad`), holdings file date (`last_holdings_date`), and a historical snapshot of CAD dollar values per Macro category and asset sub-group (`actual_allocations` keyed by holdings file date) in `investing.json`. Supports `--json` and `--markdown`.

### 3. Regional Accounts Advisor (`accounts`)
* **`accounts recommend [--income <number>] [--age <number>] [--home-goal] [--country <CA|US>]`**
  * *Notes:* Context-aware accounts advisor. Automatically infers current age from profile birth year (`profiles.json`) and gross income from budget salary history if omitted. Accounts for live account saturation (maxed accounts shift priorities) and calculates actionable monthly cash flow allocations based on budget savings surplus. Supports `--json` and `--markdown`.
* **`accounts tfsa [--add <number>] [--withdraw <number>] [--contributions <number>]`**
  * *Notes:* Manages TFSA room. Pass `--contributions` (`-c`) to set contributions non-interactively without prompting. Birth year can be set via global `-b` flag or profile registry `profiles.json`. Updates and displays calculations. Supports `--json` and `--markdown`.
* **`accounts fhsa [--add <number>] [--withdraw <number>] [--contributions <number>] [--opened-year <year>]`**
  * *Notes:* Manages First Home Savings Account (FHSA) room with $8,000/yr accumulation and $40,000 lifetime cap. Pass `--contributions` (`-c`) and `--opened-year` (`-y`) to set non-interactively. Supports `--json` and `--markdown`.
* **`accounts rrsp [--add <number>] [--withdraw <number>] [--room <number>] [--contributions <number>]`**
  * *Notes:* Manages RRSP room. Automatically auto-estimates current year room based on earned income (18% up to CRA cap) if room is not manually specified. Pass `--room` (`-r`) and `--contributions` (`-c`) to set RRSP contribution room and contributions non-interactively without prompting. Updates and displays calculations. Supports `--json` and `--markdown`.
* **`accounts summary [--mermaid]`**
  * *Notes:* Unified dashboard displaying all tax-sheltered accounts (TFSA, RRSP, FHSA), total sheltered assets, remaining contribution capacity, and utilization percentages. Supports `--json`, `--markdown`, and `--mermaid` (pie chart breakdown).

### 4. Integration (`install`)
* **`install [--project] [--uninstall]`**
  * *Notes:* Embeds and copies the `SKILL.md` instruction file natively into AI assistant configuration directories globally (e.g. `~/.gemini/config/skills/`). Pass `--project` to install locally inside the current workspace instead (e.g. `.agents/skills/`). Pass `--uninstall` (`-u`) to remove previously installed skill files.

---

## 🧠 Self-Healing Dynamic Classification Loops

`finance-bro` features dual self-healing categorization loops for both investment holdings and budgeting statements.

### Loop 1: Budget Statement Merchant Ingestion (`budget import`)
When ingesting statements, unrecognized merchants are flagged as `Uncategorized` and listed under `uncategorized_merchants`:

```mermaid
flowchart TD
    A["Parse Statement File"] --> B{"Matches rule in budget-rules.json category_rules?"}
    B -- Yes --> C["Assign rule category"]
    B -- No --> D{"Matches fallback universal keywords?"}
    D -- Yes --> E["Assign fallback category"]
    D -- No --> F["Mark as Uncategorized & collect merchant name"]
    F --> G["Agent maps merchant using 'budget rules add'"]
    G --> H["Re-run import with 100% precision!"]
```

### Loop 2: Holdings & Portfolio Classification (`invest holdings`)
If the holdings parser encounters a new or niche fund it cannot categorize, it lists the ticker under `"Other Equities"` and appends an **`[Unclassified]`** tag in the JSON or text response.

```mermaid
flowchart TD
    A["Parse CSV Row"] --> B{"Tier 1: Is symbol in static list?"}
    B -- Yes --> C["Use static category"]
    B -- No --> D{"Tier 2: Analyze Name/Description text?"}
    D -- Match Found --> E["Assign matched category"]
    D -- No Match --> F{"Tier 3: Check user overrides in investing.json?"}
    F -- Yes --> G["Use override category"]
    F -- No --> H["Default to Growth: Other Equities & flag as Unclassified"]
```

### Your Autonomous Recovery Action:
When you notice an `[Unclassified]` ticker in the tool's output:
1. **Search / Analyze:** Use your internal knowledge base or web search tools to identify the ticker's primary asset focus (e.g. *Bonds, Cash, US, Canadian, International, Preferred Shares*).
2. **Update Overrides:** The CLI reads user-defined mappings from `~/.finance-bro/investing.json`. Read that file using file tools, and append the ticker mapping directly to `holdings_overrides`:
   ```json
   {
     "holdings_overrides": {
       "VFV": "US",
       "VEE": "International"
     }
   }
   ```
3. **Re-run:** Re-run the holdings analysis command. The parser will now read your custom mapping, resolving the asset allocation with 100% mathematical precision!

---

## 📁 Storage Architecture & Recovery
User profiles are registered at `~/.finance-bro/profiles.json`. User data files are partitioned under `~/.finance-bro/users/<username>/`:
* `budget.json` (Vector array of ledger transactions)
* `budget-rules.json` (Dynamic category rules `category_rules`)
* `investing.json` (Holdings overrides, target allocations, and historical CAD snapshots in `actual_allocations` keyed by holdings file date)
* `accounts.json` (Saved tax contribution room metadata)

*Note:* If you write malformed structures to these files, the database manager's built-in self-healing recovery engine will safely move your corrupted file to `<filename>.json.bak`, log a stderr warning, and initialize a clean array or configuration to prevent app crashes. Feel free to inspect `.json.bak` to debug any write errors.
