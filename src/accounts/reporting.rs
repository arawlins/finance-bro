use super::rules::ContextRecommendation;

pub fn print_recommendation(
    context_rec: &ContextRecommendation,
    json_output: bool,
    markdown_output: bool,
) -> Result<(), String> {
    let country_str = &context_rec.country;

    if json_output {
        println!("{}", serde_json::to_string_pretty(&context_rec).unwrap());
        return Ok(());
    }

    if markdown_output {
        println!("# Savings Vehicle Priority Plan ({})", country_str);
        println!("\n> [!WARNING]\n> {}", context_rec.disclaimer);
        println!("\n## Summary Metrics");
        println!(
            "- **Gross Annual Income:** ${:.2} *({})*",
            context_rec.income, context_rec.income_source
        );
        println!(
            "- **Age:** {} *({})*",
            context_rec.age, context_rec.age_source
        );
        println!(
            "- **Saving for First Home:** {}",
            if context_rec.has_home_goal {
                "Yes"
            } else {
                "No"
            }
        );
        println!(
            "- **Jurisdiction:** {}",
            if context_rec.country == "CA" {
                "Canada"
            } else {
                "United States"
            }
        );
        if let Some(surplus) = context_rec.monthly_savings_surplus {
            println!("- **Average Monthly Savings Surplus:** ${:.2}/mo", surplus);
        }

        println!("\n## Priority Order");
        if context_rec.priority_list.is_empty() {
            println!("No priority list available.");
        } else {
            for (i, acct) in context_rec.priority_list.iter().enumerate() {
                let status_note = context_rec
                    .account_statuses
                    .iter()
                    .find(|s| s.account.eq_ignore_ascii_case(acct))
                    .map(|s| {
                        if s.is_maxed {
                            " **[100% MAXED - SHIFT TO NEXT]**"
                        } else {
                            ""
                        }
                    })
                    .unwrap_or("");
                println!("{}. **{}**{}", i + 1, acct, status_note);
            }

            println!("\n## Prioritization Flowchart");
            println!("```mermaid");
            println!("flowchart LR");
            print!("    Start([Start])");
            for acct in &context_rec.priority_list {
                print!(" --> {}", acct);
            }
            println!("\n```");
        }

        if !context_rec.monthly_allocations.is_empty() {
            println!("\n## Recommended Monthly Allocation Plan");
            for m in &context_rec.monthly_allocations {
                println!(
                    "- **{}:** ${:.2}/mo *(Target: ${:.2}/yr)* — {}",
                    m.account, m.monthly_amount, m.annual_target, m.note
                );
            }
        }

        println!("\n## Advisor Rationale");
        println!("{}", context_rec.rationale);
        return Ok(());
    }

    // Normal Text Output
    println!(
        "🎯 Registered Accounts Recommendation Plan ({} Rules):",
        country_str
    );
    println!("==================================================");
    println!("⚠️ {}", context_rec.disclaimer);
    println!(
        "• Gross Income: ${:.2} ({})",
        context_rec.income, context_rec.income_source
    );
    println!(
        "• Current Age: {} ({})",
        context_rec.age, context_rec.age_source
    );
    println!(
        "• First Home Goal: {}",
        if context_rec.has_home_goal {
            "Yes"
        } else {
            "No"
        }
    );
    println!(
        "• Jurisdiction: {}",
        if context_rec.country == "CA" {
            "Canada"
        } else {
            "United States"
        }
    );
    if let Some(surplus) = context_rec.monthly_savings_surplus {
        println!("• Monthly Surplus: ${:.2}/mo (from budget ledger)", surplus);
    }

    println!("\n🚀 Prioritized Order of Savings Vehicles:");
    for (i, acct) in context_rec.priority_list.iter().enumerate() {
        let status_note = context_rec
            .account_statuses
            .iter()
            .find(|s| s.account.eq_ignore_ascii_case(acct))
            .map(|s| {
                if s.is_maxed {
                    " [MAXED - SHIFT TO NEXT]"
                } else {
                    ""
                }
            })
            .unwrap_or("");
        println!("    {}. **{}**{}", i + 1, acct, status_note);
    }

    if !context_rec.monthly_allocations.is_empty() {
        println!("\n💵 Actionable Monthly Dollar Allocation:");
        for m in &context_rec.monthly_allocations {
            println!(
                "    • {}: ${:.2}/mo (Target: ${:.2}/yr) — {}",
                m.account, m.monthly_amount, m.annual_target, m.note
            );
        }
    }

    println!("\n📊 Flowchart Diagram:");
    println!("```mermaid");
    print!("flowchart LR\n    Start([Start])");
    for acct in &context_rec.priority_list {
        print!(" --> {}", acct);
    }
    println!("\n```");

    println!("\n💬 Strategic Advisor Rationale:");
    println!("{}", context_rec.rationale);

    Ok(())
}

// ----------------------------------------------------
// Unified Accounts Summary Dashboard
// ----------------------------------------------------
