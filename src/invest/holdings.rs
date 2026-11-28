use super::{get_subgroup_macro, InvestingConfig, INVEST_STORAGE_FILE};
use crate::storage::load_or_init;
use comfy_table::Table;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;

pub fn clean_ticker_symbol(symbol_raw: &str) -> String {
    let mut clean = symbol_raw
        .split(':')
        .next()
        .unwrap_or(symbol_raw)
        .trim()
        .to_uppercase();

    // Strip known exchange/country suffixes if present at the end
    let suffixes = &[".TO", ".V", ".VN", ".NE", ".CA", ".US"];
    for suffix in suffixes {
        if clean.ends_with(suffix) {
            clean = clean[..clean.len() - suffix.len()].to_string();
            break;
        }
    }
    clean
}

fn extract_yyyy_mm_dd(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    if bytes.len() < 10 {
        return None;
    }
    for i in 0..=bytes.len() - 10 {
        let sep1 = bytes[i + 4];
        let sep2 = bytes[i + 7];
        if (sep1 == b'-' || sep1 == b'_') && sep1 == sep2 {
            let candidate = &text[i..i + 10];
            let normalized = candidate.replace('_', "-");
            if let Ok(date) = chrono::NaiveDate::parse_from_str(&normalized, "%Y-%m-%d") {
                use chrono::Datelike;
                if (1970..=2100).contains(&date.year()) {
                    return Some(normalized);
                }
            }
        }
    }
    None
}

pub fn resolve_holdings_date(csv_path: &str, contents: &str) -> String {
    // 1. Check CSV content for an "As of YYYY-MM-DD..." line
    for line in contents.lines() {
        if line.to_lowercase().contains("as of") {
            if let Some(d) = extract_yyyy_mm_dd(line) {
                return d;
            }
        }
    }

    // 2. Check filename for a YYYY-MM-DD (or YYYY_MM_DD) date
    if let Some(file_name) = std::path::Path::new(csv_path)
        .file_name()
        .and_then(|n| n.to_str())
    {
        if let Some(d) = extract_yyyy_mm_dd(file_name) {
            return d;
        }
    }

    // 3. Fall back to the file's filesystem modified timestamp (mtime)
    if let Ok(mtime) = std::fs::metadata(csv_path).and_then(|m| m.modified()) {
        let dt: chrono::DateTime<chrono::Local> = mtime.into();
        return dt.format("%Y-%m-%d").to_string();
    }

    chrono::Local::now().format("%Y-%m-%d").to_string()
}

// Universal CSV Parser & Dynamic Classification
pub fn analyze_holdings(
    csv_path: &str,
    fx_rate: f64,
    json_output: bool,
    mermaid_output: bool,
    markdown_output: bool,
) -> Result<(), String> {
    if fx_rate <= 0.0 {
        return Err("FX rate must be a positive number.".to_string());
    }

    let mut file =
        File::open(csv_path).map_err(|_| format!("File not found at path: {}", csv_path))?;
    let mut contents = String::new();
    file.read_to_string(&mut contents)
        .map_err(|e| format!("Failed to read file: {}", e))?;

    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(contents.as_bytes());

    let headers = reader
        .headers()
        .map_err(|e| format!("Failed to parse CSV headers: {}", e))?;

    // 1. Semantic Header Mapping
    let mut symbol_idx = None;
    let mut desc_idx = None;
    let mut qty_idx = None;
    let mut mkt_val_idx = None;
    let mut curr_idx = None;
    let mut account_type_idx = None;

    for (i, h) in headers.iter().enumerate() {
        let norm = h.to_lowercase();
        if symbol_idx.is_none()
            && (norm == "symbol" || norm == "ticker" || norm == "sym" || norm == "security")
        {
            symbol_idx = Some(i);
        } else if desc_idx.is_none()
            && (norm == "description"
                || norm == "security description"
                || norm == "name"
                || norm == "security name")
        {
            desc_idx = Some(i);
        } else if qty_idx.is_none()
            && (norm == "quantity"
                || norm == "qty"
                || norm == "total qty"
                || norm == "units"
                || norm == "shares")
        {
            qty_idx = Some(i);
        } else if mkt_val_idx.is_none()
            && (norm == "market value"
                || norm == "mkt value"
                || norm == "value"
                || norm == "market value (cad)"
                || norm == "current value")
        {
            mkt_val_idx = Some(i);
        } else if curr_idx.is_none()
            && (norm == "currency"
                || norm == "curr"
                || norm == "market price currency"
                || norm == "denomination")
        {
            curr_idx = Some(i);
        } else if account_type_idx.is_none()
            && (norm == "account type"
                || norm == "account"
                || norm == "plan type"
                || norm == "account name"
                || norm == "class"
                || norm == "account_type")
        {
            account_type_idx = Some(i);
        }
    }

    let symbol_idx =
        symbol_idx.ok_or_else(|| "Could not find a valid Symbol column.".to_string())?;
    let qty_idx =
        qty_idx.ok_or_else(|| "Could not find a valid Quantity/Shares column.".to_string())?;
    let mkt_val_idx =
        mkt_val_idx.ok_or_else(|| "Could not find a valid Market Value column.".to_string())?;

    // Load Local Mappings Overrides
    let mut config: InvestingConfig = load_or_init(INVEST_STORAGE_FILE, InvestingConfig::default);

    struct Position {
        symbol: String,
        description: String,
        quantity: f64,
        original_currency: String,
        original_market_value: f64,
        fx_rate_applied: f64,
        market_value_cad: f64,
        subgroup: String,
        r#macro: String,
        is_unclassified: bool,
        account_type: String,
    }

    let mut positions = Vec::new();
    let mut total_portfolio_value = 0.0;
    let mut has_unspecified_currency = false;

    // 2. Parse Rows Dynamically
    for record_res in reader.records() {
        let record = match record_res {
            Ok(r) => r,
            Err(_) => continue, // Skip corrupt rows
        };

        if record.len() <= mkt_val_idx || record.len() <= symbol_idx || record.len() <= qty_idx {
            continue;
        }

        let symbol_raw = record.get(symbol_idx).unwrap_or_default().trim();
        if symbol_raw.is_empty() || symbol_raw.to_lowercase().starts_with("as of") {
            continue; // Skip footers / empty symbols
        }

        // Clean Ticker (strip exchange/country suffixes, preserve preferred shares/classes)
        let clean_symbol = clean_ticker_symbol(symbol_raw);

        let desc_raw = desc_idx
            .and_then(|idx| record.get(idx))
            .unwrap_or_default()
            .trim();
        let qty_raw = record.get(qty_idx).unwrap_or_default().trim();
        let mkt_val_raw = record.get(mkt_val_idx).unwrap_or_default().trim();
        let curr_raw = curr_idx
            .and_then(|idx| record.get(idx))
            .unwrap_or_default()
            .trim()
            .to_uppercase();

        let account_type = account_type_idx
            .and_then(|idx| record.get(idx))
            .unwrap_or("N/A")
            .trim()
            .to_string();
        let account_type = if account_type.is_empty() {
            "N/A".to_string()
        } else {
            account_type
        };

        // Sanitize numeric inputs (remove $, quotes, commas)
        let qty_clean: String = qty_raw
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        let mkt_val_clean: String = mkt_val_raw
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
            .collect();

        let quantity = qty_clean.parse::<f64>().unwrap_or(0.0);
        let original_market_value = mkt_val_clean.parse::<f64>().unwrap_or(0.0);

        if quantity == 0.0 || original_market_value == 0.0 {
            continue; // Skip zero balance accounts
        }

        // Explicit, Auditable Currency Handling
        let is_usd_symbol = symbol_raw.ends_with(".US") || symbol_raw.ends_with(":US");
        let is_cad_symbol = symbol_raw.ends_with(".TO")
            || symbol_raw.ends_with(".V")
            || symbol_raw.ends_with(".VN")
            || symbol_raw.ends_with(".NE")
            || symbol_raw.ends_with(":CA");

        let (detected_currency, is_explicit) = if curr_raw == "USD"
            || curr_raw == "USD$"
            || curr_raw == "$US"
            || curr_raw == "US"
            || is_usd_symbol
        {
            ("USD", true)
        } else if curr_raw == "CAD"
            || curr_raw == "CAD$"
            || curr_raw == "$CA"
            || curr_raw == "CA"
            || curr_raw == "CDN"
            || is_cad_symbol
        {
            ("CAD", true)
        } else if curr_raw.is_empty() {
            ("CAD", false)
        } else {
            ("CAD", true)
        };

        let (original_currency, fx_rate_applied, market_value_cad) = if detected_currency == "USD" {
            let converted = original_market_value * fx_rate;
            ("USD".to_string(), fx_rate, converted)
        } else if !is_explicit {
            has_unspecified_currency = true;
            ("CAD (Unspecified)".to_string(), 1.0, original_market_value)
        } else {
            ("CAD".to_string(), 1.0, original_market_value)
        };

        // 3. Three-Tier Classification
        let mut subgroup = String::new();
        let mut is_unclassified = false;

        // Tier 1: Local User Custom Overrides
        if let Some(overridden_subgroup) = config.holdings_overrides.get(&clean_symbol) {
            subgroup = overridden_subgroup.clone();
        }

        // Tier 2: Static Base Database
        if subgroup.is_empty() {
            subgroup = match clean_symbol.as_str() {
                "CASH" => "Cash".to_string(),
                "XIG" | "XGB" | "XCB" | "XRB" | "XHY" | "LQD" | "BND" | "AGG" | "TLT" | "VAB"
                | "ZAG" => "Bonds".to_string(),
                "XPF" | "CPD" | "PFF" | "ZPR" => "Preferred Shares".to_string(),
                "XIU" | "EWC" | "VCN" | "XIC" | "VDY" | "ZCN" | "HXT" | "XRE" | "REI.UN"
                | "ZRE" | "VRE" => "Canadian".to_string(),
                "XSP" | "XQQ" | "CUD" | "ILCB" | "XMC" | "FUTY" | "UTES" | "VOO" | "SPY"
                | "QQQ" | "VTI" | "IVV" | "IYR" | "VNQ" | "XLRE" | "XMD" | "XCS" | "IWM" | "VB"
                | "VO" => "US".to_string(),
                "XIN" | "XEF" | "VIU" | "VXUS" | "IXUS" | "IEFA" | "EFA" | "XEM" | "VEE"
                | "VWO" | "EEM" | "IEMG" | "CGR" | "WREI" | "VNQI" => "International".to_string(),
                _ => String::new(),
            };
        }

        // Tier 3: NLP Smart Name Heuristics
        if subgroup.is_empty() {
            let desc_norm = desc_raw.to_lowercase();
            subgroup = if desc_norm.contains("cash")
                || desc_norm.contains("savings")
                || desc_norm.contains("high interest")
                || desc_norm.contains("interest savings")
                || desc_norm.contains("money market")
            {
                "Cash".to_string()
            } else if desc_norm.contains("bond")
                || desc_norm.contains(" bd")
                || desc_norm.contains("corporate bd")
                || desc_norm.contains("government bd")
                || desc_norm.contains("fixed income")
                || desc_norm.contains("treasury")
                || desc_norm.contains("debenture")
            {
                "Bonds".to_string()
            } else if desc_norm.contains("preferred") || desc_norm.contains("pref") {
                "Preferred Shares".to_string()
            } else if desc_norm.contains("emerging")
                || desc_norm.contains(" em ")
                || desc_norm.contains("developing")
                || desc_norm.contains("eafe")
                || desc_norm.contains("international")
                || desc_norm.contains("europe")
                || desc_norm.contains("asia")
                || desc_norm.contains("global ex us")
                || desc_norm.contains("global ex-us")
                || desc_norm.contains("world")
            {
                "International".to_string()
            } else if desc_norm.contains("s&p 500")
                || desc_norm.contains("nasdaq")
                || desc_norm.contains("us ")
                || desc_norm.contains("u.s.")
                || desc_norm.contains("america")
                || desc_norm.contains("united states")
                || desc_norm.contains("mid-cap")
                || desc_norm.contains("utility")
                || desc_norm.contains("utils")
                || desc_norm.contains("small-cap")
                || desc_norm.contains("smallcap")
                || desc_norm.contains("dow jones")
                || desc_norm.contains("russell")
            {
                "US".to_string()
            } else if desc_norm.contains("canada")
                || desc_norm.contains("canadian")
                || desc_norm.contains("cdn")
                || desc_norm.contains("tsx 60")
                || desc_norm.contains("s&p/tsx")
                || desc_norm.contains("tsx composite")
            {
                "Canadian".to_string()
            } else if desc_norm.contains("reit")
                || desc_norm.contains("real estate")
                || desc_norm.contains("property")
                || desc_norm.contains("dividend")
                || desc_norm.contains("div ")
                || desc_norm.contains("yield")
            {
                if desc_norm.contains("global")
                    || desc_norm.contains("intl")
                    || desc_norm.contains("world")
                {
                    "International".to_string()
                } else if desc_norm.contains("can")
                    || desc_norm.contains("cdn")
                    || desc_norm.contains("toronto")
                {
                    "Canadian".to_string()
                } else {
                    "US".to_string()
                }
            } else {
                is_unclassified = true;
                "Unclassified (Other Equities)".to_string()
            };
        }

        let r#macro = get_subgroup_macro(&subgroup).to_string();
        total_portfolio_value += market_value_cad;

        let display_desc = if original_currency == "USD" {
            format!("{} (Converted @ {:.2} USD/CAD)", desc_raw, fx_rate)
        } else {
            desc_raw.to_string()
        };

        positions.push(Position {
            symbol: clean_symbol,
            description: display_desc,
            quantity,
            original_currency,
            original_market_value,
            fx_rate_applied,
            market_value_cad,
            subgroup,
            r#macro,
            is_unclassified,
            account_type,
        });
    }

    if positions.is_empty() {
        return Err("No positions parsed successfully. Check your CSV format.".to_string());
    }

    let holdings_date = resolve_holdings_date(csv_path, &contents);
    let mut snapshot = HashMap::new();
    for key in super::default_target_allocations().keys() {
        snapshot.insert(key.clone(), 0.0);
    }
    for p in &positions {
        let macro_key = format!("Macro: {}", p.r#macro);
        *snapshot.entry(macro_key).or_insert(0.0) += p.market_value_cad;
        *snapshot.entry(p.subgroup.clone()).or_insert(0.0) += p.market_value_cad;
    }
    for val in snapshot.values_mut() {
        *val = (*val * 100.0).round() / 100.0;
    }

    // Save snapshot of total portfolio value, asset group values, and holdings file date
    config
        .actual_allocations
        .insert(holdings_date.clone(), snapshot);
    config.last_portfolio_value_cad = Some(total_portfolio_value);
    config.last_holdings_date = Some(holdings_date);
    crate::storage::save_data(INVEST_STORAGE_FILE, &config)
        .map_err(|e| format!("Failed to save portfolio snapshot: {}", e))?;

    // Sort positions by Market Value Descending
    positions.sort_by(|a, b| b.market_value_cad.partial_cmp(&a.market_value_cad).unwrap());

    // Target sum validations
    let macro_sum: f64 = config
        .target_allocations
        .iter()
        .filter(|(k, _)| k.starts_with("Macro:"))
        .map(|(_, v)| *v)
        .sum();

    let group_sum: f64 = config
        .target_allocations
        .iter()
        .filter(|(k, _)| !k.starts_with("Macro:"))
        .map(|(_, v)| *v)
        .sum();

    let mut warnings = Vec::new();
    if has_unspecified_currency {
        warnings.push(
            "One or more holdings rows lacked explicit currency denomination and were treated as native CAD."
                .to_string(),
        );
    }
    if !config.target_allocations.is_empty() {
        if (macro_sum - 100.0).abs() > 0.01 {
            warnings.push(format!(
                "The sum of Macro target allocations ({:.1}%) does not equal 100%!",
                macro_sum
            ));
        }
        if (group_sum - 100.0).abs() > 0.01 {
            warnings.push(format!(
                "The sum of Group target allocations ({:.1}%) does not equal 100%!",
                group_sum
            ));
        }
    }

    // 4. Outputs
    if json_output {
        let mut summary_entries = Vec::new();
        let mut macro_allocations = HashMap::new();
        let mut group_allocations = HashMap::new();
        for p in &positions {
            *macro_allocations.entry(p.r#macro.clone()).or_insert(0.0) += p.market_value_cad;
            *group_allocations.entry(p.subgroup.clone()).or_insert(0.0) += p.market_value_cad;
        }

        let mut sorted_macro: Vec<_> = macro_allocations.into_iter().collect();
        sorted_macro.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

        let mut group_allocations_by_macro: HashMap<String, Vec<(String, f64)>> = HashMap::new();
        for (group_name, value) in group_allocations {
            let macro_name = get_subgroup_macro(&group_name).to_string();
            group_allocations_by_macro
                .entry(macro_name)
                .or_default()
                .push((group_name, value));
        }

        for (macro_name, value) in &sorted_macro {
            let actual_pct = (value / total_portfolio_value) * 100.0;
            let target_key = format!("Macro: {}", macro_name);
            let target_pct = config
                .target_allocations
                .get(&target_key)
                .cloned()
                .unwrap_or(0.0);
            let variance_pct = actual_pct - target_pct;

            summary_entries.push(serde_json::json!({
                "name": target_key,
                "value_cad": value,
                "actual_pct": actual_pct,
                "target_pct": target_pct,
                "variance_pct": variance_pct,
                "category_type": "macro"
            }));

            if let Some(mut groups) = group_allocations_by_macro.remove(macro_name) {
                groups.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
                for (group_name, group_val) in groups {
                    let actual_gp_pct = (group_val / total_portfolio_value) * 100.0;
                    let target_gp_pct = config
                        .target_allocations
                        .get(&group_name)
                        .cloned()
                        .unwrap_or(0.0);
                    let variance_gp_pct = actual_gp_pct - target_gp_pct;

                    summary_entries.push(serde_json::json!({
                        "name": group_name,
                        "value_cad": group_val,
                        "actual_pct": actual_gp_pct,
                        "target_pct": target_gp_pct,
                        "variance_pct": variance_gp_pct,
                        "category_type": "group"
                    }));
                }
            }
        }

        let serialized_positions: Vec<serde_json::Value> = positions
            .iter()
            .map(|p| {
                serde_json::json!({
                    "symbol": p.symbol,
                    "description": p.description,
                    "quantity": p.quantity,
                    "original_currency": p.original_currency,
                    "original_market_value": p.original_market_value,
                    "fx_rate_applied": p.fx_rate_applied,
                    "market_value_cad": p.market_value_cad,
                    "subgroup": p.subgroup,
                    "macro_category": p.r#macro,
                    "is_unclassified": p.is_unclassified,
                    "account_type": p.account_type
                })
            })
            .collect();
        let final_val = serde_json::json!({
            "total_portfolio_value_cad": total_portfolio_value,
            "fx_rate_applied": fx_rate,
            "positions": serialized_positions,
            "allocation_summary": summary_entries,
            "warnings": warnings
        });
        println!("{}", serde_json::to_string_pretty(&final_val).unwrap());
        return Ok(());
    }

    if mermaid_output {
        let mut macro_totals = HashMap::new();
        let mut subgroup_totals = HashMap::new();
        for p in &positions {
            *macro_totals.entry(p.r#macro.clone()).or_insert(0.0) += p.market_value_cad;
            *subgroup_totals.entry(p.subgroup.clone()).or_insert(0.0) += p.market_value_cad;
        }

        let mut macro_list: Vec<_> = macro_totals.into_iter().collect();
        macro_list.sort_by(|a, b| {
            b.1.partial_cmp(&a.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.0.cmp(&b.0))
        });

        let mut subgroup_list: Vec<_> = subgroup_totals.into_iter().collect();
        subgroup_list.sort_by(|a, b| {
            b.1.partial_cmp(&a.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.0.cmp(&b.0))
        });

        println!("```mermaid");
        println!(
            "pie title \"Portfolio Macro Allocation (Total Value: ${:.2} CAD)\"",
            total_portfolio_value
        );
        for (k, v) in &macro_list {
            let pct = (v / total_portfolio_value) * 100.0;
            println!("    \"{} ({:.1}%)\" : {:.0}", k, pct, v);
        }
        println!("```");

        println!("\n```mermaid");
        println!("pie title \"Detailed Asset Class Allocation\"");
        for (k, v) in &subgroup_list {
            let pct = (v / total_portfolio_value) * 100.0;
            println!("    \"{} ({:.1}%)\" : {:.0}", k, pct, v);
        }
        println!("```");
        return Ok(());
    }

    if markdown_output {
        println!("# 📈 Portfolio Position Report");
        println!("\n## Position Breakdown");
        println!(
            "\n| Symbol | Account Type | Description | QTY | Market Value (CAD) | Macro Category | Asset Group |"
        );
        println!("|---|---|---|---|---|---|---|");
        for p in &positions {
            let status_symbol = if p.is_unclassified {
                format!("{} [Unclassified]", p.symbol)
            } else {
                p.symbol.clone()
            };
            let clean_desc = p.description.replace('|', "\\|");
            let clean_acct = p.account_type.replace('|', "\\|");
            println!(
                "| `{}` | {} | {} | {:.0} | ${:.2} | {} | {} |",
                status_symbol,
                clean_acct,
                clean_desc,
                p.quantity,
                p.market_value_cad,
                p.r#macro,
                p.subgroup
            );
        }

        println!(
            "\n## Portfolio Summary (Total Value: **${:.2} CAD**)",
            total_portfolio_value
        );
        println!("\n| Asset Class / Group | Value (CAD) | Allocation % | Target % | Variance % |");
        println!("|---|---|---|---|---|");

        let mut macro_allocations = HashMap::new();
        let mut group_allocations = HashMap::new();
        for p in &positions {
            *macro_allocations.entry(p.r#macro.clone()).or_insert(0.0) += p.market_value_cad;
            *group_allocations.entry(p.subgroup.clone()).or_insert(0.0) += p.market_value_cad;
        }

        let mut sorted_macro: Vec<_> = macro_allocations.into_iter().collect();
        sorted_macro.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

        let mut group_allocations_by_macro: HashMap<String, Vec<(String, f64)>> = HashMap::new();
        for (group_name, value) in group_allocations {
            let macro_name = get_subgroup_macro(&group_name).to_string();
            group_allocations_by_macro
                .entry(macro_name)
                .or_default()
                .push((group_name, value));
        }

        for (k, v) in sorted_macro {
            let pct = (v / total_portfolio_value) * 100.0;
            let target_key = format!("Macro: {}", k);
            let target = config
                .target_allocations
                .get(&target_key)
                .cloned()
                .unwrap_or(0.0);
            let variance = pct - target;
            let variance_str = if variance >= 0.0 {
                format!("+{:.1}%", variance)
            } else {
                format!("{:.1}%", variance)
            };
            println!(
                "| **Macro: {}** | **${:.2}** | **{:.1}%** | **{:.1}%** | **{}** |",
                k, v, pct, target, variance_str
            );

            if let Some(mut groups) = group_allocations_by_macro.remove(&k) {
                groups.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
                for (group_name, group_val) in groups {
                    let gp_pct = (group_val / total_portfolio_value) * 100.0;
                    let target_gp = config
                        .target_allocations
                        .get(&group_name)
                        .cloned()
                        .unwrap_or(0.0);
                    let variance_gp = gp_pct - target_gp;
                    let variance_gp_str = if variance_gp >= 0.0 {
                        format!("+{:.1}%", variance_gp)
                    } else {
                        format!("{:.1}%", variance_gp)
                    };
                    println!(
                        "| &nbsp;&nbsp;↳ Group: {} | ${:.2} | {:.1}% | {:.1}% | {} |",
                        group_name, group_val, gp_pct, target_gp, variance_gp_str
                    );
                }
            }
        }
        if !warnings.is_empty() {
            println!("\n---");
            for w in &warnings {
                println!("\n> [!WARNING]");
                println!("> {}", w);
            }
        }
        return Ok(());
    }

    // Default: ASCII Table + Aggregate breakdowns
    println!("📈 Portfolio Position Report (Unified CAD View):");
    let mut table = Table::new();
    table.set_header(vec![
        "Symbol",
        "Account Type",
        "Description",
        "QTY",
        "Market Value (CAD)",
        "Macro Category",
        "Asset Group",
    ]);

    let mut macro_allocations = HashMap::new();
    let mut group_allocations = HashMap::new();

    for p in &positions {
        *macro_allocations.entry(p.r#macro.clone()).or_insert(0.0) += p.market_value_cad;
        *group_allocations.entry(p.subgroup.clone()).or_insert(0.0) += p.market_value_cad;

        let status_symbol = if p.is_unclassified {
            format!("{} [Unclassified]", p.symbol)
        } else {
            p.symbol.clone()
        };

        table.add_row(vec![
            &status_symbol,
            &p.account_type,
            &p.description,
            &format!("{:.0}", p.quantity),
            &format!("${:.2}", p.market_value_cad),
            &p.r#macro,
            &p.subgroup,
        ]);
    }

    println!("{}", table);
    println!(
        "\n💼 Portfolio Summary (Total: ${:.2} CAD):",
        total_portfolio_value
    );

    let mut sum_table = Table::new();
    sum_table.set_header(vec![
        "Asset Class / Group",
        "Value (CAD)",
        "Allocation %",
        "Target %",
        "Variance %",
    ]);

    // Sort allocations descending
    let mut sorted_macro: Vec<_> = macro_allocations.into_iter().collect();
    sorted_macro.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

    // Group allocations by macro category so we can print them underneath
    let mut group_allocations_by_macro: HashMap<String, Vec<(String, f64)>> = HashMap::new();
    for (group_name, value) in group_allocations {
        let macro_name = get_subgroup_macro(&group_name).to_string();
        group_allocations_by_macro
            .entry(macro_name)
            .or_default()
            .push((group_name, value));
    }

    for (k, v) in sorted_macro {
        let pct = (v / total_portfolio_value) * 100.0;
        let target_key = format!("Macro: {}", k);
        let target = config
            .target_allocations
            .get(&target_key)
            .cloned()
            .unwrap_or(0.0);
        let variance = pct - target;
        let variance_str = if variance >= 0.0 {
            format!("+{:.1}%", variance)
        } else {
            format!("{:.1}%", variance)
        };
        sum_table.add_row(vec![
            &format!("Macro: {}", k),
            &format!("${:.2}", v),
            &format!("{:.1}%", pct),
            &format!("{:.1}%", target),
            &variance_str,
        ]);

        if let Some(mut groups) = group_allocations_by_macro.remove(&k) {
            groups.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
            for (group_name, group_val) in groups {
                let gp_pct = (group_val / total_portfolio_value) * 100.0;
                let target_gp = config
                    .target_allocations
                    .get(&group_name)
                    .cloned()
                    .unwrap_or(0.0);
                let variance_gp = gp_pct - target_gp;
                let variance_gp_str = if variance_gp >= 0.0 {
                    format!("+{:.1}%", variance_gp)
                } else {
                    format!("{:.1}%", variance_gp)
                };
                sum_table.add_row(vec![
                    &format!("  ↳ Group: {}", group_name),
                    &format!("${:.2}", group_val),
                    &format!("{:.1}%", gp_pct),
                    &format!("{:.1}%", target_gp),
                    &variance_gp_str,
                ]);
            }
        }
    }

    println!("{}", sum_table);

    if !warnings.is_empty() {
        println!();
        for w in &warnings {
            println!("⚠️ Warning: {}", w);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clean_ticker_symbol() {
        assert_eq!(clean_ticker_symbol("TD.PR.S"), "TD.PR.S");
        assert_eq!(clean_ticker_symbol("TD.PR.S.TO"), "TD.PR.S");
        assert_eq!(clean_ticker_symbol("TD.PR.S:CA"), "TD.PR.S");
        assert_eq!(clean_ticker_symbol("VFV.TO"), "VFV");
        assert_eq!(clean_ticker_symbol("VFV.VN"), "VFV");
        assert_eq!(clean_ticker_symbol("VFV.NE"), "VFV");
        assert_eq!(clean_ticker_symbol("REI.UN"), "REI.UN");
        assert_eq!(clean_ticker_symbol("REI.UN.TO"), "REI.UN");
        assert_eq!(clean_ticker_symbol("BRK.B"), "BRK.B");
        assert_eq!(clean_ticker_symbol("BRK.B.US"), "BRK.B");
        assert_eq!(clean_ticker_symbol("AAPL:US"), "AAPL");
        assert_eq!(clean_ticker_symbol("CASH"), "CASH");
        assert_eq!(clean_ticker_symbol("  vfv.to  "), "VFV");
    }

    #[test]
    fn test_subgroup_macro_mapping() {
        assert_eq!(get_subgroup_macro("Bonds"), "Safe");
        assert_eq!(get_subgroup_macro("US"), "Growth");
        assert_eq!(get_subgroup_macro("Cash"), "Safe");
        assert_eq!(get_subgroup_macro("Preferred Shares"), "Safe");
        assert_eq!(get_subgroup_macro("Canadian"), "Growth");
        assert_eq!(get_subgroup_macro("International"), "Growth");
        assert_eq!(get_subgroup_macro("Other Equities"), "Unclassified");
        assert_eq!(
            get_subgroup_macro("Unclassified (Other Equities)"),
            "Unclassified"
        );
    }

    #[test]
    fn test_resolve_holdings_date() {
        // 1. "As of YYYY-MM-DD" in CSV content takes precedence
        let content_with_as_of =
            "Symbol,Quantity,Market Value\nVFV,10,1000\n\"As of 2026-05-21 21:26 GMT-04:00\",,\n";
        assert_eq!(
            resolve_holdings_date("/tmp/holdings-report-2026-04-10.csv", content_with_as_of),
            "2026-05-21"
        );

        // 2. Filename YYYY-MM-DD (or YYYY_MM_DD) used when content has no "As of" line
        let plain_content = "Symbol,Quantity,Market Value\nVFV,10,1000\n";
        assert_eq!(
            resolve_holdings_date("/tmp/holdings-report-2026-05-21.csv", plain_content),
            "2026-05-21"
        );
        assert_eq!(
            resolve_holdings_date("/tmp/positions_2026_03_15.csv", plain_content),
            "2026-03-15"
        );

        // 3. Filesystem mtime fallback when neither content nor filename has a date
        let mut temp_file = std::env::temp_dir();
        temp_file.push("plain_holdings_no_date.csv");
        std::fs::write(&temp_file, plain_content).unwrap();
        let expected_today = chrono::Local::now().format("%Y-%m-%d").to_string();
        assert_eq!(
            resolve_holdings_date(temp_file.to_str().unwrap(), plain_content),
            expected_today
        );
        let _ = std::fs::remove_file(temp_file);
    }

    #[test]
    fn test_analyze_holdings_stores_actual_allocations_by_date() {
        let mut dir = std::env::temp_dir();
        let unique_id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        dir.push(format!("finance_bro_holdings_actual_alloc_{}", unique_id));
        let _ = std::fs::create_dir_all(&dir);
        crate::storage::set_test_db_dir(Some(dir.clone()));

        // Pre-populate an earlier snapshot date in investing.json to verify historical log preservation
        let mut initial_config = InvestingConfig::default();
        initial_config
            .target_allocations
            .insert("XSP".to_string(), 7.0); // Stray ETF key should NOT be copied into actual_allocations
        let mut prior_map = HashMap::new();
        prior_map.insert("Macro: Growth".to_string(), 10000.0);
        prior_map.insert("US".to_string(), 10000.0);
        initial_config
            .actual_allocations
            .insert("2026-01-01".to_string(), prior_map);
        crate::storage::save_data(INVEST_STORAGE_FILE, &initial_config).unwrap();

        // Use a dated holdings filename (2026-05-21) to verify the holdings file date is stored
        let csv_path = dir.join("holdings-report-2026-05-21.csv");
        let csv_content = "Symbol,Description,Quantity,Market Value,Currency\n\
                           XSP,iShares Core S&P 500,100,5000.00,CAD\n\
                           XIU,iShares S&P/TSX 60,50,3000.00,CAD\n\
                           XBB,iShares Core Canadian Universe Bond,40,2000.00,CAD\n";
        std::fs::write(&csv_path, csv_content).unwrap();

        analyze_holdings(csv_path.to_str().unwrap(), 1.36, true, false, false).unwrap();

        let saved: InvestingConfig = load_or_init(INVEST_STORAGE_FILE, InvestingConfig::default);

        // Prior date preserved
        assert!(saved.actual_allocations.contains_key("2026-01-01"));
        assert_eq!(
            saved.actual_allocations["2026-01-01"]["Macro: Growth"],
            10000.0
        );

        // Holdings file date (2026-05-21) recorded in both last_holdings_date and actual_allocations
        assert_eq!(saved.last_holdings_date.as_deref(), Some("2026-05-21"));
        let file_date_alloc = saved
            .actual_allocations
            .get("2026-05-21")
            .expect("Expected snapshot for holdings file date 2026-05-21");
        assert_eq!(file_date_alloc.get("Macro: Growth"), Some(&8000.0));
        assert_eq!(file_date_alloc.get("US"), Some(&5000.0));
        assert_eq!(file_date_alloc.get("Canadian"), Some(&3000.0));
        assert_eq!(file_date_alloc.get("International"), Some(&0.0));
        assert_eq!(file_date_alloc.get("Macro: Safe"), Some(&2000.0));
        assert_eq!(file_date_alloc.get("Bonds"), Some(&2000.0));
        assert_eq!(file_date_alloc.get("Preferred Shares"), Some(&0.0));
        assert_eq!(file_date_alloc.get("Cash"), Some(&0.0));
        assert_eq!(file_date_alloc.get("XSP"), None);

        let _ = std::fs::remove_dir_all(dir);
        crate::storage::set_test_db_dir(None);
    }
}
