use crate::budget::ledger::BudgetStore;
use crate::budget::STORAGE_FILE;
use crate::storage::load_or_init;
use comfy_table::Table;

pub fn print_summary(
    json_output: bool,
    mermaid_output: bool,
    markdown_output: bool,
) -> Result<(), String> {
    let store: BudgetStore = load_or_init(STORAGE_FILE, BudgetStore::default);
    let mut db = crate::budget::db::BudgetDb::new()
        .map_err(|e| format!("Failed to initialize in-memory SQLite: {}", e))?;
    db.load_budget(&store)
        .map_err(|e| format!("Failed to load budget into SQLite: {}", e))?;

    let metrics = db
        .compute_summary_metrics()
        .map_err(|e| format!("Failed to compute summary metrics in SQLite: {}", e))?;

    let has_bank_data = metrics.has_bank_data;
    let bank_inflow = metrics.bank_inflow;
    let bank_outflow = metrics.bank_outflow;
    let total_expenses = metrics.total_expenses;
    let expense_categories = metrics.expense_categories;
    let monthly_aggregates = metrics.monthly_aggregates;

    let net_cash_flow = if has_bank_data {
        Some(bank_inflow - bank_outflow)
    } else {
        None
    };

    let net_balance = if has_bank_data {
        bank_inflow - total_expenses
    } else {
        -total_expenses
    };

    let (start_date, end_date, date_range_str) = match (&metrics.start_date, &metrics.end_date) {
        (Some(min), Some(max)) => {
            let range_str = if min == max {
                min.clone()
            } else {
                format!("{} to {}", min, max)
            };
            (Some(min.clone()), Some(max.clone()), range_str)
        }
        _ => (None, None, "N/A".to_string()),
    };

    let mut sorted_categories: Vec<(&String, &f64)> = expense_categories.iter().collect();
    sorted_categories.sort_by(|a, b| b.1.partial_cmp(a.1).unwrap_or(std::cmp::Ordering::Equal));

    if json_output {
        let mut grouped_exp = serde_json::Map::new();
        for (k, v) in &expense_categories {
            grouped_exp.insert(
                k.clone(),
                serde_json::Value::Number(serde_json::Number::from_f64(*v).unwrap()),
            );
        }

        let mut monthly_list = Vec::new();
        for (month, m_data) in &monthly_aggregates {
            let mut m_cats_map = serde_json::Map::new();
            for (ck, cv) in &m_data.expense_categories {
                m_cats_map.insert(
                    ck.clone(),
                    serde_json::Value::Number(serde_json::Number::from_f64(*cv).unwrap()),
                );
            }

            let m_cash_flow = if m_data.has_bank {
                serde_json::json!({
                    "inflow": m_data.bank_inflow,
                    "outflow": m_data.bank_outflow,
                    "net_cash_flow": m_data.bank_inflow - m_data.bank_outflow
                })
            } else {
                serde_json::Value::Null
            };

            monthly_list.push(serde_json::json!({
                "month": month,
                "has_bank_statements": m_data.has_bank,
                "cash_flow": m_cash_flow,
                "income": m_data.bank_inflow,
                "expenses": m_data.expenses,
                "net_balance": if m_data.has_bank { m_data.bank_inflow - m_data.expenses } else { -m_data.expenses },
                "expense_by_category": m_cats_map
            }));
        }

        let summary = serde_json::json!({
            "start_date": start_date,
            "end_date": end_date,
            "date_range": date_range_str,
            "has_bank_statements": has_bank_data,
            "cash_flow": if let Some(ncf) = net_cash_flow {
                serde_json::json!({
                    "inflow": bank_inflow,
                    "outflow": bank_outflow,
                    "net_cash_flow": ncf
                })
            } else {
                serde_json::Value::Null
            },
            "total_income": bank_inflow,
            "total_expenses": total_expenses,
            "net_balance": net_balance,
            "monthly_summary": monthly_list,
            "expense_by_category": grouped_exp
        });
        println!("{}", serde_json::to_string_pretty(&summary).unwrap());
        return Ok(());
    }

    if mermaid_output {
        println!("```mermaid");
        println!(
            "pie title \"Expenses by Category (Total: ${:.2})\"",
            total_expenses
        );
        if sorted_categories.is_empty() {
            println!("    \"No Expenses\" : 1");
        } else {
            for (cat, amt) in &sorted_categories {
                if **amt > 0.0 {
                    println!("    \"{}\" : {:.2}", cat, amt);
                }
            }
        }
        println!("```");
        return Ok(());
    }

    if markdown_output {
        println!("| Metric | Value |");
        println!("|---|---|");
        println!("| Date Range | {} |", date_range_str);
        if has_bank_data {
            println!("| Bank Inflow (Income) | ${:.2} |", bank_inflow);
            println!("| Bank Outflow (Cash Out) | ${:.2} |", bank_outflow);
            println!("| Net Cash Flow | ${:.2} |", bank_inflow - bank_outflow);
            println!("| Total Expenses | ${:.2} |", total_expenses);
            println!("| Net Balance | ${:.2} |", net_balance);
        } else {
            println!("| Monthly Cash Flow | *Not calculated (no bank statements imported)* |");
            println!("| Total Expenses | ${:.2} |", total_expenses);
        }

        if !monthly_aggregates.is_empty() {
            println!("\n### Monthly Summary\n");
            if has_bank_data {
                println!("| Month | Bank Inflow | Bank Outflow | Net Cash Flow | Total Expenses |");
                println!("|---|---|---|---|---|");
                for (month, m_data) in &monthly_aggregates {
                    if m_data.has_bank {
                        let m_net_cf = m_data.bank_inflow - m_data.bank_outflow;
                        println!(
                            "| {} | ${:.2} | ${:.2} | ${:.2} | ${:.2} |",
                            month,
                            m_data.bank_inflow,
                            m_data.bank_outflow,
                            m_net_cf,
                            m_data.expenses
                        );
                    } else {
                        println!("| {} | N/A | N/A | N/A | ${:.2} |", month, m_data.expenses);
                    }
                }
            } else {
                println!("| Month | Total Expenses |");
                println!("|---|---|");
                for (month, m_data) in &monthly_aggregates {
                    println!("| {} | ${:.2} |", month, m_data.expenses);
                }
            }
        }

        if !sorted_categories.is_empty() {
            println!("\n### Expenses by Category\n");
            println!("| Category | Amount | % of Expenses |");
            println!("|---|---|---|");
            for (cat, amt) in &sorted_categories {
                let pct = if total_expenses != 0.0 {
                    (**amt / total_expenses) * 100.0
                } else {
                    0.0
                };
                let amt_str = if **amt < 0.0 {
                    format!("-${:.2}", amt.abs())
                } else {
                    format!("${:.2}", amt)
                };
                println!("| {} | {} | {:.1}% |", cat, amt_str, pct);
            }
        }
        return Ok(());
    }

    let mut table = Table::new();
    table.set_header(vec!["Metric", "Value"]);
    table.add_row(vec!["Date Range", &date_range_str]);
    if has_bank_data {
        table.add_row(vec![
            "Bank Inflow (Income)",
            &format!("${:.2}", bank_inflow),
        ]);
        table.add_row(vec![
            "Bank Outflow (Cash Out)",
            &format!("${:.2}", bank_outflow),
        ]);
        table.add_row(vec![
            "Net Cash Flow",
            &format!("${:.2}", bank_inflow - bank_outflow),
        ]);
        table.add_row(vec!["Total Expenses", &format!("${:.2}", total_expenses)]);
        table.add_row(vec!["Net Balance", &format!("${:.2}", net_balance)]);
    } else {
        table.add_row(vec![
            "Monthly Cash Flow",
            "Not calculated (no bank statements imported)",
        ]);
        table.add_row(vec!["Total Expenses", &format!("${:.2}", total_expenses)]);
    }
    println!("{}", table);

    if !monthly_aggregates.is_empty() {
        println!("\nMonthly Summary:");
        let mut month_table = Table::new();
        if has_bank_data {
            month_table.set_header(vec![
                "Month",
                "Bank Inflow",
                "Bank Outflow",
                "Net Cash Flow",
                "Total Expenses",
            ]);
            for (month, m_data) in &monthly_aggregates {
                if m_data.has_bank {
                    let m_net_cf = m_data.bank_inflow - m_data.bank_outflow;
                    month_table.add_row(vec![
                        month,
                        &format!("${:.2}", m_data.bank_inflow),
                        &format!("${:.2}", m_data.bank_outflow),
                        &format!("${:.2}", m_net_cf),
                        &format!("${:.2}", m_data.expenses),
                    ]);
                } else {
                    month_table.add_row(vec![
                        month,
                        "N/A",
                        "N/A",
                        "N/A",
                        &format!("${:.2}", m_data.expenses),
                    ]);
                }
            }
        } else {
            month_table.set_header(vec!["Month", "Total Expenses"]);
            for (month, m_data) in &monthly_aggregates {
                month_table.add_row(vec![month, &format!("${:.2}", m_data.expenses)]);
            }
        }
        println!("{}", month_table);
    }

    if !sorted_categories.is_empty() {
        println!("\nExpenses by Category:");
        let mut cat_table = Table::new();
        cat_table.set_header(vec!["Category", "Amount", "% of Expenses"]);
        for (cat, amt) in &sorted_categories {
            let pct = if total_expenses != 0.0 {
                (**amt / total_expenses) * 100.0
            } else {
                0.0
            };
            let amt_str = if **amt < 0.0 {
                format!("-${:.2}", amt.abs())
            } else {
                format!("${:.2}", amt)
            };
            let pct_str = format!("{:.1}%", pct);
            cat_table.add_row(vec![cat.as_str(), amt_str.as_str(), pct_str.as_str()]);
        }
        println!("{}", cat_table);
    }

    Ok(())
}

/// Calculate average monthly net savings (cash flow surplus) across bank statements
pub fn get_average_monthly_savings() -> Option<f64> {
    let store: BudgetStore = load_or_init(STORAGE_FILE, BudgetStore::default);
    let mut db = crate::budget::db::BudgetDb::new().ok()?;
    db.load_budget(&store).ok()?;
    db.get_average_monthly_savings().ok()?
}

/// Calculate estimated gross annual income by annualizing salary/income transactions
pub fn get_estimated_annual_income() -> Option<f64> {
    let store: BudgetStore = load_or_init(STORAGE_FILE, BudgetStore::default);
    let mut db = crate::budget::db::BudgetDb::new().ok()?;
    db.load_budget(&store).ok()?;
    db.get_estimated_annual_income().ok()?
}
