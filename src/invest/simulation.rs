use super::{InvestingConfig, INVEST_STORAGE_FILE};
use crate::storage::load_or_init;
use comfy_table::Table;

#[derive(Debug, Clone, Copy, Default)]
pub struct OutputOptions {
    pub json: bool,
    pub mermaid: bool,
    pub markdown: bool,
}

#[derive(Debug, Clone)]
pub struct CompoundInput {
    pub principal_opt: Option<f64>,
    pub monthly_opt: Option<f64>,
    pub rate: f64,
    pub years: u32,
    pub use_portfolio: bool,
    pub use_savings: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AmountSource {
    Manual,
    Portfolio(f64, Option<String>),
    BudgetSavings(f64),
}

impl AmountSource {
    pub fn description(&self) -> String {
        match self {
            AmountSource::Manual => "manual".to_string(),
            AmountSource::Portfolio(val, date) => match date {
                Some(d) => format!("imported portfolio (CAD ${:.2} as of {})", val, d),
                None => format!("imported portfolio (CAD ${:.2})", val),
            },
            AmountSource::BudgetSavings(val) => {
                format!("budget average monthly surplus (CAD ${:.2}/mo)", val)
            }
        }
    }
}

pub fn resolve_simulation_inputs(
    principal_opt: Option<f64>,
    monthly_opt: Option<f64>,
    use_portfolio: bool,
    use_savings: bool,
) -> Result<(f64, AmountSource, f64, AmountSource), String> {
    let (principal, principal_src) = if let Some(p) = principal_opt {
        (p, AmountSource::Manual)
    } else if use_portfolio || principal_opt.is_none() {
        let config: InvestingConfig = load_or_init(INVEST_STORAGE_FILE, InvestingConfig::default);
        if let Some(port_val) = config.last_portfolio_value_cad {
            (
                port_val,
                AmountSource::Portfolio(port_val, config.last_holdings_date),
            )
        } else if use_portfolio {
            return Err("No imported portfolio holdings found. Please run 'finance-bro invest holdings <csv>' first, or specify --principal <amount>.".to_string());
        } else {
            return Err("Missing initial principal. Specify --principal <amount> or run with --use-portfolio if holdings are imported.".to_string());
        }
    } else {
        return Err("Missing initial principal. Specify --principal <amount>.".to_string());
    };

    let (monthly, monthly_src) = if let Some(m) = monthly_opt {
        (m, AmountSource::Manual)
    } else if use_savings || monthly_opt.is_none() {
        if let Some(avg_savings) = crate::budget::get_average_monthly_savings() {
            let effective_savings = if avg_savings > 0.0 { avg_savings } else { 0.0 };
            (effective_savings, AmountSource::BudgetSavings(avg_savings))
        } else if use_savings {
            return Err("No bank transactions found in budget to calculate monthly savings. Import bank statements with 'finance-bro budget import <path>', or specify --monthly <amount>.".to_string());
        } else {
            return Err("Missing monthly savings contribution. Specify --monthly <amount> or run with --use-savings if bank statements are imported.".to_string());
        }
    } else {
        return Err(
            "Missing monthly savings contribution. Specify --monthly <amount>.".to_string(),
        );
    };

    Ok((principal, principal_src, monthly, monthly_src))
}

pub fn run_compound(input: &CompoundInput, output: &OutputOptions) -> Result<(), String> {
    let (principal, principal_src, monthly, monthly_src) = resolve_simulation_inputs(
        input.principal_opt,
        input.monthly_opt,
        input.use_portfolio,
        input.use_savings,
    )?;

    if principal < 0.0 || monthly < 0.0 {
        return Err("Principal and monthly contribution must be non-negative values.".to_string());
    }
    if !(0.0..=100.0).contains(&input.rate) {
        return Err("Annual rate must be between 0% and 100%.".to_string());
    }
    if !(1..=100).contains(&input.years) {
        return Err("Investment duration must be between 1 and 100 years.".to_string());
    }

    let monthly_rate = (input.rate / 100.0) / 12.0;
    let mut current_balance = principal;
    let years = input.years;
    let rate = input.rate;
    let json_output = output.json;
    let mermaid_output = output.mermaid;
    let markdown_output = output.markdown;

    struct DataPoint {
        year: u32,
        contributions: f64,
        balance: f64,
        interest: f64,
    }

    let mut points = Vec::new();
    points.push(DataPoint {
        year: 0,
        contributions: principal,
        balance: principal,
        interest: 0.0,
    });

    for year in 1..=years {
        // Compound monthly over 12 months
        for _ in 0..12 {
            current_balance += monthly;
            current_balance *= 1.0 + monthly_rate;
        }

        let contributions = principal + (monthly * 12.0 * year as f64);
        let interest = current_balance - contributions;

        points.push(DataPoint {
            year,
            contributions,
            balance: current_balance,
            interest,
        });
    }

    let final_point = &points[points.len() - 1];

    if json_output {
        let serialized_points: Vec<serde_json::Value> = points
            .iter()
            .map(|p| {
                serde_json::json!({
                    "year": p.year,
                    "total_contributions": p.contributions,
                    "total_interest": p.interest,
                    "future_value": p.balance
                })
            })
            .collect();

        println!(
            "{}",
            serde_json::to_string_pretty(&serialized_points).unwrap()
        );
        return Ok(());
    }

    if mermaid_output {
        println!("```mermaid");
        println!("xychart-beta");
        println!(
            "    title \"Compound Growth Over Time (Future Value: ${:.0})\"",
            final_point.balance
        );

        // Show years as discrete x-axis categories (every 5 years, or every year if <= 10)
        let x_steps: Vec<String> = points
            .iter()
            .filter(|p| years <= 10 || p.year % 5 == 0 || p.year == years)
            .map(|p| format!("Year {}", p.year))
            .collect();
        println!("    x-axis [{}]", x_steps.join(", "));

        let y_max = final_point.balance * 1.05;
        println!("    y-axis \"Value ($)\" 0 --> {:.0}", y_max);

        let contribs: Vec<String> = points
            .iter()
            .filter(|p| years <= 10 || p.year % 5 == 0 || p.year == years)
            .map(|p| format!("{:.0}", p.contributions))
            .collect();
        println!("    line \"Total Contributions\" [{}]", contribs.join(", "));

        let balances: Vec<String> = points
            .iter()
            .filter(|p| years <= 10 || p.year % 5 == 0 || p.year == years)
            .map(|p| format!("{:.0}", p.balance))
            .collect();
        println!("    line \"Future Value\" [{}]", balances.join(", "));
        println!("```");
        return Ok(());
    }

    if markdown_output {
        println!("# Compound Growth Simulation");
        println!("\n## Summary");
        match &principal_src {
            AmountSource::Manual => println!("- **Initial Principal:** ${:.2}", principal),
            _ => println!(
                "- **Initial Principal:** ${:.2} *({})*",
                principal,
                principal_src.description()
            ),
        }
        match &monthly_src {
            AmountSource::Manual => println!("- **Monthly Savings:** ${:.2}", monthly),
            _ => println!(
                "- **Monthly Savings:** ${:.2} *({})*",
                monthly,
                monthly_src.description()
            ),
        }
        println!("- **Annual Rate:** {:.2}%", rate);
        println!("- **Years:** {}", years);
        println!("- **Future Value:** ${:.2}", final_point.balance);
        println!(
            "- **Total Contributions:** ${:.2}",
            final_point.contributions
        );
        println!("- **Interest Earned:** ${:.2}", final_point.interest);
        println!("\n## Growth Timeline");
        println!("\n| Year | Contributions | Interest Earned | Future Value |");
        println!("|---|---|---|---|");
        for p in &points {
            println!(
                "| Year {} | ${:.2} | ${:.2} | ${:.2} |",
                p.year, p.contributions, p.interest, p.balance
            );
        }
        return Ok(());
    }

    let mut table = Table::new();
    table.set_header(vec![
        "Year",
        "Contributions",
        "Interest Earned",
        "Future Value",
    ]);

    for p in &points {
        table.add_row(vec![
            &format!("Year {}", p.year),
            &format!("${:.2}", p.contributions),
            &format!("${:.2}", p.interest),
            &format!("${:.2}", p.balance),
        ]);
    }

    if principal_src != AmountSource::Manual || monthly_src != AmountSource::Manual {
        println!("📊 Context-Aware Simulation Parameters:");
        if principal_src != AmountSource::Manual {
            println!(
                "  • Principal: ${:.2} [{}]",
                principal,
                principal_src.description()
            );
        }
        if monthly_src != AmountSource::Manual {
            println!(
                "  • Monthly Savings: ${:.2} [{}]",
                monthly,
                monthly_src.description()
            );
        }
        println!();
    }
    println!("{}", table);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn compound_interest(
    principal_opt: Option<f64>,
    monthly_opt: Option<f64>,
    rate: f64,
    years: u32,
    use_portfolio: bool,
    use_savings: bool,
    json_output: bool,
    mermaid_output: bool,
    markdown_output: bool,
) -> Result<(), String> {
    run_compound(
        &CompoundInput {
            principal_opt,
            monthly_opt,
            rate,
            years,
            use_portfolio,
            use_savings,
        },
        &OutputOptions {
            json: json_output,
            mermaid: mermaid_output,
            markdown: markdown_output,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::invest::default_target_allocations;
    use std::collections::HashMap;

    #[test]
    fn test_compound_interest_validation() {
        // Negative inputs
        assert!(compound_interest(
            Some(-1000.0),
            Some(100.0),
            5.0,
            10,
            false,
            false,
            true,
            false,
            false
        )
        .is_err());
        assert!(compound_interest(
            Some(1000.0),
            Some(-100.0),
            5.0,
            10,
            false,
            false,
            true,
            false,
            false
        )
        .is_err());
        assert!(compound_interest(
            Some(1000.0),
            Some(100.0),
            -5.0,
            10,
            false,
            false,
            true,
            false,
            false
        )
        .is_err());

        assert!(compound_interest(
            Some(1000.0),
            Some(100.0),
            105.0,
            10,
            false,
            false,
            true,
            false,
            false
        )
        .is_err());

        // Year bounds
        assert!(compound_interest(
            Some(1000.0),
            Some(100.0),
            5.0,
            0,
            false,
            false,
            true,
            false,
            false
        )
        .is_err());
        assert!(compound_interest(
            Some(1000.0),
            Some(100.0),
            5.0,
            101,
            false,
            false,
            true,
            false,
            false
        )
        .is_err());
    }

    #[test]
    fn test_compound_interest_calculation() {
        // Run with valid parameters, ensuring it returns Ok(())
        let res = compound_interest(
            Some(1000.0),
            Some(100.0),
            7.0,
            5,
            false,
            false,
            true,
            false,
            false,
        );
        assert!(res.is_ok());
    }

    #[test]
    fn test_context_aware_resolution() {
        let mut dir = std::env::temp_dir();
        let unique_id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        dir.push(format!("finance_bro_invest_res_test_{}", unique_id));
        let _ = std::fs::create_dir_all(&dir);
        crate::storage::set_test_db_dir(Some(dir.clone()));

        // Case 1: No stored data and no inputs -> Error
        let err1 = resolve_simulation_inputs(None, None, true, true);
        assert!(err1.is_err());

        // Case 2: Save portfolio value to config
        let config = InvestingConfig {
            holdings_overrides: HashMap::new(),
            target_allocations: default_target_allocations(),
            actual_allocations: std::collections::BTreeMap::new(),
            last_portfolio_value_cad: Some(45000.0),
            last_holdings_date: Some("2026-03-01".to_string()),
        };
        let _ = crate::storage::save_data(INVEST_STORAGE_FILE, &config);

        // Add budget transactions to produce average savings
        let _ = crate::budget::add_transaction(
            "income".to_string(),
            6000.0,
            "Salary".to_string(),
            None,
            Some("2026-03-01".to_string()),
            Some("bank".to_string()),
        );
        let _ = crate::budget::add_transaction(
            "expense".to_string(),
            2000.0,
            "Rent".to_string(),
            None,
            Some("2026-03-05".to_string()),
            Some("bank".to_string()),
        );

        let (p, p_src, m, m_src) =
            resolve_simulation_inputs(None, None, true, true).expect("Failed to resolve inputs");
        assert_eq!(p, 45000.0);
        assert_eq!(
            p_src,
            AmountSource::Portfolio(45000.0, Some("2026-03-01".to_string()))
        );
        assert_eq!(m, 4000.0);
        assert_eq!(m_src, AmountSource::BudgetSavings(4000.0));

        // Case 3: Explicit overrides take precedence
        let (p_exp, p_src_exp, m_exp, m_src_exp) =
            resolve_simulation_inputs(Some(10000.0), Some(500.0), true, true).unwrap();
        assert_eq!(p_exp, 10000.0);
        assert_eq!(p_src_exp, AmountSource::Manual);
        assert_eq!(m_exp, 500.0);
        assert_eq!(m_src_exp, AmountSource::Manual);

        let _ = std::fs::remove_dir_all(dir);
        crate::storage::set_test_db_dir(None);
    }
}
