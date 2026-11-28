use crate::budget::RULES_STORAGE_FILE;
use crate::storage::{load_or_init, save_data};
use comfy_table::Table;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize)]
pub struct BudgetRules {
    pub category_rules: BTreeMap<String, String>,
}

#[allow(dead_code)]
pub const STANDARD_CATEGORIES: &[&str] = &[
    "Groceries",
    "Dining",
    "Transportation",
    "Home",
    "Utilities",
    "Entertainment",
    "Shopping",
    "Health",
    "Fitness",
    "Personal Care",
    "Travel",
    "Insurance",
    "Taxes",
    "Income",
    "Salary",
    "Credit Card Payment",
    "Transfer",
    "Education",
    "Pets",
    "Return",
    "Reimbursement",
    "Other",
];

#[allow(dead_code)]
pub fn standard_categories() -> &'static [&'static str] {
    STANDARD_CATEGORIES
}

#[allow(dead_code)]
pub fn is_standard_category(category: &str) -> bool {
    STANDARD_CATEGORIES
        .iter()
        .any(|c| c.eq_ignore_ascii_case(category.trim()))
}

pub fn suggest_category(input: &str) -> Option<&'static str> {
    let lower = input.trim().to_lowercase();
    match lower.as_str() {
        "food" | "restaurant" | "restaurants" | "cafe" | "coffee" | "bars" | "bar"
        | "fast food" | "takeout" | "dining out" => Some("Dining"),
        "grocery" | "supermarket" | "market" | "food market" | "produce" | "bakery" => {
            Some("Groceries")
        }
        "gas" | "fuel" | "transit" | "transit fare" | "bus" | "train" | "subway" | "toll"
        | "tolls" | "rideshare" | "taxi" | "auto" | "car" => Some("Transportation"),
        "gym" | "fitness center" | "sports" | "workout" | "athletics" | "yoga" | "pilates" => {
            Some("Fitness")
        }
        "clothing" | "clothes" | "retail" | "apparel" | "electronics" | "shoes" | "store" => {
            Some("Shopping")
        }
        "health care" | "healthcare" | "pharmacy" | "medical" | "doctor" | "dentist" | "dental"
        | "physio" | "clinic" => Some("Health"),
        "salon" | "barber" | "spa" | "hair" | "haircut" | "beauty" | "cosmetics" => {
            Some("Personal Care")
        }
        "flight" | "flights" | "airline" | "hotel" | "hotels" | "lodging" | "vacation"
        | "airfare" => Some("Travel"),
        "hydro" | "internet" | "phone" | "mobile" | "electricity" | "power" | "wifi"
        | "telecom" | "water" | "gas utility" => Some("Utilities"),
        "rent" | "mortgage" | "furniture" | "hardware" | "home improvement" | "condo"
        | "maintenance" => Some("Home"),
        "stream" | "streaming" | "movie" | "movies" | "games" | "gaming" | "music" | "theatre"
        | "concert" | "event" | "tickets" => Some("Entertainment"),
        "pet" | "pets" | "vet" | "veterinary" | "pet food" => Some("Pets"),
        "school" | "tuition" | "course" | "courses" | "certification" | "training"
        | "university" | "college" => Some("Education"),
        "tax" | "taxes" | "cra" | "tax payment" => Some("Taxes"),
        "wage" | "wages" | "paycheck" | "payroll" => Some("Salary"),
        "etransfer" | "wire" | "deposit" | "withdrawal" | "bank transfer" => Some("Transfer"),
        "credit card" | "cc payment" | "card payment" | "credit card bill" => {
            Some("Credit Card Payment")
        }
        "return" | "refund" | "returns" | "refunds" | "credit" | "store credit" => Some("Return"),
        "reimbursement"
        | "reimbursements"
        | "claim"
        | "claims"
        | "insurance claim"
        | "insurance refund"
        | "insurance reimbursement" => Some("Reimbursement"),
        "insurance" | "auto insurance" | "home insurance" | "life insurance" => Some("Insurance"),
        _ => STANDARD_CATEGORIES
            .iter()
            .find(|&&c| {
                let cl = c.to_lowercase();
                cl.contains(&lower) || lower.contains(&cl)
            })
            .copied(),
    }
}

pub fn default_category_rules() -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();

    // Universal Payroll / Income
    m.insert("PAYROLL".to_string(), "Salary".to_string());
    m.insert("PAYROLL DEPOSIT".to_string(), "Salary".to_string());
    m.insert("DIRECT DEPOSIT".to_string(), "Salary".to_string());
    m.insert("SALARY".to_string(), "Salary".to_string());

    // Universal Transfers & Banking operations
    m.insert("TRANSFER".to_string(), "Transfer".to_string());
    m.insert("E-TRANSFER".to_string(), "Transfer".to_string());
    m.insert("INTERAC".to_string(), "Transfer".to_string());
    m.insert("WITHDRAWAL".to_string(), "Transfer".to_string());
    m.insert("DEPOSIT".to_string(), "Transfer".to_string());
    m.insert("ABM".to_string(), "Transfer".to_string());

    // Universal Credit Card Payments & Settlements
    m.insert(
        "PAYMENT RECEIVED".to_string(),
        "Credit Card Payment".to_string(),
    );
    m.insert("PAYMENT BNS".to_string(), "Credit Card Payment".to_string());
    m.insert(
        "MB-AMERICAN EXPRESS".to_string(),
        "Credit Card Payment".to_string(),
    );
    m.insert(
        "MB-CREDIT CARD".to_string(),
        "Credit Card Payment".to_string(),
    );
    m.insert(
        "MB-MASTERCARD".to_string(),
        "Credit Card Payment".to_string(),
    );
    m.insert(
        "PC FINANCIAL".to_string(),
        "Credit Card Payment".to_string(),
    );

    // Universal Taxes & Government
    m.insert("CRA".to_string(), "Taxes".to_string());
    m.insert("REVENUE".to_string(), "Taxes".to_string());
    m.insert("TAX AMOUNT".to_string(), "Taxes".to_string());
    m.insert("TAX RETURN".to_string(), "Taxes".to_string());
    m.insert("TAX REFUND".to_string(), "Tax Refund".to_string());

    // Universal Third Party & Miscellaneous Credits
    m.insert("THIRD PARTY CREDIT".to_string(), "Other".to_string());
    m.insert("THIRD PARTY".to_string(), "Other".to_string());

    // Universal Insurance Reimbursements & Benefits
    m.insert("INSURANCE - GSCI".to_string(), "Reimbursement".to_string());
    m.insert("GSCI".to_string(), "Reimbursement".to_string());
    m.insert("REIMBURSEMENT".to_string(), "Reimbursement".to_string());
    m.insert("INSURANCE CLAIM".to_string(), "Reimbursement".to_string());
    m.insert(
        "INSURANCE REIMBURSEMENT".to_string(),
        "Reimbursement".to_string(),
    );
    m.insert("GREEN SHIELD".to_string(), "Reimbursement".to_string());
    m.insert("SUN LIFE".to_string(), "Reimbursement".to_string());
    m.insert("MANULIFE".to_string(), "Reimbursement".to_string());
    m.insert("CANADA LIFE".to_string(), "Reimbursement".to_string());
    m.insert("BLUE CROSS".to_string(), "Reimbursement".to_string());
    m.insert(
        "DESJARDINS INSURANCE".to_string(),
        "Reimbursement".to_string(),
    );

    m
}

impl Default for BudgetRules {
    fn default() -> Self {
        Self {
            category_rules: default_category_rules(),
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum BudgetRulesHelper {
    Structured {
        #[serde(default = "default_category_rules")]
        category_rules: BTreeMap<String, String>,
    },
    RulesKey {
        rules: BTreeMap<String, String>,
    },
    DirectMap(BTreeMap<String, String>),
}

impl<'de> Deserialize<'de> for BudgetRules {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let helper = BudgetRulesHelper::deserialize(deserializer)?;
        let raw = match helper {
            BudgetRulesHelper::Structured { category_rules } => category_rules,
            BudgetRulesHelper::RulesKey { rules } => rules,
            BudgetRulesHelper::DirectMap(category_rules) => category_rules,
        };
        let mut category_rules = BTreeMap::new();
        for (k, v) in raw {
            category_rules.insert(k.trim().to_uppercase(), v.trim().to_string());
        }
        Ok(BudgetRules { category_rules })
    }
}

pub fn categorize_transaction(
    desc: &str,
    is_income: bool,
    rules: &BTreeMap<String, String>,
) -> String {
    let upper = desc.to_uppercase();

    // Check dynamic rules in budget-rules.json (longest keyword match wins)
    let mut best_match: Option<(&str, &str)> = None;
    for (keyword, category) in rules {
        let kw_upper;
        let kw_ref = if keyword.bytes().all(|b| !b.is_ascii_lowercase()) {
            keyword.as_str()
        } else {
            kw_upper = keyword.to_uppercase();
            kw_upper.as_str()
        };
        if !kw_ref.is_empty() && upper.contains(kw_ref) {
            match best_match {
                None => best_match = Some((keyword.as_str(), category.as_str())),
                Some((best_kw, _)) => {
                    if kw_ref.len() > best_kw.len() {
                        best_match = Some((keyword.as_str(), category.as_str()));
                    }
                }
            }
        }
    }

    if let Some((_, category)) = best_match {
        return category.to_string();
    }

    if is_income {
        if upper.starts_with("INSURANCE -") || upper.starts_with("INSURANCE:") {
            "Reimbursement".to_string()
        } else if upper.contains("THIRD PARTY") {
            "Other".to_string()
        } else {
            "Income".to_string()
        }
    } else {
        "Uncategorized".to_string()
    }
}

pub fn is_credit_card_payment(description: &str, rules: &BTreeMap<String, String>) -> bool {
    let upper = description.trim().to_uppercase();
    if let Some(cat) = rules.get(&upper) {
        if cat == "Credit Card Payment" {
            return true;
        }
    }
    for (k, v) in rules {
        if v == "Credit Card Payment" {
            let kw_upper;
            let kw_ref = if k.bytes().all(|b| !b.is_ascii_lowercase()) {
                k.as_str()
            } else {
                kw_upper = k.to_uppercase();
                kw_upper.as_str()
            };
            if !kw_ref.is_empty() && upper.contains(kw_ref) {
                return true;
            }
        }
    }
    upper == "PAYMENT"
        || upper.starts_with("PAYMENT")
        || upper.starts_with("AUTOMATIC PAYMENT")
        || upper.starts_with("AUTOPAY")
        || upper.starts_with("ONLINE PAYMENT")
        || upper.starts_with("MOBILE PAYMENT")
        || upper.starts_with("DIRECTPAY")
        || upper.starts_with("PAYMENT BNS")
        || upper.starts_with("MB-AMERICAN EXPRESS")
        || upper.starts_with("MB-CREDIT CARD")
        || upper.starts_with("MB-MASTERCARD")
        || upper.starts_with("PC FINANCIAL")
        || upper.contains("PAYMENT THANK YOU")
        || upper.contains("PAYMENT RECEIVED")
        || upper.contains("AUTOMATIC PAYMENT")
        || upper.contains("DIRECTPAY")
}

pub fn list_category_rules(json_output: bool, markdown_output: bool) -> Result<(), String> {
    let rules_store: BudgetRules = load_or_init(RULES_STORAGE_FILE, BudgetRules::default);
    let mut db = crate::budget::db::BudgetDb::new()
        .map_err(|e| format!("Failed to initialize in-memory SQLite: {}", e))?;
    db.load_rules(&rules_store)
        .map_err(|e| format!("Failed to load rules into SQLite: {}", e))?;
    let rules = db
        .dump_rules()
        .map_err(|e| format!("Failed to dump rules from SQLite: {}", e))?
        .category_rules;

    if json_output {
        let output = serde_json::json!({
            "match_semantics": {
                "mode": "case_insensitive_substring",
                "collision_resolution": "longest_keyword_wins"
            },
            "valid_categories": STANDARD_CATEGORIES,
            "rules": rules,
        });
        println!("{}", serde_json::to_string_pretty(&output).unwrap());
        return Ok(());
    }
    if markdown_output {
        println!("# Budget Category Rules ({} active rules)\n", rules.len());
        println!("> Rules use case-insensitive substring matching where the longest keyword match takes precedence.\n");
        if rules.is_empty() {
            println!("No custom category rules configured.");
            return Ok(());
        }
        println!("| Keyword / Merchant | Assigned Category |");
        println!("|---|---|");
        for (kw, cat) in &rules {
            println!("| `{}` | {} |", kw, cat);
        }
        return Ok(());
    }
    if rules.is_empty() {
        println!("No category rules configured.");
        return Ok(());
    }
    println!("Category Rules (case-insensitive substring match, longest match wins):");
    let mut table = Table::new();
    table.set_header(vec!["Keyword / Merchant", "Assigned Category"]);
    for (kw, cat) in &rules {
        table.add_row(vec![kw, cat]);
    }
    println!("{table}");
    Ok(())
}

pub fn add_category_rule(
    keyword: &str,
    category: &str,
    json_output: bool,
    markdown_output: bool,
) -> Result<(), String> {
    let kw = keyword.trim().to_uppercase();
    let cat_input = category.trim();
    if kw.is_empty() {
        return Err("Keyword cannot be empty.".to_string());
    }
    if cat_input.is_empty() {
        return Err("Category cannot be empty.".to_string());
    }

    let matched_standard = STANDARD_CATEGORIES
        .iter()
        .find(|&&c| c.eq_ignore_ascii_case(cat_input));

    let cat = match matched_standard {
        Some(&standard_name) => standard_name.to_string(),
        None => {
            let suggestions = suggest_category(cat_input);
            let valid_list = STANDARD_CATEGORIES.join(", ");
            if let Some(sug) = suggestions {
                return Err(format!(
                    "'{}' is not a standard category. Did you mean '{}'? Valid categories: {}",
                    cat_input, sug, valid_list
                ));
            } else {
                return Err(format!(
                    "'{}' is not a standard category. Valid categories: {}",
                    cat_input, valid_list
                ));
            }
        }
    };

    let rules_store: BudgetRules = load_or_init(RULES_STORAGE_FILE, BudgetRules::default);
    let mut db = crate::budget::db::BudgetDb::new()
        .map_err(|e| format!("Failed to initialize in-memory SQLite: {}", e))?;
    db.load_rules(&rules_store)
        .map_err(|e| format!("Failed to load rules into SQLite: {}", e))?;
    db.add_category_rule(&kw, &cat)
        .map_err(|e| format!("Failed to add category rule in SQLite: {}", e))?;
    let updated_rules = db
        .dump_rules()
        .map_err(|e| format!("Failed to dump rules from SQLite: {}", e))?;

    save_data(RULES_STORAGE_FILE, &updated_rules)
        .map_err(|e| format!("Failed to save category rule: {}", e))?;

    if json_output {
        let res = serde_json::json!({
            "status": "success",
            "keyword": kw,
            "category": cat,
            "rule": {
                "keyword": kw,
                "category": cat
            },
            "total_rules": updated_rules.category_rules.len()
        });
        println!("{}", serde_json::to_string_pretty(&res).unwrap());
        return Ok(());
    }
    if markdown_output {
        println!("✓ Added category rule: `{}` ➔ `{}`", kw, cat);
        return Ok(());
    }
    println!("✓ Successfully mapped '{}' to category '{}'", kw, cat);
    Ok(())
}

pub fn remove_category_rule(
    keyword: &str,
    json_output: bool,
    markdown_output: bool,
) -> Result<(), String> {
    let kw = keyword.trim().to_uppercase();
    let rules_store: BudgetRules = load_or_init(RULES_STORAGE_FILE, BudgetRules::default);
    let mut db = crate::budget::db::BudgetDb::new()
        .map_err(|e| format!("Failed to initialize in-memory SQLite: {}", e))?;
    db.load_rules(&rules_store)
        .map_err(|e| format!("Failed to load rules into SQLite: {}", e))?;
    let removed = db
        .remove_category_rule(&kw)
        .map_err(|e| format!("Failed to remove category rule in SQLite: {}", e))?;
    if !removed {
        return Err(format!("Category rule for keyword '{}' not found.", kw));
    }
    let updated_rules = db
        .dump_rules()
        .map_err(|e| format!("Failed to dump rules from SQLite: {}", e))?;

    save_data(RULES_STORAGE_FILE, &updated_rules)
        .map_err(|e| format!("Failed to save category rules: {}", e))?;

    if json_output {
        let res = serde_json::json!({
            "status": "success",
            "removed_keyword": kw,
            "total_rules": updated_rules.category_rules.len()
        });
        println!("{}", serde_json::to_string_pretty(&res).unwrap());
        return Ok(());
    }
    if markdown_output {
        println!("✓ Removed category rule for `{}`", kw);
        return Ok(());
    }
    println!("✓ Successfully removed category rule for '{}'", kw);
    Ok(())
}
