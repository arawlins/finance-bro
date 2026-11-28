mod accounts;
mod budget;
mod install;
mod invest;
mod profile;
mod storage;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "finance-bro")]
#[command(version)]
#[command(about = "Sleek financial CLI for budgeting, compounding, and Canadian tax accounts", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Target specific user profile (e.g. --user alice)
    #[arg(short, long, global = true)]
    user: Option<String>,

    /// Set or update active user's birth year
    #[arg(short = 'b', long, global = true)]
    birth_year: Option<i32>,

    /// Output strictly as machine-readable JSON
    #[arg(short, long, global = true)]
    json: bool,

    /// Output formatted in Markdown
    #[arg(long, global = true, conflicts_with = "json")]
    markdown: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Track transactions and view your net cash flow
    Budget {
        #[command(subcommand)]
        subcommand: BudgetCommands,
    },
    /// Simulate compounding growth and analyze your stock holdings
    Invest {
        #[command(subcommand)]
        subcommand: InvestCommands,
    },
    /// Learn rules and get recommendations for tax-advantaged accounts
    Accounts {
        #[command(subcommand)]
        subcommand: AccountsCommands,
    },
    /// Install and register the skill with AI assistants
    Install {
        /// Install to the current project directory instead of globally
        #[arg(short, long)]
        project: bool,
        /// Uninstall the skill from AI assistant directories
        #[arg(long)]
        uninstall: bool,
    },
}

#[derive(Subcommand)]
enum BudgetCommands {
    /// Add a new transaction (income, expense, or return)
    Add {
        /// Transaction type: income, expense, or return
        r#type: String,
        /// Financial amount
        amount: f64,
        /// Category tag (e.g. Food, Salary, Housing, Return)
        #[arg(short, long)]
        category: String,
        /// Brief description of the transaction
        #[arg(short, long)]
        desc: Option<String>,
        /// Custom date (YYYY-MM-DD), defaults to today
        #[arg(long)]
        date: Option<String>,
        /// Target account type (bank or credit-card, defaults to bank)
        #[arg(short = 'a', long, default_value = "bank")]
        account: String,
    },
    /// Import statement files or a directory of statements (CSV, PDF, OFX, QFX, QBO)
    Import {
        /// File path or directory path to import statements from
        path: String,
        /// Preview statement extraction without saving to database
        #[arg(short, long)]
        dry_run: bool,
    },
    /// Manage dynamic category rules for merchant classification.
    ///
    /// Rules use case-insensitive substring matching. If multiple rules match a description,
    /// the longest matching keyword takes precedence.
    #[command(subcommand)]
    Rules(RulesCommands),
    /// List transaction logs with optional filters
    List {
        /// Filter by type (income, expense, or return)
        #[arg(short, long)]
        r#type: Option<String>,
        /// Filter by category containing string
        #[arg(short, long)]
        category: Option<String>,
        /// Filter by account type (bank or credit-card)
        #[arg(short = 'a', long)]
        account: Option<String>,
        /// Maximum number of items to show
        #[arg(short, long)]
        limit: Option<usize>,
    },
    /// Display aggregate net balance, totals, and category breakdowns
    Summary {
        /// Output as Mermaid.js pie chart codeblock
        #[arg(short, long)]
        mermaid: bool,
    },
}

#[derive(Subcommand)]
enum RulesCommands {
    /// List all active category rules, valid categories, and match semantics
    List,
    /// Add or update a category rule keyword.
    ///
    /// Rules use case-insensitive substring matching (longest keyword match wins).
    /// Target category must be one of the standard categories (e.g. Groceries, Dining, Transportation, Shopping, etc.).
    Add {
        /// Merchant keyword to match (case-insensitive substring)
        #[arg(short, long)]
        keyword: String,
        /// Target standard budget category
        #[arg(short, long)]
        category: String,
    },
    /// Remove a category rule keyword
    Remove {
        /// Merchant keyword to remove
        #[arg(short, long)]
        keyword: String,
    },
}

#[derive(Subcommand)]
enum InvestCommands {
    /// Calculate compound interest growth curve
    Compound {
        /// Initial starting investment (uses imported portfolio if omitted or --use-portfolio is set)
        #[arg(short, long)]
        principal: Option<f64>,
        /// Recurring monthly savings contribution (uses budget monthly surplus if omitted or --use-savings is set)
        #[arg(long)]
        monthly: Option<f64>,
        /// Expected annual interest rate (e.g. 7.5 for 7.5%)
        #[arg(short, long)]
        rate: f64,
        /// Number of years to compound (1 to 100)
        #[arg(short, long)]
        years: u32,
        /// Output as Mermaid.js line graph xychart codeblock
        #[arg(short, long)]
        mermaid: bool,
        /// Explicitly use latest imported portfolio value as initial principal
        #[arg(long)]
        use_portfolio: bool,
        /// Explicitly use average monthly savings surplus from budget as monthly contribution
        #[arg(long)]
        use_savings: bool,
    },
    /// Parse and analyze brokerage positions CSV reports semantically
    Holdings {
        /// Path to the brokerage CSV file
        csv_path: String,
        /// Custom USD to CAD exchange rate (defaults to 1.36)
        #[arg(long, default_value = "1.36")]
        fx_rate: f64,
        /// Output as Mermaid.js portfolio allocation charts
        #[arg(short, long)]
        mermaid: bool,
    },
}

#[derive(Subcommand)]
enum AccountsCommands {
    /// Get dynamic prioritization and advisor suggestions for accounts
    Recommend {
        /// Your annual gross income (auto-inferred from budget salary deposits if omitted)
        #[arg(short, long)]
        income: Option<f64>,
        /// Your current age (auto-inferred from profile birth year if omitted)
        #[arg(short, long)]
        age: Option<u32>,
        /// Set true if saving up to purchase a first home
        #[arg(short = 'w', long)]
        home_goal: bool,
        /// Specify region code manually (CA or US), defaults to CA
        #[arg(short, long)]
        country: Option<String>,
    },
    /// Calculate and manage your TFSA contribution room
    Tfsa {
        /// Optional amount to add to your total contributions
        #[arg(short, long)]
        add: Option<f64>,
        /// Optional amount to withdraw from your total contributions
        #[arg(short, long)]
        withdraw: Option<f64>,
        /// Set total TFSA contributions so far directly
        #[arg(short = 'c', long)]
        contributions: Option<f64>,
    },
    /// Calculate and manage your FHSA contribution room
    Fhsa {
        /// Optional amount to add to your total contributions
        #[arg(short, long)]
        add: Option<f64>,
        /// Optional amount to withdraw from your total contributions
        #[arg(short, long)]
        withdraw: Option<f64>,
        /// Set total FHSA contributions made so far directly
        #[arg(short = 'c', long)]
        contributions: Option<f64>,
        /// Set FHSA account opened year directly (e.g. 2023)
        #[arg(short = 'y', long)]
        opened_year: Option<i32>,
    },
    /// Calculate and manage your RRSP contribution room
    Rrsp {
        /// Optional amount to add to your total contributions
        #[arg(short, long)]
        add: Option<f64>,
        /// Optional amount to withdraw from your total contributions
        #[arg(short, long)]
        withdraw: Option<f64>,
        /// Set current year RRSP contribution room limit directly
        #[arg(short = 'r', long)]
        room: Option<f64>,
        /// Set total RRSP contributions made so far directly
        #[arg(short = 'c', long)]
        contributions: Option<f64>,
    },
    /// Display unified tax-sheltered accounts summary and utilization dashboard
    Summary {
        /// Output as Mermaid.js visualization chart
        #[arg(short, long)]
        mermaid: bool,
    },
}

fn run(cli: Cli) -> Result<(), String> {
    if let Commands::Install { project, uninstall } = cli.command {
        return if uninstall {
            install::run_uninstall(project)
        } else {
            install::run_install(project)
        };
    }

    let _user_profile =
        profile::get_or_create_profile(cli.user.clone(), cli.birth_year, cli.json, cli.markdown)?;
    invest::init_investing_config_on_startup();

    match cli.command {
        Commands::Budget { subcommand } => match subcommand {
            BudgetCommands::Add {
                r#type,
                amount,
                category,
                desc,
                date,
                account,
            } => {
                let tx =
                    budget::add_transaction(r#type, amount, category, desc, date, Some(account))?;
                println!(
                    "✓ Transaction added successfully! ID: {} | Date: {} | Account: {} | Category: {} | Amount: ${:.2}",
                    tx.id,
                    tx.date,
                    tx.account.display_name(),
                    tx.category,
                    tx.amount
                );
                Ok(())
            }
            BudgetCommands::Import { path, dry_run } => {
                budget::import_path(&path, dry_run, cli.json, cli.markdown)
            }
            BudgetCommands::Rules(rules_cmd) => match rules_cmd {
                RulesCommands::List => budget::list_category_rules(cli.json, cli.markdown),
                RulesCommands::Add { keyword, category } => {
                    budget::add_category_rule(&keyword, &category, cli.json, cli.markdown)
                }
                RulesCommands::Remove { keyword } => {
                    budget::remove_category_rule(&keyword, cli.json, cli.markdown)
                }
            },
            BudgetCommands::List {
                r#type,
                category,
                account,
                limit,
            } => {
                budget::list_transactions(r#type, category, account, limit, cli.json, cli.markdown)
            }
            BudgetCommands::Summary { mermaid } => {
                budget::print_summary(cli.json, mermaid, cli.markdown)
            }
        },
        Commands::Invest { subcommand } => match subcommand {
            InvestCommands::Compound {
                principal,
                monthly,
                rate,
                years,
                mermaid,
                use_portfolio,
                use_savings,
            } => invest::compound_interest(
                principal,
                monthly,
                rate,
                years,
                use_portfolio,
                use_savings,
                cli.json,
                mermaid,
                cli.markdown,
            ),
            InvestCommands::Holdings {
                csv_path,
                fx_rate,
                mermaid,
            } => invest::analyze_holdings(&csv_path, fx_rate, cli.json, mermaid, cli.markdown),
        },
        Commands::Accounts { subcommand } => match subcommand {
            AccountsCommands::Recommend {
                income,
                age,
                home_goal,
                country,
            } => accounts::run_recommend(income, age, home_goal, country, cli.json, cli.markdown),
            AccountsCommands::Tfsa {
                add,
                withdraw,
                contributions,
            } => accounts::run_tfsa(add, withdraw, contributions, cli.json, cli.markdown),
            AccountsCommands::Fhsa {
                add,
                withdraw,
                contributions,
                opened_year,
            } => accounts::run_fhsa(
                add,
                withdraw,
                contributions,
                opened_year,
                cli.json,
                cli.markdown,
            ),
            AccountsCommands::Rrsp {
                add,
                withdraw,
                room,
                contributions,
            } => accounts::run_rrsp(add, withdraw, room, contributions, cli.json, cli.markdown),
            AccountsCommands::Summary { mermaid } => {
                accounts::run_accounts_summary(cli.json, cli.markdown, mermaid)
            }
        },
        Commands::Install { .. } => unreachable!(),
    }
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(cli) {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}
