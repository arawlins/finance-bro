pub mod holdings;
pub mod simulation;

pub use holdings::*;
pub use simulation::*;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub const INVEST_STORAGE_FILE: &str = "investing.json";
pub(crate) fn default_target_allocations() -> HashMap<String, f64> {
    let mut m = HashMap::new();
    m.insert("Macro: Growth".to_string(), 60.0);
    m.insert("US".to_string(), 23.0);
    m.insert("Canadian".to_string(), 22.0);
    m.insert("International".to_string(), 15.0);
    m.insert("Macro: Safe".to_string(), 40.0);
    m.insert("Bonds".to_string(), 21.0);
    m.insert("Preferred Shares".to_string(), 17.0);
    m.insert("Cash".to_string(), 2.0);
    m
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvestingConfig {
    #[serde(default)]
    pub holdings_overrides: HashMap<String, String>, // Symbol -> Sub-group
    #[serde(default = "default_target_allocations")]
    pub target_allocations: HashMap<String, f64>,
    #[serde(default)]
    pub actual_allocations: BTreeMap<String, HashMap<String, f64>>, // Date (YYYY-MM-DD) -> Category/Group -> CAD Value
    #[serde(default)]
    pub last_portfolio_value_cad: Option<f64>,
    #[serde(default)]
    pub last_holdings_date: Option<String>,
}

impl Default for InvestingConfig {
    fn default() -> Self {
        Self {
            holdings_overrides: HashMap::new(),
            target_allocations: default_target_allocations(),
            actual_allocations: BTreeMap::new(),
            last_portfolio_value_cad: None,
            last_holdings_date: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MacroCategory {
    Safe,
    Growth,
    Unclassified,
}

impl MacroCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            MacroCategory::Safe => "Safe",
            MacroCategory::Growth => "Growth",
            MacroCategory::Unclassified => "Unclassified",
        }
    }
}

impl std::fmt::Display for MacroCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

pub fn get_subgroup_macro_category(subgroup: &str) -> MacroCategory {
    match subgroup {
        "Cash" | "Bonds" | "Preferred Shares" => MacroCategory::Safe,
        "International" | "US" | "Canadian" => MacroCategory::Growth,
        "Other Equities" | "Unclassified (Other Equities)" => MacroCategory::Unclassified,
        _ => MacroCategory::Growth,
    }
}

pub fn get_subgroup_macro(subgroup: &str) -> &'static str {
    get_subgroup_macro_category(subgroup).as_str()
}

pub fn init_investing_config_on_startup() {
    let dir = crate::storage::get_user_db_dir();
    let file_path = dir.join(INVEST_STORAGE_FILE);
    if !file_path.exists() {
        let default_val = InvestingConfig::default();
        let _ = crate::storage::save_data(INVEST_STORAGE_FILE, &default_val);
    } else if let Ok(content) = std::fs::read_to_string(&file_path) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&content) {
            if let Some(map) = value.as_object() {
                if !map.contains_key("target_allocations") {
                    if let Ok(config) = serde_json::from_str::<InvestingConfig>(&content) {
                        let _ = crate::storage::save_data(INVEST_STORAGE_FILE, &config);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init_investing_config_on_startup() {
        let mut dir = std::env::temp_dir();
        let unique_id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        dir.push(format!("finance_bro_invest_unit_init_{}", unique_id));
        let _ = std::fs::create_dir_all(&dir);
        crate::storage::set_test_db_dir(Some(dir.clone()));

        // Case 1: File does not exist
        init_investing_config_on_startup();
        let file_path = dir.join(INVEST_STORAGE_FILE);
        assert!(file_path.exists());
        let content = std::fs::read_to_string(&file_path).unwrap();
        let config: InvestingConfig = serde_json::from_str(&content).unwrap();
        assert!(!config.target_allocations.is_empty());
        assert_eq!(
            *config.target_allocations.get("Macro: Growth").unwrap(),
            60.0
        );

        // Case 2: File exists but lacks target_allocations
        // Reset file to only have holdings_overrides
        let custom_override = serde_json::json!({
            "holdings_overrides": {
                "VFV": "US"
            }
        });
        std::fs::write(
            &file_path,
            serde_json::to_string_pretty(&custom_override).unwrap(),
        )
        .unwrap();

        // Run init
        init_investing_config_on_startup();
        let content2 = std::fs::read_to_string(&file_path).unwrap();
        let config2: InvestingConfig = serde_json::from_str(&content2).unwrap();
        assert_eq!(config2.holdings_overrides.get("VFV").unwrap(), "US");
        assert_eq!(
            *config2.target_allocations.get("Macro: Growth").unwrap(),
            60.0
        );

        // Case 3: File has custom target_allocations, should not overwrite them
        let custom_config = serde_json::json!({
            "holdings_overrides": {
                "VFV": "US"
            },
            "target_allocations": {
                "Macro: Growth": 80.0,
                "Macro: Safe": 20.0
            }
        });
        std::fs::write(
            &file_path,
            serde_json::to_string_pretty(&custom_config).unwrap(),
        )
        .unwrap();

        init_investing_config_on_startup();
        let content3 = std::fs::read_to_string(&file_path).unwrap();
        let config3: InvestingConfig = serde_json::from_str(&content3).unwrap();
        assert_eq!(config3.holdings_overrides.get("VFV").unwrap(), "US");
        assert_eq!(
            *config3.target_allocations.get("Macro: Growth").unwrap(),
            80.0
        );
        assert_eq!(config3.target_allocations.get("US"), None); // It was custom, so we didn't add the defaults.

        let _ = std::fs::remove_dir_all(dir);
        crate::storage::set_test_db_dir(None);
    }
}
