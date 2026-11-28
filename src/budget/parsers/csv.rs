use crate::budget::ledger::{parse_currency_amount, parse_flexible_date, ParsedTransaction};
use crate::budget::rules::{categorize_transaction, is_credit_card_payment};
use std::collections::BTreeMap;

pub fn parse_scotiabank_csv(
    contents: &str,
    rules: &BTreeMap<String, String>,
) -> Result<Vec<ParsedTransaction>, String> {
    let clean_content = contents.trim_start_matches('\u{feff}');
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(clean_content.as_bytes());

    let headers = rdr
        .headers()
        .map_err(|e| format!("Failed to parse CSV headers: {}", e))?;

    let mut date_idx = None;
    let mut desc_idx = None;
    let mut sub_desc_idx = None;
    let mut amt_idx = None;

    for (i, h) in headers.iter().enumerate() {
        let norm = h.trim().to_lowercase();
        if date_idx.is_none() && norm == "date" {
            date_idx = Some(i);
        } else if desc_idx.is_none() && norm == "description" {
            desc_idx = Some(i);
        } else if sub_desc_idx.is_none() && (norm == "sub-description" || norm == "sub description")
        {
            sub_desc_idx = Some(i);
        } else if amt_idx.is_none() && norm == "amount" {
            amt_idx = Some(i);
        }
    }

    let date_idx = date_idx.ok_or_else(|| "Missing Date column in Scotiabank CSV.".to_string())?;
    let desc_idx =
        desc_idx.ok_or_else(|| "Missing Description column in Scotiabank CSV.".to_string())?;
    let amt_idx = amt_idx.ok_or_else(|| "Missing Amount column in Scotiabank CSV.".to_string())?;

    let mut txs = Vec::new();
    for result in rdr.records() {
        let record = result.map_err(|e| format!("Failed to parse CSV record: {}", e))?;
        let date_str = record.get(date_idx).unwrap_or("").trim();
        let desc = record.get(desc_idx).unwrap_or("").trim();
        let sub_desc = sub_desc_idx
            .and_then(|idx| record.get(idx))
            .unwrap_or("")
            .trim();
        let amt_str = record.get(amt_idx).unwrap_or("").trim();

        if date_str.is_empty() || amt_str.is_empty() {
            continue;
        }

        let clean_amt = amt_str.replace(['$', ','], "");
        let raw_amt = clean_amt
            .parse::<f64>()
            .map_err(|e| format!("Invalid amount '{}': {}", amt_str, e))?;

        if raw_amt == 0.0 {
            continue;
        }

        let (tx_type, amount) = if raw_amt < 0.0 {
            ("expense".to_string(), raw_amt.abs())
        } else {
            ("income".to_string(), raw_amt)
        };

        let combined_desc = if !sub_desc.is_empty() {
            if desc.is_empty() {
                sub_desc.to_string()
            } else {
                format!("{} - {}", desc, sub_desc)
            }
        } else {
            desc.to_string()
        };

        let category = categorize_transaction(&combined_desc, tx_type == "income", rules);

        txs.push(ParsedTransaction {
            date: date_str.to_string(),
            r#type: tx_type,
            amount,
            category,
            description: combined_desc,
        });
    }

    Ok(txs)
}

pub fn parse_amex_csv(
    contents: &str,
    rules: &BTreeMap<String, String>,
) -> Result<Vec<ParsedTransaction>, String> {
    let clean_content = contents.trim_start_matches('\u{feff}');
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(clean_content.as_bytes());

    let headers = rdr
        .headers()
        .map_err(|e| format!("Failed to parse CSV headers: {}", e))?;

    let mut date_idx = None;
    let mut desc_idx = None;
    let mut amt_idx = None;

    for (i, h) in headers.iter().enumerate() {
        let norm = h.trim().to_lowercase();
        if date_idx.is_none() && norm == "date" {
            date_idx = Some(i);
        } else if desc_idx.is_none() && norm == "description" {
            desc_idx = Some(i);
        } else if amt_idx.is_none() && norm == "amount" {
            amt_idx = Some(i);
        }
    }

    let date_idx = date_idx.ok_or_else(|| "Missing Date column in Amex CSV.".to_string())?;
    let desc_idx = desc_idx.ok_or_else(|| "Missing Description column in Amex CSV.".to_string())?;
    let amt_idx = amt_idx.ok_or_else(|| "Missing Amount column in Amex CSV.".to_string())?;

    let mut txs = Vec::new();
    for result in rdr.records() {
        let record = result.map_err(|e| format!("Failed to parse CSV record: {}", e))?;
        let date_str = record.get(date_idx).unwrap_or("").trim();
        let desc = record.get(desc_idx).unwrap_or("").trim();
        let amt_str = record.get(amt_idx).unwrap_or("").trim();

        if date_str.is_empty() || amt_str.is_empty() {
            continue;
        }

        let clean_amt = amt_str.replace(['$', ','], "");
        let raw_amt = clean_amt
            .parse::<f64>()
            .map_err(|e| format!("Invalid amount '{}': {}", amt_str, e))?;

        if raw_amt == 0.0 {
            continue;
        }

        if is_credit_card_payment(desc, rules) {
            continue;
        }

        let (tx_type, amount, category) = if raw_amt > 0.0 {
            let cat = categorize_transaction(desc, false, rules);
            ("expense".to_string(), raw_amt, cat)
        } else {
            ("return".to_string(), raw_amt.abs(), "Return".to_string())
        };

        // Parse date e.g. "27 Feb 2026"
        let parsed_date = chrono::NaiveDate::parse_from_str(date_str, "%d %b %Y")
            .or_else(|_| chrono::NaiveDate::parse_from_str(date_str, "%e %b %Y"))
            .or_else(|_| chrono::NaiveDate::parse_from_str(date_str, "%Y-%m-%d"))
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_else(|_| date_str.to_string());

        txs.push(ParsedTransaction {
            date: parsed_date,
            r#type: tx_type,
            amount,
            category,
            description: desc.to_string(),
        });
    }

    Ok(txs)
}

pub fn parse_semantic_csv(
    contents: &str,
    rules: &BTreeMap<String, String>,
) -> Result<Vec<ParsedTransaction>, String> {
    let clean_content = contents.trim_start_matches('\u{feff}');

    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(clean_content.as_bytes());

    let mut records: Vec<csv::StringRecord> = Vec::new();
    for rec in rdr.records().flatten() {
        if !rec.is_empty() && rec.iter().any(|field| !field.trim().is_empty()) {
            records.push(rec);
        }
    }

    if records.is_empty() {
        return Ok(Vec::new());
    }

    let first_row = &records[0];
    let col0 = first_row.get(0).unwrap_or("").trim();
    let is_header = parse_flexible_date(col0).is_err()
        || first_row.iter().any(|cell| {
            let lower = cell.to_lowercase();
            lower.contains("date")
                || lower.contains("amount")
                || lower.contains("description")
                || lower.contains("debit")
                || lower.contains("credit")
                || lower.contains("account")
                || lower.contains("card")
        });

    if is_header {
        let headers = first_row;
        let mut date_col = None;
        let mut desc_cols = Vec::new();
        let mut amt_col = None;
        let mut debit_col = None;
        let mut credit_col = None;
        let mut category_col = None;
        let mut is_bmo_style = false;
        let mut is_discover_style = false;
        let mut is_amex_style = false;

        let mut header_names: Vec<String> = Vec::new();
        for (i, h) in headers.iter().enumerate() {
            let norm = h.trim().to_lowercase();
            header_names.push(norm.clone());

            if norm == "item #" || norm == "card #" {
                is_bmo_style = true;
            }
            if norm == "trans. date" {
                is_discover_style = true;
            }
            if norm == "card member"
                || (norm == "date processed"
                    && headers
                        .iter()
                        .any(|c| c.to_lowercase().contains("account #")))
            {
                is_amex_style = true;
            }

            if date_col.is_none()
                && (norm == "date"
                    || norm == "transaction date"
                    || norm == "trans date"
                    || norm == "posting date"
                    || norm == "posted date"
                    || norm == "clearing date"
                    || norm == "date processed"
                    || norm == "date de transaction")
            {
                date_col = Some(i);
            } else if norm == "debit"
                || norm == "debit ($)"
                || norm == "funds out"
                || norm == "withdrawal"
                || norm == "withdrawals"
                || norm == "débit"
                || norm == "charge"
                || norm == "spent"
            {
                debit_col = Some(i);
            } else if norm == "credit"
                || norm == "credit ($)"
                || norm == "funds in"
                || norm == "deposit"
                || norm == "deposits"
                || norm == "crédit"
                || norm == "payment"
                || norm == "payments"
            {
                credit_col = Some(i);
            } else if category_col.is_none()
                && (norm == "category" || norm == "cat" || norm == "catégorie")
            {
                category_col = Some(i);
            } else if amt_col.is_none()
                && (norm == "amount"
                    || norm == "amount (usd)"
                    || norm == "amount ($)"
                    || norm == "cad$"
                    || norm == "usd$"
                    || norm == "montant"
                    || norm == "net amount"
                    || norm == "transaction amount")
            {
                amt_col = Some(i);
            } else if norm.contains("description")
                || norm == "details"
                || norm == "transaction details"
                || norm == "merchant"
                || norm == "name"
                || norm == "payee"
                || norm == "memo"
                || norm == "sub-description"
                || norm == "sub description"
                || norm == "particulars"
                || norm == "activity"
            {
                desc_cols.push(i);
            }
        }

        if date_col.is_none() {
            for (i, h) in header_names.iter().enumerate() {
                if h.contains("date") {
                    date_col = Some(i);
                    break;
                }
            }
        }

        let date_idx =
            date_col.ok_or_else(|| "Could not find a Date column in CSV.".to_string())?;

        let is_credit_card = is_bmo_style
            || is_discover_style
            || is_amex_style
            || header_names.iter().any(|h| {
                h.contains("card")
                    || h.contains("cardmember")
                    || h.contains("discover")
                    || h.contains("apple card")
                    || h.contains("merchant")
                    || h.contains("post date")
                    || h.contains("clearing date")
                    || h == "trans. date"
            });

        let mut txs = Vec::new();
        for record in records.iter().skip(1) {
            let raw_date = record.get(date_idx).unwrap_or("").trim();
            if raw_date.is_empty() {
                continue;
            }

            let formatted_date = match parse_flexible_date(raw_date) {
                Ok(d) => d,
                Err(_) => continue,
            };

            let mut desc_parts = Vec::new();
            for &idx in &desc_cols {
                if let Some(val) = record.get(idx) {
                    let trimmed = val.trim();
                    if !trimmed.is_empty() {
                        desc_parts.push(trimmed);
                    }
                }
            }
            let description = if desc_parts.is_empty() {
                let mut fallback_desc = "Unlabeled Transaction".to_string();
                for (idx, val) in record.iter().enumerate() {
                    if idx != date_idx
                        && Some(idx) != amt_col
                        && Some(idx) != debit_col
                        && Some(idx) != credit_col
                    {
                        let t = val.trim();
                        if !t.is_empty() && parse_currency_amount(t).is_err() {
                            fallback_desc = t.to_string();
                            break;
                        }
                    }
                }
                fallback_desc
            } else {
                desc_parts.join(" - ")
            };

            let (tx_type, amount) = if let (Some(d_idx), Some(c_idx)) = (debit_col, credit_col) {
                let debit_str = record.get(d_idx).unwrap_or("").trim();
                let credit_str = record.get(c_idx).unwrap_or("").trim();

                let debit_val = if !debit_str.is_empty() {
                    parse_currency_amount(debit_str).ok().map(|v| v.abs())
                } else {
                    None
                };

                let credit_val = if !credit_str.is_empty() {
                    parse_currency_amount(credit_str).ok().map(|v| v.abs())
                } else {
                    None
                };

                if let Some(d) = debit_val {
                    if d > 0.0 {
                        ("expense".to_string(), d)
                    } else if let Some(c) = credit_val {
                        ("income".to_string(), c)
                    } else {
                        continue;
                    }
                } else if let Some(c) = credit_val {
                    if c > 0.0 {
                        ("income".to_string(), c)
                    } else {
                        continue;
                    }
                } else {
                    continue;
                }
            } else if let Some(a_idx) = amt_col {
                let amt_str = record.get(a_idx).unwrap_or("").trim();
                if amt_str.is_empty() {
                    continue;
                }
                let raw_amt = match parse_currency_amount(amt_str) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                if raw_amt == 0.0 {
                    continue;
                }

                if is_bmo_style || is_discover_style || is_amex_style {
                    if raw_amt > 0.0 {
                        ("expense".to_string(), raw_amt)
                    } else {
                        ("income".to_string(), raw_amt.abs())
                    }
                } else if raw_amt < 0.0 {
                    ("expense".to_string(), raw_amt.abs())
                } else {
                    ("income".to_string(), raw_amt)
                }
            } else {
                continue;
            };

            if (is_credit_card || tx_type == "income")
                && is_credit_card_payment(&description, rules)
            {
                continue;
            }

            let (tx_type, amount, category) = if is_credit_card && tx_type == "income" {
                ("return".to_string(), amount, "Return".to_string())
            } else {
                let rule_cat = categorize_transaction(&description, tx_type == "income", rules);
                let cat =
                    if rule_cat == "General" || rule_cat == "Uncategorized" || rule_cat == "Income"
                    {
                        if let Some(c_idx) = category_col {
                            let csv_cat = record.get(c_idx).unwrap_or("").trim();
                            if !csv_cat.is_empty() {
                                csv_cat.to_string()
                            } else {
                                rule_cat
                            }
                        } else {
                            rule_cat
                        }
                    } else {
                        rule_cat
                    };
                (tx_type, amount, cat)
            };

            txs.push(ParsedTransaction {
                date: formatted_date,
                r#type: tx_type,
                amount,
                category,
                description,
            });
        }

        Ok(txs)
    } else {
        // Headerless CSV (e.g. TD EasyWeb)
        let mut txs = Vec::new();
        for record in records {
            if record.len() < 2 {
                continue;
            }
            let raw_date = record.get(0).unwrap_or("").trim();
            let formatted_date = match parse_flexible_date(raw_date) {
                Ok(d) => d,
                Err(_) => continue,
            };

            let description = record.get(1).unwrap_or("").trim().to_string();
            if description.is_empty() {
                continue;
            }

            let (tx_type, amount) = if record.len() >= 4 {
                let debit_str = record.get(2).unwrap_or("").trim();
                let credit_str = record.get(3).unwrap_or("").trim();
                let d_val = parse_currency_amount(debit_str).ok().map(|v| v.abs());
                let c_val = parse_currency_amount(credit_str).ok().map(|v| v.abs());

                if let Some(d) = d_val {
                    if d > 0.0 {
                        ("expense".to_string(), d)
                    } else if let Some(c) = c_val {
                        ("income".to_string(), c)
                    } else {
                        continue;
                    }
                } else if let Some(c) = c_val {
                    if c > 0.0 {
                        ("income".to_string(), c)
                    } else {
                        continue;
                    }
                } else {
                    continue;
                }
            } else if record.len() >= 3 {
                let amt_str = record.get(2).unwrap_or("").trim();
                let raw_amt = match parse_currency_amount(amt_str) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                if raw_amt == 0.0 {
                    continue;
                }
                if raw_amt < 0.0 {
                    ("expense".to_string(), raw_amt.abs())
                } else {
                    ("income".to_string(), raw_amt)
                }
            } else {
                continue;
            };

            let category = categorize_transaction(&description, tx_type == "income", rules);

            txs.push(ParsedTransaction {
                date: formatted_date,
                r#type: tx_type,
                amount,
                category,
                description,
            });
        }

        Ok(txs)
    }
}
