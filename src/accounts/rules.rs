use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdvisorProfile {
    pub income: f64,
    pub age: u32,
    pub has_home_goal: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recommendation {
    pub priority_list: Vec<String>,
    pub rationale: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountStatusDetail {
    pub account: String,
    pub total_room: f64,
    pub contributed: f64,
    pub remaining_room: f64,
    pub is_maxed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthlyAllocationItem {
    pub account: String,
    pub monthly_amount: f64,
    pub annual_target: f64,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextRecommendation {
    pub country: String,
    pub age: u32,
    pub age_source: String,
    pub income: f64,
    pub income_source: String,
    pub has_home_goal: bool,
    pub monthly_savings_surplus: Option<f64>,
    pub priority_list: Vec<String>,
    pub account_statuses: Vec<AccountStatusDetail>,
    pub monthly_allocations: Vec<MonthlyAllocationItem>,
    pub rationale: String,
    pub disclaimer: String,
}

// Extensible jurisdiction interface
pub trait TaxEngine {
    #[allow(dead_code)]
    fn country_code(&self) -> &'static str;
    fn recommend(&self, profile: &AdvisorProfile) -> Recommendation;
}

// ----------------------------------------------------
// Canadian Tax Advisor Engine
// ----------------------------------------------------
pub struct CanadianTaxEngine;

impl TaxEngine for CanadianTaxEngine {
    fn country_code(&self) -> &'static str {
        "CA"
    }

    fn recommend(&self, profile: &AdvisorProfile) -> Recommendation {
        if profile.age < 18 {
            return Recommendation {
                priority_list: vec![],
                rationale: "Canadian registered accounts (TFSA, FHSA) legally require you to be 18 or older. \
                            We recommend opening a standard high-interest savings account, or working with a parent/guardian \
                            to look into a Registered Education Savings Plan (RESP) until you turn 18.".to_string(),
            };
        }

        let is_high_income = profile.income >= 100_000.0;

        let (priority_list, rationale) = if profile.has_home_goal {
            if is_high_income {
                (
                    vec!["FHSA".to_string(), "RRSP".to_string(), "TFSA".to_string()],
                    format!(
                        "Priority 1: **FHSA**. Since your income is ${:.0} (high bracket) and you have a home ownership goal, \
                         the FHSA is the absolute best vehicle: it gives you an immediate tax deduction *and* tax-free withdrawal.\n\
                         Priority 2: **RRSP**. Once your FHSA is maxed, utilize the RRSP to further lower your high tax bill.\n\
                         Priority 3: **TFSA**. Use this to shelter any remaining investment capital from taxes.",
                        profile.income
                    )
                )
            } else {
                (
                    vec!["FHSA".to_string(), "TFSA".to_string(), "RRSP".to_string()],
                    format!(
                        "Priority 1: **FHSA**. Since you want to buy a home, the FHSA is the gold standard.\n\
                         Priority 2: **TFSA**. Since your income is ${:.0} (under $100k), you receive lower tax benefits from RRSP deductions today. \
                         Locking in tax-free growth in your TFSA is highly premium.\n\
                         Priority 3: **RRSP**. Postpone or prioritize this last until your income pushes into higher tax brackets.",
                        profile.income
                    )
                )
            }
        } else if is_high_income {
            (
                vec!["RRSP".to_string(), "TFSA".to_string()],
                format!(
                    "Priority 1: **RRSP**. With an income of ${:.0}, your marginal tax rate is high. \
                     Contributions to your RRSP will trigger a substantial tax refund today.\n\
                     Priority 2: **TFSA**. Max this out to protect your secondary long-term wealth from capital gains taxes.",
                    profile.income
                )
            )
        } else {
            (
                vec!["TFSA".to_string(), "RRSP".to_string()],
                format!(
                    "Priority 1: **TFSA**. With a modest income of ${:.0}, tax deductions from an RRSP are less valuable today. \
                     Maxing out your TFSA gives you total flexibility, tax-free growth, and tax-free withdrawals at any time.\n\
                     Priority 2: **RRSP**. Postpone or utilize this secondary for retirement savings once your TFSA has been fully maxed.",
                    profile.income
                )
            )
        };

        Recommendation {
            priority_list,
            rationale,
        }
    }
}

// ----------------------------------------------------
// Extensible US Tax Advisor Engine
// ----------------------------------------------------
pub struct USTaxEngine;

impl TaxEngine for USTaxEngine {
    fn country_code(&self) -> &'static str {
        "US"
    }

    fn recommend(&self, profile: &AdvisorProfile) -> Recommendation {
        let is_high_income = profile.income >= 100_000.0;

        let (priority_list, rationale) = if is_high_income {
            (
                vec!["HSA".to_string(), "Traditional IRA".to_string(), "Roth IRA".to_string()],
                format!(
                    "US Priority 1: **HSA**. Max this out to capture the triple-tax advantage.\n\
                     US Priority 2: **Traditional IRA**. Since your income is ${:.0} (high bracket), prioritize pre-tax deductions to lower taxable income.\n\
                     US Priority 3: **Roth IRA**. Utilize back-door options or direct contributions for tax-free retirement growth.",
                    profile.income
                )
            )
        } else {
            (
                vec!["HSA".to_string(), "Roth IRA".to_string(), "Traditional IRA".to_string()],
                format!(
                    "US Priority 1: **HSA**. Always lock in the triple tax-advantage.\n\
                     US Priority 2: **Roth IRA**. At an income of ${:.0}, post-tax contributions are best as your current bracket is low.\n\
                     US Priority 3: **Traditional IRA**. Keep this as a secondary vehicle.",
                    profile.income
                )
            )
        };

        Recommendation {
            priority_list,
            rationale,
        }
    }
}

// ----------------------------------------------------
// Dispatcher Factory
// ----------------------------------------------------
pub fn get_tax_engine(country_code: &str) -> Box<dyn TaxEngine> {
    match country_code.to_uppercase().as_str() {
        "US" => Box::new(USTaxEngine),
        _ => Box::new(CanadianTaxEngine), // Default to Canadian rules
    }
}

// ----------------------------------------------------
// Accounts Storage Model
// ----------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AccountsProfile {
    pub contributions_so_far: Option<f64>,
    pub rrsp_room_current_year: Option<f64>,
    pub rrsp_contributions_so_far: Option<f64>,
    #[serde(default)]
    pub fhsa_contributions_so_far: Option<f64>,
    #[serde(default)]
    pub fhsa_opened_year: Option<i32>,
    #[serde(default)]
    pub province: Option<String>,
    /// TFSA withdrawals restore room only in the following calendar year.
    #[serde(default)]
    pub tfsa_withdrawals_by_year: BTreeMap<i32, f64>,
    /// Withdrawals do not restore RRSP room, but retaining the total makes the
    /// command history less misleading than decrementing contributions.
    #[serde(default)]
    pub rrsp_withdrawals_so_far: f64,
    #[serde(default)]
    pub fhsa_withdrawals_so_far: f64,
}

pub fn tfsa_restored_room(profile: &AccountsProfile, current_year: i32) -> f64 {
    profile
        .tfsa_withdrawals_by_year
        .iter()
        .filter(|(year, _)| **year < current_year)
        .map(|(_, amount)| *amount)
        .sum()
}

pub fn tfsa_remaining_room(profile: &AccountsProfile, total_room: f64, current_year: i32) -> f64 {
    total_room + tfsa_restored_room(profile, current_year)
        - profile.contributions_so_far.unwrap_or(0.0)
}

pub fn get_annual_tfsa_limit(year: i32) -> f64 {
    match year {
        y if y < 2009 => 0.0,
        2009..=2012 => 5000.0,
        2013..=2014 => 5500.0,
        2015 => 10000.0,
        2016..=2018 => 5500.0,
        2019..=2022 => 6000.0,
        2023 => 6500.0,
        2024..=2026 => 7000.0,
        _ => 7000.0, // Default to $7000 for years after 2026
    }
}

pub fn calculate_total_tfsa_room(birth_year: i32, current_year: i32) -> f64 {
    let start_year = std::cmp::max(2009, birth_year + 18);
    let mut total = 0.0;
    for y in start_year..=current_year {
        total += get_annual_tfsa_limit(y);
    }
    total
}

pub fn calculate_total_fhsa_room(opened_year: i32, current_year: i32) -> f64 {
    let start_year = std::cmp::max(2023, opened_year);
    if start_year > current_year {
        return 0.0;
    }
    let years = (current_year - start_year + 1) as f64;
    let room = years * 8000.0;
    room.min(40000.0)
}

pub fn estimate_rrsp_room_from_income(earned_income: f64, year: i32) -> f64 {
    let max_cap = match year {
        y if y <= 2023 => 30780.0,
        2024 => 31560.0,
        2025 => 32490.0,
        2026 => 33810.0,
        _ => 33810.0,
    };
    let earned_room = earned_income * 0.18;
    earned_room.min(max_cap)
}
