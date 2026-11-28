pub mod csv;
pub mod ofx;
pub mod pdf;

pub use csv::*;
pub use ofx::*;
pub use pdf::*;

use crate::budget::ledger::ParsedTransaction;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub fn resolve_path(path_str: &str) -> PathBuf {
    if path_str.starts_with("~/") || path_str == "~" {
        if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
            let path_without_tilde = path_str[1..].trim_start_matches('/');
            return PathBuf::from(home).join(path_without_tilde);
        }
    }
    PathBuf::from(path_str)
}

pub struct ParsedStatementFile {
    pub detected_account_type: String,
    pub transactions: Vec<ParsedTransaction>,
}

pub fn parse_statement_file_detailed(
    path: &Path,
    rules: &BTreeMap<String, String>,
) -> Result<ParsedStatementFile, String> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if extension == "pdf" {
        let text = pdf_extract::extract_text(path).map_err(|e| {
            format!(
                "Failed to extract text from PDF '{}': {}",
                path.display(),
                e
            )
        })?;
        let upper = text.to_uppercase();
        if upper.contains("AMERICAN EXPRESS")
            || upper.contains("AMERICANEXPRESS")
            || upper.contains("AMEX BANK")
        {
            let txs = parse_amex_pdf_text(&text, rules)?;
            return Ok(ParsedStatementFile {
                detected_account_type: "Credit Card".to_string(),
                transactions: txs,
            });
        }
        let txs = parse_pc_mastercard_pdf_text(&text, rules)?;
        return Ok(ParsedStatementFile {
            detected_account_type: "Credit Card".to_string(),
            transactions: txs,
        });
    }

    if extension == "ofx" || extension == "qfx" || extension == "qbo" {
        let contents = fs::read_to_string(path)
            .map_err(|e| format!("Failed to read file '{}': {}", path.display(), e))?;
        let upper = contents.to_uppercase();
        let detected_account_type = if upper.contains("<CCACCTFROM>")
            || upper.contains("<CCSTMTTRN>")
            || upper.contains("<CREDITCARDMSGSRSV1>")
        {
            "Credit Card".to_string()
        } else if upper.contains("<ACCTTYPE>CHECKING") || upper.contains("<ACCTTYPE>CHEQUING") {
            "Chequing".to_string()
        } else if upper.contains("<ACCTTYPE>SAVINGS") {
            "Savings".to_string()
        } else {
            "Bank Account".to_string()
        };
        let txs = parse_ofx_content(&contents, rules)?;
        return Ok(ParsedStatementFile {
            detected_account_type,
            transactions: txs,
        });
    }

    if extension == "csv" {
        let contents = fs::read_to_string(path)
            .map_err(|e| format!("Failed to read file '{}': {}", path.display(), e))?;
        let clean_content = contents.trim_start_matches('\u{feff}');
        let first_line = clean_content.lines().next().unwrap_or("").to_lowercase();
        let file_name_upper = path
            .file_name()
            .and_then(|f| f.to_str())
            .unwrap_or("")
            .to_uppercase();

        if first_line.contains("card member")
            || (first_line.contains("date processed") && first_line.contains("account #"))
        {
            let txs = parse_amex_csv(&contents, rules)?;
            return Ok(ParsedStatementFile {
                detected_account_type: "Credit Card".to_string(),
                transactions: txs,
            });
        } else if first_line.contains("sub-description")
            || first_line.contains("type of transaction")
            || (first_line.contains("filter") && first_line.contains("balance"))
        {
            let detected_account_type = if file_name_upper.contains("SAVINGS")
                || file_name_upper.contains("MONEY MASTER")
            {
                "Savings".to_string()
            } else if file_name_upper.contains("VISA")
                || file_name_upper.contains("MASTERCARD")
                || file_name_upper.contains("CREDIT")
            {
                "Credit Card".to_string()
            } else {
                "Chequing".to_string()
            };
            let txs = parse_scotiabank_csv(&contents, rules)?;
            return Ok(ParsedStatementFile {
                detected_account_type,
                transactions: txs,
            });
        } else {
            let detected_account_type = if first_line.contains("card number")
                || first_line.contains("cardmember")
                || first_line.contains("discover")
                || first_line.contains("apple card")
                || first_line.contains("credit card")
                || file_name_upper.contains("VISA")
                || file_name_upper.contains("MASTERCARD")
                || file_name_upper.contains("AMEX")
                || file_name_upper.contains("CREDIT")
            {
                "Credit Card".to_string()
            } else if first_line.contains("chequing")
                || first_line.contains("checking")
                || file_name_upper.contains("CHEQUING")
                || file_name_upper.contains("CHECKING")
            {
                "Chequing".to_string()
            } else if first_line.contains("savings") || file_name_upper.contains("SAVINGS") {
                "Savings".to_string()
            } else if first_line.contains("line of credit") || file_name_upper.contains("LOC") {
                "Line of Credit".to_string()
            } else {
                "Bank Account".to_string()
            };
            let txs = parse_semantic_csv(&contents, rules)?;
            return Ok(ParsedStatementFile {
                detected_account_type,
                transactions: txs,
            });
        }
    }

    Err(format!(
        "Unsupported statement file format '{}'. Supported formats are CSV, PDF, OFX, QFX, and QBO.",
        path.display()
    ))
}

#[allow(dead_code)]
pub fn parse_statement_file(
    path: &Path,
    rules: &BTreeMap<String, String>,
) -> Result<Vec<ParsedTransaction>, String> {
    parse_statement_file_detailed(path, rules).map(|res| res.transactions)
}
