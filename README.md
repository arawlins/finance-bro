# FinanceBro. 📈

**FinanceBro** is a premium, blazing-fast, and highly modular **Rust CLI tool** designed to manage budgeting, simulate investments, and navigate tax vehicles. It is specifically engineered to be executed by **LLMs as a dynamic skill/plugin** or run directly by developers natively in their shells.

It delivers instant results (<1ms execution) and outputs both beautifully formatted **ASCII tables** for humans and pure **JSON/Mermaid.js vector graphs** for LLM chat environments.

---

## 🚀 Key Features

* **🇨🇦 Extensible Tax Advisor Engine:** Rule-based allocation heuristics (e.g. TFSA vs. RRSP vs. FHSA) built under an extensible trait structure, allowing future support for US accounts (Roth IRA, Traditional IRA, 401k, HSA).
* **📊 Universal Semantic CSV Parser:** Dynamically reads brokerage positions CSV exports (**Questrade, Wealthsimple, TD, RBC, BMO**, etc.) by fuzzy-matching headers semantically. No hardcoded column indices required!
* **🧠 3-Tier NLP Holdings Classifier:** Classifies stock/ETF symbols by checking common maps (Tier 1), applying case-insensitive NLP keywords on name descriptions (Tier 2), and checking user overrides (Tier 3).
* **🔄 Multi-Currency Aggregator:** Automatically converts foreign USD assets to unified CAD values using standard real-world multipliers to draw accurate portfolio allocation summaries.
* **📈 Rich Mermaid.js Visualizations:** Emits standard Mermaid syntax for dynamic pie charts, line plots, and flowchart prioritization trees.
* **👤 Multi-User Profiles & Data Partitioning:** Centralized profile registry (`~/.finance-bro/profiles.json`) tracking usernames and birth years, cleanly partitioning user data stores (`users/<username>/`) for multi-tenant analysis.
* **🛡️ Self-Healing Storage:** Split databases (`budget.json`, `budget-rules.json`, `investing.json`, `accounts.json` in `~/.finance-bro/users/<username>/`) autonomously recover from syntax corruptions by creating a `.json.bak` backup and initializing clean database files without crashing.
* **📦 Cross-Platform release matrix:** Integrated with GitHub Actions to cross-compile fully optimized native binaries for **macOS (Intel & M1/M2/M3 Silicon), Windows, and Linux**.

---

## 📦 Installation

### 1. Download Pre-compiled Binaries
You can download the latest standalone binary for your operating system from the [Releases](https://github.com/arawlins/finance-bro/releases) page.

- **Linux**: `finance-bro-linux-x86_64.tar.gz`
- **macOS (Intel)**: `finance-bro-macos-x86_64.tar.gz`
- **macOS (Apple Silicon)**: `finance-bro-macos-aarch64.tar.gz`
- **Windows**: `finance-bro-windows-x86_64.zip`

Extract the archive and run the `finance-bro` executable.

#### Note for macOS Users
When running a downloaded binary on macOS, you may see a message saying "Apple could not verify 'finance-bro' is free of malware." To resolve this, remove the quarantine flag from the binary in your terminal:

```bash
xattr -d com.apple.quarantine /path/to/finance-bro
```

Replace `/path/to/finance-bro` with the actual path to the downloaded file (e.g. `~/Downloads/finance-bro`).

### 2. Adding to PATH

To use the tool seamlessly from anywhere (and allow AI agents to invoke it), ensure `finance-bro` is accessible via your system's `PATH`.

#### macOS / Linux
1. Move the extracted `finance-bro` binary to a standard system directory, such as `/usr/local/bin`:
   ```bash
   sudo mv finance-bro /usr/local/bin/
   ```
   *(Alternatively, if you prefer a user directory like `~/.local/bin`, ensure that directory is added to your shell's configuration file, e.g., `~/.bashrc` or `~/.zshrc`: `export PATH="$HOME/.local/bin:$PATH"`)*

2. Verify the installation:
   ```bash
   finance-bro --version
   ```

#### Windows
1. Move `finance-bro.exe` to a dedicated folder (e.g., `C:\tools\finance-bro` or `C:\Program Files\finance-bro`).
2. Add that folder to your User or System `PATH` environment variable:
   - Press `Win + R`, type `sysdm.cpl`, and press **Enter**.
   - Go to the **Advanced** tab and click **Environment Variables...**.
   - Under **User variables** or **System variables**, select the `Path` variable and click **Edit...**.
   - Click **New** and paste the folder path where you placed the executable.
   - Click **OK** on all windows to save the changes.
3. Open a new Command Prompt or PowerShell window and verify:
   ```cmd
   finance-bro.exe --version
   ```

### 3. Build from Source
If you have Rust and Cargo installed, you can build and install the tool directly from source:

```bash
# Clone the repository
git clone https://github.com/arawlins/finance-bro.git
cd finance-bro

# Build and install locally
cargo install --path .

# Or build the release binary manually
cargo build --release
```
The compiled binary will be located at `./target/release/finance-bro`.

---


## 📖 Command Reference

### 1. Budgeting Module (`budget`)
Add incomes/expenses, import credit card and bank statements, filter transaction logs, and see category summary charts.

```bash
# Add a transaction (Defaults to today's date automatically if --date is omitted)
finance-bro budget add expense 12.50 --category "Food" --desc "Lunch at Subway"
finance-bro budget add income 2500.00 --category "Salary" --desc "Bi-weekly salary"

# Preview statement extraction without saving (dry-run mode)
finance-bro budget import ~/documents/finance-bro/budget --dry-run

# Import statements from a directory or individual CSV/PDF/OFX/QFX/QBO file
finance-bro budget import ~/documents/finance-bro/budget

# Manage dynamic categorization rules for statement vendors
finance-bro budget rules list
finance-bro budget rules add --keyword "SWEETGREEN" --category "Dining"
finance-bro budget rules remove --keyword "SWEETGREEN"

# List logs with search filters
finance-bro budget list --type expense --category "Food" --limit 5

# View aggregate summary tables
finance-bro budget summary

# View category breakdown pie chart (as a native Mermaid graph)
finance-bro budget summary --mermaid
```

### 2. Investing & Holdings Module (`invest`)
Simulate compounding interest, evaluate tax drags, and analyze your brokerage portfolios. Supports context-aware simulations that automatically draw from your imported portfolio holdings and budget savings surplus.

```bash
# Context-aware compound interest (pulls principal from imported holdings and monthly savings from budget)
finance-bro invest compound --rate 7.5 --years 20

# Explicitly use imported portfolio and budget savings with custom rate and timeline
finance-bro invest compound --use-portfolio --use-savings --rate 8.0 --years 25 --markdown

# Simulate compound curve as a Mermaid line graph (xychart)
finance-bro invest compound --principal 5000 --monthly 100 --rate 6 --years 15 --mermaid

# Parse and dynamically classify brokerage CSV holdings semantically (with explicit --fx-rate)
finance-bro invest holdings holdings-report-2026-05-21.csv --fx-rate 1.36

# Output portfolio asset allocations as vector pie charts
finance-bro invest holdings accountPositions.csv --mermaid
```

### 3. Accounts Advisor Module (`accounts`)
Master tax vehicles, track your custom contribution room, and get dynamic priority recommendations.

```bash
# Context-aware savings prioritization (auto-infers age & salary income if omitted)
finance-bro accounts recommend --home-goal --markdown

# Calculate and manage your TFSA contribution room interactively or non-interactively
finance-bro accounts tfsa
finance-bro -b 1992 accounts tfsa --contributions 15000
finance-bro accounts tfsa --add 5000
finance-bro accounts tfsa --withdraw 1000

# Calculate and manage your FHSA contribution room ($8,000/yr up to $40,000 lifetime cap)
finance-bro accounts fhsa --contributions 8000 --opened-year 2024
finance-bro accounts fhsa --add 4000
finance-bro accounts fhsa --withdraw 1000

# Calculate and manage your RRSP contribution room (auto-estimates room from earned income if omitted)
finance-bro accounts rrsp
finance-bro accounts rrsp --room 25000 --contributions 10000
finance-bro accounts rrsp --add 3000
finance-bro accounts rrsp --withdraw 500

# View unified tax-sheltered portfolio summary dashboard across TFSA, RRSP, and FHSA
finance-bro accounts summary
finance-bro accounts summary --mermaid
```

### 4. Integration Module (`install`)
Install and automatically register the `finance-bro` skill into your AI assistants (like Gemini, Claude, Devin, etc.).

```bash
# Install and register the skill globally across all supported AI assistants
finance-bro install

# Install the skill to the current project directory only (e.g., .agents/skills/)
finance-bro install --project

# Uninstall the skill from AI assistant directories
finance-bro install --uninstall
```

---

## 🤖 LLM Skill Integration

This CLI is optimized for seamless agentic integration:
1. **Multi-User Partitioning:** Pass `--user <name>` or `-u <name>` globally to isolate calculations, budgets, and investments for distinct users (e.g. `finance-bro --user alice invest holdings positions.csv`).
2. **JSON Output:** Append `--json` or `-j` globally to any subcommand to receive structured machine-readable outputs instead of visual tables.
3. **Markdown Output:** Append `--markdown` globally to any subcommand to receive beautifully pre-formatted GFM tables and information cards, ideal for direct rendering in user-facing chat windows.
4. **Mermaid Graphs:** Append `--mermaid` or `-m` to output standard Mermaid codeblocks, allowing your chat UI to render charts dynamically.
5. **Binary Version:** Use `-V` or `--version` globally to check the active binary build version.
6. **Data Caching:** Unclassified assets detected by the dynamic parser are flagged as `[Unclassified]`. An LLM can use its knowledge base to identify them and automatically append standard overrides to `~/.finance-bro/users/<username>/investing.json` to keep the tool self-healing.
7. **Native Skill Installation:** Run `finance-bro install` (or `--project`) to automatically deploy the `SKILL.md` directly into the agent's configuration directory, making it instantly discoverable.

---

## 📂 Documentation

Detailed designs and testing paradigms are stored inside the `docs/` folder:
* **[docs/implementation_plan.md](docs/implementation_plan.md):** Full software architectures, NLP keyword maps, and CI/CD targets.
* **[docs/test_plan.md](docs/test_plan.md):** Test matrices validating happy paths, boundaries, invalid files, and self-healing data restoration.

---

## 📄 License

MIT
