use crate::budget::ledger::ParsedTransaction;
use crate::budget::rules::{categorize_transaction, is_credit_card_payment};
use chrono::Local;
use std::collections::BTreeMap;
use std::path::Path;

fn is_pc_mastercard_header_or_name(line: &str) -> bool {
    if line.starts_with("Page ")
        || line.starts_with("President")
        || line.starts_with("Statement details")
        || line.starts_with("World Elite")
        || line.starts_with("Transaction")
        || line.starts_with("date")
        || line.starts_with("dd/mm")
        || line.starts_with("Posting")
        || line.starts_with("Account activity")
        || line.starts_with("Sub total")
        || line.starts_with("Total payment")
        || line.starts_with("Card member")
        || line.starts_with("Cardholder")
    {
        return true;
    }

    let words: Vec<&str> = line.split_whitespace().collect();
    if (2..=4).contains(&words.len())
        && words.iter().all(|w| {
            w.len() >= 2
                && w.chars()
                    .all(|c| c.is_ascii_alphabetic() || c == '.' || c == '-')
                && w == &w.to_uppercase()
        })
    {
        const NON_NAME_TOKENS: &[&str] = &[
            "INC", "LTD", "CORP", "STORE", "SHOP", "CAFE", "BAR", "GRILL", "MART", "FOOD", "GAS",
            "AUTO", "BANK", "PAY", "BNS", "AMEX", "VISA", "MC", "LLC", "CO",
        ];
        if !words.iter().any(|w| NON_NAME_TOKENS.contains(w)) {
            return true;
        }
    }

    false
}

#[allow(dead_code)]
pub fn parse_pc_mastercard_pdf(
    path: &Path,
    rules: &BTreeMap<String, String>,
) -> Result<Vec<ParsedTransaction>, String> {
    let text = pdf_extract::extract_text(path).map_err(|e| {
        format!(
            "Failed to extract text from PDF '{}': {}",
            path.display(),
            e
        )
    })?;
    parse_pc_mastercard_pdf_text(&text, rules)
}

pub fn parse_pc_mastercard_pdf_text(
    text: &str,
    rules: &BTreeMap<String, String>,
) -> Result<Vec<ParsedTransaction>, String> {
    let lines: Vec<&str> = text
        .lines()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    let mut statement_year: i32 = Local::now()
        .format("%Y")
        .to_string()
        .parse()
        .unwrap_or(2026);
    let mut statement_month: u32 = 1;

    for l in &lines {
        if l.starts_with("Statement date:") {
            let parts: Vec<&str> = l.split_whitespace().collect();
            if let Some(y_str) = parts.last() {
                if let Ok(y) = y_str.parse::<i32>() {
                    statement_year = y;
                }
            }
            if parts.len() >= 3 {
                let m_str = parts[2].trim_end_matches('.');
                statement_month = match m_str.to_lowercase().as_str() {
                    "jan" => 1,
                    "feb" => 2,
                    "mar" => 3,
                    "apr" => 4,
                    "may" => 5,
                    "jun" => 6,
                    "jul" => 7,
                    "aug" => 8,
                    "sep" => 9,
                    "oct" => 10,
                    "nov" => 11,
                    "dec" => 12,
                    _ => 1,
                };
            }
        }
    }

    let mut txs = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        let parts: Vec<&str> = l.split_whitespace().collect();
        if parts.len() == 2
            && parts[0].len() == 5
            && parts[0].contains('/')
            && parts[1].len() == 5
            && parts[1].contains('/')
        {
            let tx_date_raw = parts[0];
            let d_parts: Vec<&str> = tx_date_raw.split('/').collect();
            if d_parts.len() == 2 {
                if let (Ok(day), Ok(month)) = (d_parts[0].parse::<u32>(), d_parts[1].parse::<u32>())
                {
                    let tx_year = if month > statement_month && statement_month < 3 && month > 10 {
                        statement_year - 1
                    } else {
                        statement_year
                    };
                    let formatted_date = format!("{:04}-{:02}-{:02}", tx_year, month, day);

                    i += 1;
                    let mut desc_tokens = Vec::new();
                    while i < lines.len() {
                        let line_val = lines[i];
                        if line_val.starts_with('$')
                            || line_val.starts_with("-$")
                            || (line_val.starts_with('-')
                                && line_val.chars().nth(1).is_some_and(|c| c.is_ascii_digit()))
                        {
                            let clean_amt = line_val.replace(['$', ','], "");
                            if let Ok(raw_amt) = clean_amt.parse::<f64>() {
                                let desc = desc_tokens.join(" ");
                                if !is_credit_card_payment(&desc, rules) {
                                    let (tx_type, amount, category) = if raw_amt > 0.0 {
                                        let cat = categorize_transaction(&desc, false, rules);
                                        ("expense".to_string(), raw_amt, cat)
                                    } else {
                                        ("return".to_string(), raw_amt.abs(), "Return".to_string())
                                    };
                                    txs.push(ParsedTransaction {
                                        date: formatted_date.clone(),
                                        r#type: tx_type,
                                        amount,
                                        category,
                                        description: desc,
                                    });
                                }
                            }
                            i += 1;
                            break;
                        } else if is_pc_mastercard_header_or_name(line_val) {
                            i += 1;
                        } else {
                            desc_tokens.push(line_val);
                            i += 1;
                        }
                    }
                    continue;
                }
            }
        }
        i += 1;
    }

    Ok(txs)
}

fn month_to_num(m: &str) -> Option<u32> {
    match m.to_lowercase().as_str() {
        "jan" | "jan." | "january" => Some(1),
        "feb" | "feb." | "february" => Some(2),
        "mar" | "mar." | "march" => Some(3),
        "apr" | "apr." | "april" => Some(4),
        "may" => Some(5),
        "jun" | "jun." | "june" => Some(6),
        "jul" | "jul." | "july" => Some(7),
        "aug" | "aug." | "august" => Some(8),
        "sep" | "sep." | "september" => Some(9),
        "oct" | "oct." | "october" => Some(10),
        "nov" | "nov." | "november" => Some(11),
        "dec" | "dec." | "december" => Some(12),
        _ => None,
    }
}

fn is_amex_cardholder_header(l: &str) -> bool {
    let words: Vec<&str> = l.split_whitespace().collect();
    if (2..=4).contains(&words.len())
        && words.iter().all(|w| {
            w.len() >= 2
                && w.chars()
                    .all(|c| c.is_ascii_alphabetic() || c == '-' || c == '.')
                && *w == w.to_uppercase()
        })
    {
        const NON_NAME_TOKENS: &[&str] = &[
            "NEW",
            "PAYMENTS",
            "TRANSACTIONS",
            "FEES",
            "TOTAL",
            "AMOUNT",
            "DETAILS",
            "STATEMENT",
            "ACCOUNT",
            "CREDIT",
            "DEBIT",
            "BALANCE",
            "DATE",
        ];
        return !words.iter().any(|w| NON_NAME_TOKENS.contains(w));
    }
    false
}

#[allow(dead_code)]
pub fn parse_amex_pdf(
    path: &Path,
    rules: &BTreeMap<String, String>,
) -> Result<Vec<ParsedTransaction>, String> {
    let text = pdf_extract::extract_text(path).map_err(|e| {
        format!(
            "Failed to extract text from PDF '{}': {}",
            path.display(),
            e
        )
    })?;
    parse_amex_pdf_text(&text, rules)
}

pub fn parse_amex_pdf_text(
    text: &str,
    rules: &BTreeMap<String, String>,
) -> Result<Vec<ParsedTransaction>, String> {
    let lines: Vec<&str> = text
        .lines()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    // 1. Resolve statement closing year and month
    let mut statement_year: i32 = Local::now()
        .format("%Y")
        .to_string()
        .parse()
        .unwrap_or(2025);
    let mut statement_month: u32 = 1;

    for l in &lines {
        let parts: Vec<&str> = l.split_whitespace().collect();
        for (idx, token) in parts.iter().enumerate() {
            let clean_tok = token.trim_end_matches(',');
            if let Some(m_num) = month_to_num(clean_tok) {
                if idx + 2 < parts.len() {
                    let day_str = parts[idx + 1].trim_end_matches(',');
                    let year_str = parts[idx + 2].trim_end_matches(',');
                    if day_str.parse::<u32>().is_ok() {
                        if let Ok(y) = year_str.parse::<i32>() {
                            if (2000..=2100).contains(&y) {
                                statement_year = y;
                                statement_month = m_num;
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Split lines into pages
    let mut pages: Vec<Vec<&str>> = Vec::new();
    let mut current_page: Vec<&str> = Vec::new();

    for l in lines {
        if l.starts_with("Page ") && l.contains('/') && !current_page.is_empty() {
            pages.push(current_page);
            current_page = Vec::new();
        }
        current_page.push(l);
    }
    if !current_page.is_empty() {
        pages.push(current_page);
    }

    let mut all_txs = Vec::new();

    // 3. Process each page
    for page in pages {
        let is_tx_page = page.iter().any(|l| {
            l.contains("Statement of Account")
                || l.contains("Your Transactions")
                || l.contains("New Transactions")
                || l.contains("New Payments")
        });
        if !is_tx_page {
            continue;
        }

        let mut payment_descs: Vec<(String, String)> = Vec::new();
        let mut purchase_descs: Vec<(String, String)> = Vec::new();
        let mut fee_descs: Vec<(String, String)> = Vec::new();

        let mut in_details = false;
        let mut in_payments = false;
        let mut in_purchases = false;
        let mut in_fees = false;

        let mut payment_amounts: Vec<f64> = Vec::new();
        let mut purchase_amounts: Vec<f64> = Vec::new();
        let mut fee_amounts: Vec<f64> = Vec::new();

        let mut i = 0;
        while i < page.len() {
            let l = page[i];

            if l.starts_with("Transaction Date")
                || (l.starts_with("Transaction")
                    && i + 2 < page.len()
                    && page[i + 2].contains("Amount ($)"))
                || l.contains("Details Amount ($)")
            {
                in_details = true;
                i += 1;
                continue;
            }

            if in_details {
                if l.starts_with("New Payments") {
                    in_payments = true;
                    in_purchases = false;
                    in_fees = false;
                    i += 1;
                    continue;
                } else if l.starts_with("New Transactions for") {
                    in_purchases = true;
                    in_payments = false;
                    in_fees = false;
                    i += 1;
                    continue;
                } else if l.starts_with("Other Account Transactions")
                    || l.starts_with("Other  Account Transactions")
                {
                    in_fees = true;
                    in_purchases = false;
                    in_payments = false;
                    i += 1;
                    continue;
                } else if l.starts_with("Total of")
                    || l.starts_with("Your Transactions")
                    || l.starts_with("Statement of Account")
                {
                    in_payments = false;
                    in_purchases = false;
                    in_fees = false;
                    i += 1;
                    continue;
                }

                if !in_payments && !in_purchases && !in_fees && is_amex_cardholder_header(l) {
                    in_purchases = true;
                    i += 1;
                    continue;
                }

                let clean_line = l.replace(['$', ','], "");
                if let Ok(amt) = clean_line.parse::<f64>() {
                    if in_payments {
                        payment_amounts.push(amt);
                    } else if in_fees {
                        fee_amounts.push(amt);
                    } else if in_purchases {
                        purchase_amounts.push(amt);
                    }
                }
            } else {
                let parts: Vec<&str> = l.split_whitespace().collect();
                if parts.len() >= 4 {
                    let m1 = month_to_num(parts[0]);
                    let d1 = parts[1].parse::<u32>().ok();
                    let m2 = month_to_num(parts[2]);
                    let d2 = parts[3].parse::<u32>().ok();

                    if let (Some(mon1), Some(day1), Some(_), Some(_)) = (m1, d1, m2, d2) {
                        let tx_year = if mon1 > statement_month && statement_month < 3 && mon1 > 10
                        {
                            statement_year - 1
                        } else {
                            statement_year
                        };
                        let formatted_date = format!("{:04}-{:02}-{:02}", tx_year, mon1, day1);
                        let desc = parts[4..].join(" ").trim().to_string();

                        if desc.starts_with("PAYMENT RECEIVED") || desc.starts_with("PAYMENT BNS") {
                            payment_descs.push((formatted_date, desc));
                        } else if desc == "MEMBERSHIP FEE" || desc == "ANNUAL FEE" {
                            fee_descs.push((formatted_date, desc));
                        } else {
                            purchase_descs.push((formatted_date, desc));
                        }
                    }
                }
            }

            i += 1;
        }

        // Credit card payments (payment_descs) in credit card statements are ignored.

        // Match purchases
        let num_purchases = purchase_descs.len();
        for (idx, (date, desc)) in purchase_descs.into_iter().enumerate() {
            if is_credit_card_payment(&desc, rules) {
                continue;
            }
            if idx < purchase_amounts.len() {
                let raw_amt = purchase_amounts[idx];
                let (tx_type, amount, category) = if raw_amt < 0.0 {
                    ("return".to_string(), raw_amt.abs(), "Return".to_string())
                } else {
                    let cat = categorize_transaction(&desc, false, rules);
                    ("expense".to_string(), raw_amt, cat)
                };
                all_txs.push(ParsedTransaction {
                    date,
                    r#type: tx_type,
                    amount,
                    category,
                    description: desc,
                });
            }
        }

        // Match fees
        for (idx, (date, desc)) in fee_descs.into_iter().enumerate() {
            let amount = if idx < fee_amounts.len() {
                fee_amounts[idx].abs()
            } else if purchase_amounts.len() > num_purchases {
                purchase_amounts.last().copied().unwrap_or(0.0).abs()
            } else {
                0.0
            };
            if amount > 0.0 {
                let category = categorize_transaction(&desc, false, rules);
                all_txs.push(ParsedTransaction {
                    date,
                    r#type: "expense".to_string(),
                    amount,
                    category,
                    description: desc,
                });
            }
        }
    }

    Ok(all_txs)
}
