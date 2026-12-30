---
name: finance-bro
description: Personal Finance CLI Skill for AI Agents. Use for analyzing investment holdings, rebalancing portfolios, ingesting credit card/bank statements, and managing budget ledgers.
---

# LLM Agent Skill Manual - FinanceBro Skill & Optimization Engine

Welcome, AI Agent! This skill manual guides you on how to leverage the `finance-bro` CLI as an autonomous financial copilot across four core workflows:
1. **Budgeting & Statement Ingestion Optimizer (`budget import`, `budget rules`, `budget summary`)**
2. **Portfolio Holdings & Rebalancing Optimizer (`invest holdings`)**
3. **Context-Aware Growth Simulations (`invest compound`)**
4. **Registered Accounts Advisory & Tax Optimization (`accounts recommend`, `accounts summary`)**

---

## 👤 Pre-Flight Check: User Profile Initialization (`profiles.json`)

Before running any `finance-bro` commands, verify that an active user profile exists in `~/.finance-bro/profiles.json`:

1. **Check `profiles.json`:** Read `~/.finance-bro/profiles.json` and inspect `"active_user"` and `"profiles"`.
2. **Prompt for Name & Birth Year if Missing:** If `~/.finance-bro/profiles.json` does not exist, has no profiles, or `"active_user"` is empty (or set to `"default"` without an explicit user setup), **stop and ask the user for their name and birth year** before running CLI commands (since `--json` and `--markdown` modes bypass interactive terminal prompts and would otherwise fall back to a default birth year of `2004`).
3. **Register & Activate Profile:** Once the user provides their name and birth year, pass `-u <name> -b <YYYY>` on your next `finance-bro` invocation (e.g., `finance-bro -u <name> -b <YYYY> ...`). This persists their profile and sets `"active_user"` as the default in `profiles.json` for all subsequent commands.

```json
{
  "active_user": "alex",
  "profiles": {
    "alex": {
      "name": "alex",
      "birth_year": 2004
    }
  }
}
```

---

# Part 1: Budgeting & Statement Ingestion Optimizer

Your objective is to ingest bank (Chequing, Savings) and credit card statements (CSV, PDF, OFX/QFX/QBO), detect unclassified merchants, resolve merchant classifications dynamically via standard categories into `category_rules`, and produce clean financial breakdowns.

### 💡 Cash Flow vs. Expense Tracking Semantics
* **Bank Statements (`bank`):** Used to calculate **Monthly Cash Flow** ($\text{Bank Inflows} - \text{Bank Outflows}$ including debt/credit card bill payments). If no bank statements are imported, Cash Flow is marked as not calculated (`null` in JSON).
* **Credit Card Statements (`credit_card`):** Used to itemize and analyze **Categorized Expenses** (e.g. Groceries, Dining, Shopping).
* **Double-Counting Prevention:** Credit card bill payments made from the bank account (category `Credit Card Payment`) are counted as bank cash outflows, but **excluded from expense category totals** to prevent double-counting the itemized card transactions. Direct bank withdrawals (e.g. Interac payments, rent, utility bills) are categorized and included in expense totals.

## 🎯 Core Objectives of Budgeting Ingestion
1. **Preview & Extract Statements:** Run `budget import <path> --dry-run --json` to extract raw records, detect account types (`Bank` vs `Credit Card`), and identify any unmapped vendors.
2. **Resolve Uncategorized Merchants:** For any vendor in `"uncategorized_merchants"`, use your world knowledge or web search to map the merchant to a standard category.
3. **Save Category Rules:** Update `category_rules` in `~/.finance-bro/users/<username>/budget-rules.json` or run `budget rules add --keyword "<MERCHANT>" --category "<CAT>"`.
4. **Commit & Deduplicate:** Run `budget import <path>` to commit transactions with 100% classification precision and multiset deduplication.

---

## 🛠️ The Budgeting Operational Workflow

```mermaid
flowchart TD
    Start["1. User provides statement(s)"] --> DryRun["Run 'budget import <path> --dry-run --json'"]
    DryRun --> DetectUncat{"Any 'uncategorized_merchants'?"}
    
    DetectUncat -- Yes --> Identify["2. Identify merchant category via world knowledge/search"]
    Identify --> SaveRules["3. Run 'budget rules add' or update category_rules in budget-rules.json"]
    SaveRules --> ReDryRun["Re-run 'budget import <path> --dry-run' to verify 0 unmapped"]
    ReDryRun --> DryRun
    
    DetectUncat -- No --> Commit["4. Run 'budget import <path>' (commits transactions)"]
    Commit --> Summary["5. Run 'budget summary --markdown' and 'budget summary --mermaid'"]
    Summary --> Done["Present summary & charts to user"]
```

---


## 🏷️ Standard Category Taxonomy & Match Semantics
When mapping unclassified vendors, **strictly** assign one of the standard categories below:
* **Matching Rule:** The engine uses **case-insensitive substring matching**.
* **Precedence:** When multiple keywords match a transaction description, the **longest matching keyword takes precedence**.

| Standard Category | Scope & Examples |
| :--- | :--- |
| **Groceries** | Supermarkets, food markets, bakeries, butcher shops (e.g. Loblaws, Metro, Costco, Sobeys, No Frills) |
| **Dining** | Restaurants, fast food, coffee shops, bars, cafes (e.g. Tim Hortons, Starbucks, McDonald's, Uber Eats) |
| **Transportation** | Fuel, transit, tolls, rideshare, auto repair (e.g. Shell, Petro-Canada, Presto, 407 ETR, Uber) |
| **Home** | Rent, mortgage, furniture, home improvement, condo fees (e.g. Home Depot, Canadian Tire, IKEA, Rona) |
| **Utilities** | Electricity, water, natural gas, mobile, internet (e.g. Rogers, Bell, Telus, Enbridge, Alectra, Hydro) |
| **Entertainment** | Streaming, movies, games, events, books (e.g. Netflix, Spotify, Cineplex, Apple.com, Steam, Disney) |
| **Shopping** | Apparel, electronics, general retail, gifts (e.g. Amazon, Zara, Winners, Marshalls, Best Buy, Dollarama) |
| **Health** | Doctor, dentist, physiotherapy, pharmacies, clinics (e.g. Shoppers Drug Mart, Rexall, medical clinics) |
| **Fitness** | Gym memberships, fitness studios, sports gear (e.g. GoodLife, yoga, martial arts, sporting goods) |
| **Personal Care** | Hair salons, barbers, spa, cosmetics (e.g. salons, barbershops, Sephora, beauty care) |
| **Travel** | Airlines, hotels, foreign merchants, vacation transit (e.g. Air Canada, hotels, Dufry, Airbnb) |
| **Insurance** | Life, auto, home, health insurance (e.g. Manulife, Sun Life, Desjardins, CAA) |
| **Taxes** | CRA tax payments, government fees, tax returns (e.g. CRA, Revenue Canada, Tax Amount) |
| **Income** | General income deposits and miscellaneous earnings |
| **Salary** | Payroll deposits, wages, consulting income (e.g. Payroll Deposit, Direct Deposit, Salary) |
| **Credit Card Payment** | Credit card statement payoffs & balance settlements (e.g. Payment Received, MB-Credit Card) |
| **Transfer** | Bank transfers, e-transfers, cash withdrawals, internal moves (e.g. Interac, E-Transfer, ABM) |
| **Education** | Tuition, school fees, certification courses |
| **Pets** | Veterinary clinics, pet food & supplies (e.g. PetSmart) |
| **Return** | Merchant refunds, store credits, and returned purchases |
| **Reimbursement** | Insurance claims, benefit payouts, and expense reimbursements (e.g. Green Shield, Sun Life, Manulife) |
| **Other** | Miscellaneous unclassified or general expenses |

---

## 🔄 Step-by-Step Budget Import Playbook

### Step 1: Preview Ingestion via Dry Run
Execute dry run to inspect extracted amounts, detected account types, and unmapped vendors:
```bash
finance-bro budget import <file-or-dir-path> --dry-run --json
```

Inspect `"uncategorized_merchant_details"`, `"files"`, and `"valid_categories"` in the JSON output:
```json
{
  "files": [
    {
      "filename": "activity.csv",
      "detected_account_type": "Credit Card",
      "total_read": 25
    }
  ],
  "total_read": 25,
  "imported_count": 25,
  "uncategorized_count": 3,
  "uncategorized_merchants": [
    "SWEETGREEN TORONTO",
    "SHELL OIL 102",
    "INDIGO BOOKS"
  ],
  "uncategorized_merchant_details": [
    {
      "raw_description": "SWEETGREEN TORONTO",
      "sample_amount": 18.50,
      "sample_date": "2026-05-12",
      "count": 2
    }
  ],
  "valid_categories": [
    "Groceries", "Dining", "Transportation", "Home", "Utilities",
    "Entertainment", "Shopping", "Health", "Fitness", "Personal Care",
    "Travel", "Insurance", "Taxes", "Income", "Salary", "Credit Card Payment",
    "Transfer", "Education", "Pets", "Return", "Reimbursement", "Other"
  ],
  "is_dry_run": true
}
```

### Step 2: Add Merchant Rules
For each uncategorized vendor, determine its standard category and register it (the CLI automatically validates standard categories):
```bash
finance-bro budget rules add --keyword "SWEETGREEN" --category "Dining"
finance-bro budget rules add --keyword "SHELL" --category "Transportation"
finance-bro budget rules add --keyword "INDIGO" --category "Shopping"
```
*(Alternatively, edit `~/.finance-bro/users/<username>/budget-rules.json` under `category_rules` directly).*

### Step 3: Commit the Import
Run the import command without `--dry-run`:
```bash
finance-bro budget import <file-or-dir-path> --json
```

### Step 4: Display Visual Summary
Generate the updated budget overview and Mermaid pie chart (run `--markdown` and `--mermaid` as separate commands, since `--mermaid` outputs only the chart):
```bash
finance-bro budget summary --markdown
finance-bro budget summary --mermaid
```
*Wrap the mermaid code in standard ````mermaid```` codeblocks when responding to the user.*

---

# Part 2: Portfolio Holdings & Rebalancing Optimizer

This section guides you on how to act as a **Holdings & Rebalancing Optimizer** for users by leveraging the `finance-bro` CLI's `invest holdings` feature. 

Your objective is to ingest a user's holdings report, identify asset classes, dynamically classify untracked funds via a self-healing look-up loop, compute portfolio allocation variances against targets, and suggest mathematically optimal trades to rebalance the portfolio.

---

## 🧭 Investment Philosophy: Balanced & Diversified

All portfolio analysis, target allocation design, and rebalancing guidance should follow two core principles:

* **Balanced:** Maintain a split between **Safe** assets (Bonds, Preferred Shares, Cash) and **Growth** assets (Equities). A typical split is **60/40 (Growth/Safe)** for most investors. You can suggest a higher Growth share for investors under 40 years old (e.g., **70/30**).
* **Diversified:** Prefer broad **ETFs**, invest across **Canadian, U.S., and International** assets, and hold roughly **20–25%** of the portfolio in **U.S. dollars (USD)**.

---

## 🎯 Core Objectives of Holdings Optimization
1. **Ingest Brokerage Files:** Run the `invest holdings` parser on standard CSV uploads.
2. **Resolve Unclassified Assets:** Parse the position report to find `[Unclassified]` tickers, look up their classification, and update the override database (`~/.finance-bro/users/<username>/investing.json`) dynamically.
3. **Calculate Variances:** Measure real-world asset class allocations against the user's defined targets.
4. **Suggest Precise Trades:** Formulate rebalancing plans (Buy-only with new cash, or complete Sell/Buy trades) to return the portfolio to its target allocation.

---

## 🛠️ The Holdings Operational Workflow

```mermaid
flowchart TD
    Start["1. Parse Brokerage CSV"] --> Ingest["Run 'invest holdings <path>' with --json or --markdown"]
    Ingest --> DetectUnclassified{"Any '[Unclassified]' or 'Other Equities'?"}
    
    DetectUnclassified -- Yes --> Lookup["2. Lookup ticker asset class or ask user"]
    Lookup --> UpdateOverrides["3. Save to ~/.finance-bro/users/<username>/investing.json under holdings_overrides"]
    UpdateOverrides --> ReRun["Re-run 'invest holdings' to verify resolution"]
    ReRun --> Ingest
    
    DetectUnclassified -- No --> CalculateVariance["4. Calculate Target vs Actual Variances"]
    CalculateVariance --> Rebalance{"Is variance above threshold?"}
    
    Rebalance -- Yes --> SuggestTrades["5. Suggest precise Buy/Sell trades or Cash Allocation"]
    Rebalance -- No --> Done["Done! Portfolio is aligned"]
    SuggestTrades --> Done
```

---

## 📁 Storage & Configuration Architecture

User profiles are registered at `~/.finance-bro/profiles.json`. User data files are partitioned under `~/.finance-bro/users/<username>/` (or `$FINANCE_BRO_DB_DIR` in test settings):
* **Investing Path:** `~/.finance-bro/users/<username>/investing.json` (or `$FINANCE_BRO_DB_DIR/investing.json`)
* **Budgeting Path:** `~/.finance-bro/users/<username>/budget.json` (or `$FINANCE_BRO_DB_DIR/budget.json`)
* **Category Rules Path:** `~/.finance-bro/users/<username>/budget-rules.json` (or `$FINANCE_BRO_DB_DIR/budget-rules.json`)
* **Accounts Path:** `~/.finance-bro/users/<username>/accounts.json` (or `$FINANCE_BRO_DB_DIR/accounts.json`)

### Investing Schema (`investing.json`):
```json
{
  "holdings_overrides": {
    "VFV": "US",
    "VEE": "International",
    "TD.PR.S": "Preferred Shares"
  },
  "target_allocations": {
    "Macro: Growth": 60.0,
    "US": 23.0,
    "Canadian": 22.0,
    "International": 15.0,
    "Macro: Safe": 40.0,
    "Bonds": 21.0,
    "Preferred Shares": 17.0,
    "Cash": 2.0
  },
  "actual_allocations": {
    "2026-05-21": {
      "Macro: Growth": 60000.0,
      "US": 25000.0,
      "Canadian": 20000.0,
      "International": 15000.0,
      "Macro: Safe": 40000.0,
      "Bonds": 21000.0,
      "Preferred Shares": 17000.0,
      "Cash": 2000.0
    }
  },
  "last_portfolio_value_cad": 100000.0,
  "last_holdings_date": "2026-05-21"
}
```
* **`target_allocations` & `actual_allocations` Keys:** Only Macro categories (`Macro: Growth`, `Macro: Safe`) and Asset Sub-Groups (`US`, `Canadian`, `International`, `Bonds`, `Preferred Shares`, `Cash`) belong in `target_allocations` and `actual_allocations`—**never** add individual ETF ticker symbols to `target_allocations`.
* **Holdings File Date Resolution:** When `invest holdings` runs, it automatically records the portfolio's CAD dollar snapshot under `actual_allocations[<YYYY-MM-DD>]` and updates `last_holdings_date` using the date of the holdings file (extracted in priority order from `"As of YYYY-MM-DD..."` CSV content, a `YYYY-MM-DD` date in the filename, or the file's `mtime`).

### Valid Asset Groups & Macro-Categories
When assigning mappings, you must strictly use one of the standard asset sub-groups:

| Macro-Category | Valid Asset Sub-Group (`holdings_overrides` Value) | Typical Representative ETFs / Assets |
| :--- | :--- | :--- |
| **Growth** | `US` *(Equities, Dividends, REITs, Sectors)* | VFV, XSP, XQQ, VOO, SPY, IYR, VNQ, XMD, XCS |
| **Growth** | `Canadian` *(Equities, Dividends, REITs)* | XIU, EWC, VCN, XIC, VDY, XRE, REI.UN |
| **Growth** | `International` *(Equities, Dividends, REITs, Emerging Markets)* | XIN, XEF, VIU, XEM, VEE, VWO, CGR, WREI |
| **Safe** | `Bonds` | XIG, XGB, XCB, XRB, XHY, LQD, BND |
| **Safe** | `Preferred Shares` | XPF, CPD, PFF, ZPR |
| **Safe** | `Cash` | CASH, PSA, High-Interest Savings |

---

## 🔄 Step-by-Step Holdings Playbook

### Step 1: Ingest and Detect Unclassified Tickers
Execute the holdings parser against the user's uploaded portfolio CSV:
```bash
finance-bro invest holdings <csv-file-path> --json
```

Inspect the output's `"positions"` list. Search for any elements that have `"is_unclassified": true` or whose `"symbol"` is appended with `[Unclassified]`.
* **Example Output Snippet:**
  ```json
  {
    "symbol": "VFV",
    "description": "VANGUARD S&P 500 INDEX ETF",
    "quantity": 100,
    "market_value_cad": 12840.0,
    "subgroup": "Unclassified (Other Equities)",
    "macro_category": "Unclassified",
    "is_unclassified": true,
    "account_type": "TFSA"
  }
  ```

---

### Step 2: Self-Healing Dynamic Classification Loop
If you detect any unclassified symbols:

1. **Search & Identify:** 
   * **Note:** The unclassified equity **might not be an ETF; it could be an individual company stock** (e.g., Shopify, Apple, Royal Bank of Canada).
   * If it is an individual company stock, classify it based on its corporate headquarters or primary exchange listing:
     * **US-listed stocks & assets** (e.g., Apple `AAPL`, Microsoft `MSFT`, US REITs) ➔ `US`
     * **Canadian-listed stocks & assets** (e.g., Shopify `SHOP`, Royal Bank `RY`, Canadian REITs) ➔ `Canadian`
     * **International/Emerging stocks & assets** (e.g., ASML, TSMC, global REITs) ➔ `International`
   * If it is an ETF or mutual fund, identify its underlying asset allocation mix (e.g. S&P 500, broad bonds, REITs) and map to the most accurate subgroup.
   * Perform a web search or look up the ticker in your knowledge base (e.g., `"SHOP stock primary listing"` or `"VFV ETF asset class allocation"`).
   * If search results are ambiguous or you lack search capability, **ask the user directly**.
2. **Update the Configuration File:**
   * Read the existing `~/.finance-bro/users/<username>/investing.json` file.
   * Parse the JSON and locate the `"holdings_overrides"` block.
   * Append the new ticker symbol as the key and the matched standard asset group as the value.
   * **Do NOT overwrite other overrides.** Perform a clean key-value merge.
3. **Verify the Classification:**
   * Re-run the `invest holdings` command.
   * Ensure that the ticker is now classified correctly and the asset allocation summary recalculates with 100% mathematical precision.

> [!IMPORTANT]
> Always preserve the existing JSON structure of `~/.finance-bro/users/<username>/investing.json`. If the file is missing or empty, initialize it with a default skeleton structure.

> [!CAUTION]
> **Preserve Exact Symbols (Do NOT Abbreviate Tickers):**
> When saving overrides to `holdings_overrides`, you must use the **exact, unabbreviated symbol** from the Position Report (e.g. `TD.PR.S` for class S preferred shares, and `TD` for common stock).
> **NEVER abbreviate a ticker like `TD.PR.S` to `TD`**.

---

### Step 3: Compute Allocations & Detect Variances
Once all assets are properly classified, extract the `"allocation_summary"` from the `--json` output, or examine the **Portfolio Summary** table in `--markdown` mode:

```markdown
| Asset Class / Group | Value (CAD) | Allocation % | Target % | Variance % |
|---|---|---|---|---|
| **Macro: Growth** | **$60,000.00** | **60.0%** | **60.0%** | **0.0%** |
|   ↳ Group: US | $25,000.00 | 25.0% | 23.0% | +2.0% |
|   ↳ Group: Canadian | $20,000.00 | 20.0% | 22.0% | -2.0% |
|   ↳ Group: International | $15,000.00 | 15.0% | 15.0% | 0.0% |
| **Macro: Safe** | **$40,000.00** | **40.0%** | **40.0%** | **0.0%** |
|   ↳ Group: Bonds | $21,000.00 | 21.0% | 21.0% | 0.0% |
|   ↳ Group: Preferred Shares | $17,000.00 | 17.0% | 17.0% | 0.0% |
|   ↳ Group: Cash | $2,000.00 | 2.0% | 2.0% | 0.0% |
```

Identify any asset groups with significant variances.
* **Significant Variance Threshold:** Any variance greater than **`±1.0%`** is considered a candidate for rebalancing.

---

### Step 4: Calculate and Suggest Rebalancing Trades
Formulate trade suggestions using one of the two strategies below:

#### Strategy A: Buy-Only Rebalancing (Portfolio Inflows)
If the user wants to contribute a new amount of cash ($C$) to the portfolio without selling any existing positions:
1. Calculate the new total portfolio value: $V_{\text{new}} = V_{\text{total}} + C$.
2. For each asset class group $i$:
   * Calculate its new target value: $V_{\text{target}, i} = V_{\text{new}} \times T_i$ (where $T_i$ is its target percentage, e.g., $0.23$ for US).
   * Calculate the deficit: $\text{Deficit}_i = V_{\text{target}, i} - A_i$ (where $A_i$ is its actual current market value in CAD).
3. If $\text{Deficit}_i > 0$, target this asset for buying.
4. Allocate the contribution cash ($C$) to the underweight assets starting with the largest positive deficit.
5. Provide a clear table showing exactly how much new cash to buy for each asset class and target ETFs.

#### Strategy B: Full Rebalancing (Sell & Buy)
If the user wants to rebalance their current portfolio exactly back to targets:
1. For each asset class group $i$:
   * Calculate its target value: $V_{\text{target}, i} = V_{\text{total}} \times T_i$.
   * Calculate the dollar variance: $\Delta_i = V_{\text{target}, i} - A_i$.
2. If $\Delta_i < 0$, suggest **selling** the overweight asset class by the amount $|\Delta_i|$.
3. If $\Delta_i > 0$, suggest **buying** the underweight asset class by the amount $\Delta_i$.
4. Translate these dollar suggestions into specific position/ETF trades. Fuzzy match the user's existing holdings to suggest the most convenient funds to buy/sell.

> [!TIP]
> When presenting trade suggestions to the user, group them clearly by account type (e.g., TFSA, RRSP, Taxable) to avoid tax complications or wash-sale rules where possible.

---

# Part 3: Context-Aware Simulations (`invest compound`)

`finance-bro` bridges personal budgeting data with portfolio assets to project long-term wealth accumulation:
* **Initial Principal:** If `--principal` is omitted or `--use-portfolio` is passed, the simulation automatically retrieves the total CAD value of the user's latest imported brokerage holdings.
* **Monthly Savings Contribution:** If `--monthly` is omitted or `--use-savings` is passed, the simulation calculates the average net monthly cash flow surplus from the user's bank statements.

### Running Simulations:
```bash
# Context-aware compound interest simulation
finance-bro invest compound --rate 7.0 --years 20 --markdown

# Visual timeline curve using Mermaid
finance-bro invest compound --use-portfolio --use-savings --rate 7.0 --years 20 --mermaid
```

---

# Part 4: Context-Aware Registered Accounts Advisory (`accounts`)

`finance-bro` analyzes your financial profile, monthly cash flow surplus, and live account utilization to build personalized savings vehicle plans:

* **Automated Inference:** Omit `--age` and `--income` to auto-infer age from profile birth year (`profiles.json`) and gross income from budget salary history (`budget.json`).
* **Under-18 Eligibility:** Canadian registered accounts (TFSA and FHSA) legally require the account holder to be 18 or older. When inferred or provided `age < 18`, `accounts recommend` returns an empty priority list and recommends a high-interest savings account (HISA) or an RESP with a parent/guardian; `accounts fhsa` also enforces `opened_year >= max(2023, birth_year + 18)`.
* **Saturation Awareness:** Automatically detects when accounts (TFSA, RRSP, FHSA) are maxed in `accounts.json` and shifts priority to the next vehicle.
* **Cash Flow Dollar Allocation:** Bridges monthly bank savings surplus to allocate concrete dollar amounts across vehicles.
* **Best Account for Current Surplus:** When the user asks "Where should I put my savings this month?", the CLI automatically calculates **Monthly Savings Surplus** from `budget.json` and allocates it to the highest-priority account with available room (`FHSA > TFSA > RRSP > Non-Registered` with `--home-goal`, or `TFSA > RRSP > Non-Registered` without `--home-goal`).
    * *Example:* `"monthly_savings_surplus": 342.24` (in CAD) is automatically calculated from `budget.json` and used to suggest concrete monthly contribution amounts in CAD.
* **Holdings Allocation by Account Type:** Prefer Growth assets in TFSA accounts. Prefer Safe assets in RRSP accounts. Bonds and other interest paying assets should always be in an RRSP account. If the user does not qualify for a FHSA account and both TFSA and RRSP accounts are maxed, then use a non-registered account. Move dividend paying assets from Canadian Public Corporations to the non-registered account first.

### Commands & Usage:
```bash
# Context-aware account recommendations
finance-bro accounts recommend --home-goal --markdown

# Manage FHSA room ($8,000/yr up to $40,000 cap)
finance-bro accounts fhsa --contributions 8000 --opened-year 2024 --markdown

# Unified sheltered accounts dashboard
finance-bro accounts summary --markdown

# Visual breakdown with Mermaid pie chart
finance-bro accounts summary --mermaid
```

---

## 📋 Skill Checklists for AI Agents

### Pre-Flight User Profile Check:
- [ ] **Check `profiles.json`:** Inspect `~/.finance-bro/profiles.json` for an active default profile (`"active_user"`).
- [ ] **Prompt User if Missing:** If no default profile exists (missing file, empty `"active_user"`, or only `"default"`), ask the user for their name and birth year before running commands.
- [ ] **Initialize Profile:** Pass `-u <name> -b <YYYY>` to register and set the default profile.

### Budgeting Statement Ingestion:
- [ ] **Dry Run:** Run `finance-bro budget import <file> --dry-run --json`.
- [ ] **Scan Uncategorized:** Inspect `"uncategorized_merchants"` in the output.
- [ ] **Map Rules:** Map unclassified merchants using `budget rules add --keyword <KW> --category <CAT>` or edit `~/.finance-bro/users/<username>/budget-rules.json`.
- [ ] **Commit Import:** Run `finance-bro budget import <file> --json` to persist data.
- [ ] **Present Summary:** Show results with `budget summary --markdown` and `budget summary --mermaid` (separate invocations).

### Holdings Rebalancing:
- [ ] **Ingestion:** Successfully run `invest holdings` with the `--json` or `--markdown` flag.
- [ ] **Scan:** Inspect the entire list of parsed positions for `is_unclassified` flags.
- [ ] **Resolve:** Search the web or consult your internal knowledge base to classify unclassified tickers.
- [ ] **Update:** Safely append mappings into `~/.finance-bro/users/<username>/investing.json` under `holdings_overrides`.
- [ ] **Verify Loop:** Re-run the holdings analysis. Verify the classification is active and accurate.
- [ ] **Analyze:** Extract actual allocations, match them against targets, and highlight variances.
- [ ] **Trade Formulation:** Draft a precise rebalancing list of trades (with clear buy/sell dollar values).
- [ ] **Presentation:** Present the findings using curated Markdown tables or Mermaid allocation graphs.

### Registered Accounts Optimization:
- [ ] **Profile Check:** Ensure active user profile and birth year are set in `profiles.json` (or via `finance-bro -u <name> -b <YYYY>`).
- [ ] **Account Room Setup:** Track user accounts via `accounts tfsa`, `accounts rrsp`, and `accounts fhsa`.
- [ ] **Get Recommendations:** Run `finance-bro accounts recommend [--home-goal] --markdown` with parameter inference.
- [ ] **Dashboard Display:** Run `finance-bro accounts summary --markdown` and `finance-bro accounts summary --mermaid` (separate invocations) and render visual pie charts in ````mermaid```` code blocks.

### Context-Aware Growth Projections:
- [ ] **Simulation:** Run `invest compound --use-portfolio --use-savings --rate <R> --years <Y>` to project personal growth.
- [ ] **Visual Display:** Wrap Mermaid outputs in ````mermaid```` markdown blocks.
