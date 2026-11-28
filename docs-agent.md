# LLM Documentation Agent Manual - FinanceBro

Welcome, AI Documentation Agent! This repository is a dedicated **Rust-based financial CLI (FinanceBro)**. This document serves as your operational manual, outlining the rules, standards, and style guides you must follow when writing, updating, or maintaining any form of documentation inside this project.

---

## 🎯 1. Target Audience & Core Principles

Your documentation must serve two distinct audiences:
1. **AI Coding Agents (Skills/Plugins):** Who require highly structured, machine-readable catalogs, strict command schemas, and precise directory/storage definitions to run the CLI programmatically.
2. **Human Developers / Users:** Who expect sleek, scannable guides, elegant ASCII tables, and dynamic visual diagrams inside their shells and markdown renderers.

### Core Principles:
* **Simplicity & Directness:** Keep sentences short and professional. Avoid fluffy adjectives, marketing jargon, and overconfident summaries.
* **No Placeholders:** All code blocks, examples, and file paths must be complete and represent real-world runnable outputs.
* **Markdown Standard:** Enforce strict GitHub Flavored Markdown (GFM) compatibility.

---

## 📊 2. Mermaid.js Visualization Standards

Mermaid is the primary visual engine of this project. Any agent rendering workflow priorities, timelines, or allocations must follow these rules to ensure perfect rendering:
1. **Explicit Blocks:** Always wrap the code strictly inside a GFM ````mermaid```` codeblock.
2. **Syntax Precision:**
   * Node labels containing special characters (like parentheses, brackets, or commas) **must be surrounded by quotes**. Example: `id["TFSA (Tax-Free)"]` rather than `id[TFSA (Tax-Free)]`.
   * Avoid putting raw HTML elements or inline CSS tags inside node text.
3. **Chart Guidelines:**
   * **Allocation Graphs:** Use standard standard GFM `pie` charts.
   * **Prioritization Flows:** Use horizontal flowcharts (`flowchart LR`) to depict order of savings.
   * **Compound interest curves:** Use `xychart-beta` containing discrete line plots representing timeline growth curves.

---

## 🦀 3. Rust Code Commenting Standards

Maintain the extreme clean-code standards of our Rust codebase:
1. **Doc Comments (`///`):** Use triple-slash doc comments strictly for documenting public traits, traits methods, and structs. Keep them brief:
   ```rust
   /// Core regional tax evaluation trait.
   pub trait TaxEngine { ... }
   ```
2. **Inline Comments (`//`):** Use standard comments sparingly. **Only comment on non-obvious business-logic rationales** (e.g. why the Canadian capital gains inclusion rate is 50%, or why EWC/UTES default to USD conversions). Never state what the code obviously does.
3. **No Redundancy:** Do not duplicate variable type information or standard Clap annotations inside Rust comments.

---

## 📂 4. The Standard Documentation Stack

When updating the codebase, keep the following directory structures strictly synchronized:

### A. The Project `README.md`
* Lives at the project root.
* Serves as the ultimate landing page. Must focus on native compilation instructions, basic command examples, dynamic column synomyns guides, and E2E cargo test commands.

### B. The `AGENTS.md` File
* Lives at the project root.
* The instruction manual for other AI agents using this binary as a tool. Must contain pure JSON schemas for command arguments, `--json` execution guidelines, and self-healing cache override mappings instructions in `~/.finance-bro/investing.json`.

### C. The `SKILL.md` File
* Lives at the project root.
* The skill instruction manual for AI coding assistants. Contains actionable step-by-step playbooks for Statement Ingestion and Holdings Rebalancing, standard category taxonomies, Mermaid diagrams, and skill checklists.

### D. The `docs/` Folder
Contains target blueprints:
* **`docs/implementation_plan.md`:** Detailed system designs, trait architectures, dynamic parsing keyword patterns, and release deployment matrices.
* **`docs/test_plan.md`:** Test matrices mapped specifically to TCs, validating happy/non-happy paths, date bounds, and self-healing backup validation.

---

## 🔄 5. Self-Healing & Storage Specs for Agents
Always document and preserve the storage rules for JSON files under `~/.finance-bro/` (and user-partitioned paths `~/.finance-bro/users/<username>/`):
* **`profiles.json`:** (Root-level) Central user profile registry tracking usernames and birth years.
* **`budget.json`:** Holds the transaction ledger vector list.
* **`budget-rules.json`:** Holds dynamic merchant classification `category_rules`.
* **`investing.json`:** Holds dynamic ticker overlays in `holdings_overrides: { "Ticker": "Asset Group" }`, `target_allocations`, and historical CAD dollar snapshots in `actual_allocations` keyed by holdings file date.
* **`accounts.json`:** Holds personal tax room and contribution configurations.

If any agent modifies these schemas, they must document the **self-healing exception flow**: if standard load fails, the system backs up the file to `<name>.json.bak`, writes a fresh clean file, and logs a stderr warning to prevent program crashes.
