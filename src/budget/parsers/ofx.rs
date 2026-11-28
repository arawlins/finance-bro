use crate::budget::ledger::{parse_currency_amount, parse_flexible_date, ParsedTransaction};
use crate::budget::rules::{categorize_transaction, is_credit_card_payment};
use std::collections::BTreeMap;

pub fn parse_ofx_content(
    contents: &str,
    rules: &BTreeMap<String, String>,
) -> Result<Vec<ParsedTransaction>, String> {
    let mut txs = Vec::new();
    let upper = contents.to_uppercase();
    let is_credit_card = upper.contains("<CREDITCARDMSGSRSV1>")
        || upper.contains("<CCSTMTTRNRS>")
        || upper.contains("<CCACCTFROM>");
    let mut search_idx = 0;

    while let Some(start_pos) = upper[search_idx..].find("<STMTTRN>") {
        let block_start = search_idx + start_pos + "<STMTTRN>".len();
        let block_end = if let Some(end_pos) = upper[block_start..].find("</STMTTRN>") {
            block_start + end_pos
        } else if let Some(next_trn) = upper[block_start..].find("<STMTTRN>") {
            block_start + next_trn
        } else if let Some(list_end) = upper[block_start..].find("</BANKTRANLIST>") {
            block_start + list_end
        } else {
            contents.len()
        };

        let block = &contents[block_start..block_end];
        search_idx = block_end;

        let extract_tag = |tag: &str| -> Option<String> {
            let tag_upper = format!("<{}>", tag.to_uppercase());
            let block_upper = block.to_uppercase();
            if let Some(t_start) = block_upper.find(&tag_upper) {
                let val_start = t_start + tag_upper.len();
                let close_tag = format!("</{}>", tag.to_uppercase());
                let val_end = if let Some(c_end) = block_upper[val_start..].find(&close_tag) {
                    val_start + c_end
                } else if let Some(nl_end) = block[val_start..].find(['\n', '\r', '<']) {
                    val_start + nl_end
                } else {
                    block.len()
                };
                let val = block[val_start..val_end].trim();
                if !val.is_empty() {
                    return Some(val.to_string());
                }
            }
            None
        };

        let trntype = extract_tag("TRNTYPE").unwrap_or_default().to_uppercase();
        let dtposted = extract_tag("DTPOSTED").unwrap_or_default();
        let trnamt = extract_tag("TRNAMT").unwrap_or_default();
        let name = extract_tag("NAME").unwrap_or_default();
        let memo = extract_tag("MEMO").unwrap_or_default();

        if dtposted.is_empty() || trnamt.is_empty() {
            continue;
        }

        let formatted_date = match parse_flexible_date(&dtposted) {
            Ok(d) => d,
            Err(_) => continue,
        };

        let raw_amt = match parse_currency_amount(&trnamt) {
            Ok(v) => v,
            Err(_) => continue,
        };

        if raw_amt == 0.0 {
            continue;
        }

        let description = if !name.is_empty() && !memo.is_empty() && name != memo {
            format!("{} - {}", name, memo)
        } else if !name.is_empty() {
            name
        } else if !memo.is_empty() {
            memo
        } else {
            "OFX Transaction".to_string()
        };

        let (tx_type, amount) =
            if raw_amt < 0.0 || trntype == "DEBIT" || trntype == "CHECK" || trntype == "FEE" {
                ("expense".to_string(), raw_amt.abs())
            } else {
                ("income".to_string(), raw_amt.abs())
            };

        if is_credit_card && is_credit_card_payment(&description, rules) {
            continue;
        }

        let (tx_type, amount, category) = if is_credit_card && tx_type == "income" {
            ("return".to_string(), amount, "Return".to_string())
        } else {
            let cat = categorize_transaction(&description, tx_type == "income", rules);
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
}
