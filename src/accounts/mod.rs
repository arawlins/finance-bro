pub mod reporting;
pub mod rules;

pub use reporting::*;
pub use rules::*;

use chrono::Datelike;
use comfy_table::Table;
use std::io::{self, Write};

pub const ACCOUNTS_STORAGE_FILE: &str = "accounts.json";

fn prompt_input(prompt: &str, default: Option<&str>) -> Result<String, String> {
    if let Some(def) = default {
        print!("{} (default: {}): ", prompt, def);
    } else {
        print!("{}: ", prompt);
    }
    io::stdout().flush().map_err(|e| e.to_string())?;

    let mut input = String::new();
    let bytes_read = io::stdin()
        .read_line(&mut input)
        .map_err(|e| e.to_string())?;
    if bytes_read == 0 {
        return Err("Unexpected EOF while reading input.".to_string());
    }
    let input = input.trim().to_string();

    if input.is_empty() {
        if let Some(def) = default {
            return Ok(def.to_string());
        }
    }
    Ok(input)
}

fn render_tfsa_status(
    birth_year: i32,
    total_room: f64,
    contributions: f64,
    remaining_room: f64,
    json_output: bool,
    markdown_output: bool,
) -> Result<(), String> {
    if json_output {
        let res = serde_json::json!({
            "birth_year": birth_year,
            "total_room": total_room,
            "contributions_so_far": contributions,
            "remaining_room": remaining_room
        });
        println!("{}", serde_json::to_string_pretty(&res).unwrap());
        return Ok(());
    }
    if markdown_output {
        println!("# TFSA Contribution Room Summary");
        println!("\n- **Birth Year:** {}", birth_year);
        println!("- **Total TFSA Contribution Room:** ${:.2}", total_room);
        println!("- **Total Contributed So Far:** ${:.2}", contributions);
        println!(
            "- **Remaining TFSA Contribution Room:** ${:.2}",
            remaining_room
        );
        println!("\n> [!NOTE]\n> TFSA withdrawal room is officially added back in the following calendar year.");
        return Ok(());
    }
    Ok(())
}

fn render_fhsa_status(
    opened_year: i32,
    total_room: f64,
    contributions: f64,
    remaining_room: f64,
    json_output: bool,
    markdown_output: bool,
) -> Result<(), String> {
    if json_output {
        let res = serde_json::json!({
            "opened_year": opened_year,
            "total_room": total_room,
            "contributions_so_far": contributions,
            "remaining_room": remaining_room,
            "lifetime_cap": 40000.0
        });
        println!("{}", serde_json::to_string_pretty(&res).unwrap());
        return Ok(());
    }
    if markdown_output {
        println!("# FHSA Contribution Room Summary");
        println!("\n- **Account Opened Year:** {}", opened_year);
        println!("- **Total Accumulated FHSA Room:** ${:.2}", total_room);
        println!("- **Total Contributed So Far:** ${:.2}", contributions);
        println!("- **Remaining FHSA Room:** ${:.2}", remaining_room);
        println!("- **Lifetime Contribution Cap:** $40,000.00");
        return Ok(());
    }
    Ok(())
}

fn render_rrsp_status(
    room: f64,
    contributions: f64,
    remaining_room: f64,
    json_output: bool,
    markdown_output: bool,
) -> Result<(), String> {
    if json_output {
        let res = serde_json::json!({
            "rrsp_room_current_year": room,
            "rrsp_contributions_so_far": contributions,
            "remaining_room": remaining_room
        });
        println!("{}", serde_json::to_string_pretty(&res).unwrap());
        return Ok(());
    }
    if markdown_output {
        println!("# RRSP Contribution Room Summary");
        println!("\n- **RRSP Room for Current Year:** ${:.2}", room);
        println!("- **Total Contributed So Far:** ${:.2}", contributions);
        println!(
            "- **Remaining RRSP Contribution Room:** ${:.2}",
            remaining_room
        );
        println!("\n> [!NOTE]\n> RRSP contribution room is lost permanently upon withdrawal and is not recovered.");
        return Ok(());
    }
    Ok(())
}

// ----------------------------------------------------
// TFSA Command Handler
// ----------------------------------------------------
pub fn run_tfsa(
    add_amount: Option<f64>,
    withdraw_amount: Option<f64>,
    contributions_amount: Option<f64>,
    json_output: bool,
    markdown_output: bool,
) -> Result<(), String> {
    let current_year = chrono::Local::now().year();
    let registry = crate::profile::load_registry();
    let active_user = registry.active_user.clone();
    let user_profile = registry.profiles.get(&active_user).ok_or_else(|| {
        "User profile not initialized. Please run finance-bro interactively first to set up your profile.".to_string()
    })?;
    let birth_year = user_profile.birth_year;

    let mut profile: AccountsProfile =
        crate::storage::load_or_init(ACCOUNTS_STORAGE_FILE, AccountsProfile::default);

    if let Some(amt) = contributions_amount {
        if amt < 0.0 {
            return Err("Error: Contributions must be a non-negative number.".to_string());
        }
        let total_room = calculate_total_tfsa_room(birth_year, current_year);
        if amt > total_room + tfsa_restored_room(&profile, current_year) {
            return Err("Error: Contributions exceed calculated TFSA room.".to_string());
        }
        profile.contributions_so_far = Some(amt);
        crate::storage::save_data(ACCOUNTS_STORAGE_FILE, &profile)
            .map_err(|e| format!("Failed to save profile: {}", e))?;
    }

    if let Some(amt) = withdraw_amount {
        if amt < 0.0 {
            return Err("Error: Cannot withdraw a negative amount.".to_string());
        }
        let existing = profile.contributions_so_far.unwrap_or(0.0);
        let withdrawn: f64 = profile.tfsa_withdrawals_by_year.values().sum();
        if withdrawn + amt > existing {
            return Err(format!(
                "Error: Cannot withdraw ${:.2} because total contributions so far are only ${:.2}.",
                amt, existing
            ));
        }
        *profile
            .tfsa_withdrawals_by_year
            .entry(current_year)
            .or_insert(0.0) += amt;
        crate::storage::save_data(ACCOUNTS_STORAGE_FILE, &profile)
            .map_err(|e| format!("Failed to save profile: {}", e))?;

        let total_room = calculate_total_tfsa_room(birth_year, current_year);
        let remaining_room = tfsa_remaining_room(&profile, total_room, current_year);

        if json_output || markdown_output {
            return render_tfsa_status(
                birth_year,
                total_room,
                existing,
                remaining_room,
                json_output,
                markdown_output,
            );
        }

        println!(
            "✓ Recorded TFSA withdrawal of ${:.2}. Total contributions remain ${:.2}; room is restored next calendar year. Remaining room: ${:.2}",
            amt, existing, remaining_room
        );
        println!("⚠️ Note: TFSA withdrawal room is officially added back in the following calendar year.");
        return Ok(());
    }

    if let Some(amt) = add_amount {
        if amt < 0.0 {
            return Err("Error: Cannot add a negative contribution amount.".to_string());
        }
        let existing = profile.contributions_so_far.unwrap_or(0.0);
        let new_total = existing + amt;
        let total_room = calculate_total_tfsa_room(birth_year, current_year);
        if amt > tfsa_remaining_room(&profile, total_room, current_year) {
            return Err("Error: Contribution exceeds calculated TFSA room.".to_string());
        }
        profile.contributions_so_far = Some(new_total);
        crate::storage::save_data(ACCOUNTS_STORAGE_FILE, &profile)
            .map_err(|e| format!("Failed to save profile: {}", e))?;

        let remaining_room = tfsa_remaining_room(&profile, total_room, current_year);

        if json_output || markdown_output {
            return render_tfsa_status(
                birth_year,
                total_room,
                new_total,
                remaining_room,
                json_output,
                markdown_output,
            );
        }

        println!(
            "✓ Added ${:.2} to TFSA contributions. New total contributions: ${:.2}. Remaining room: ${:.2}",
            amt, new_total, remaining_room
        );
        return Ok(());
    }

    if let Some(amt) = contributions_amount {
        let total_room = calculate_total_tfsa_room(birth_year, current_year);
        let remaining_room = tfsa_remaining_room(&profile, total_room, current_year);

        if json_output || markdown_output {
            return render_tfsa_status(
                birth_year,
                total_room,
                amt,
                remaining_room,
                json_output,
                markdown_output,
            );
        }

        println!(
            "✓ Contributions saved. Your remaining TFSA contribution room is: ${:.2}",
            remaining_room
        );
        return Ok(());
    }

    let total_room = calculate_total_tfsa_room(birth_year, current_year);

    if json_output || markdown_output {
        let contributions = profile.contributions_so_far.ok_or_else(|| {
            "Account profile not initialized. Please run 'accounts tfsa' interactively first."
                .to_string()
        })?;
        let remaining_room = tfsa_remaining_room(&profile, total_room, current_year);

        return render_tfsa_status(
            birth_year,
            total_room,
            contributions,
            remaining_room,
            json_output,
            markdown_output,
        );
    }

    // Interactive Mode
    println!("Your total TFSA contribution room is: ${:.2}", total_room);

    let contributions_so_far: f64 = loop {
        let default_str = profile.contributions_so_far.map(|c| format!("{:.2}", c));
        let input = prompt_input(
            "Enter your total TFSA contributions so far",
            default_str.as_deref(),
        )?;
        match input.parse::<f64>() {
            Ok(amt) => {
                if amt >= 0.0 {
                    break amt;
                } else {
                    println!("Error: Contributions must be a non-negative number.");
                }
            }
            Err(_) => {
                println!("Error: Please enter a valid number for contributions.");
            }
        }
    };

    profile.contributions_so_far = Some(contributions_so_far);
    crate::storage::save_data(ACCOUNTS_STORAGE_FILE, &profile)
        .map_err(|e| format!("Failed to save profile: {}", e))?;

    let remaining_room = tfsa_remaining_room(&profile, total_room, current_year);
    println!(
        "✓ Contributions saved. Your remaining TFSA contribution room is: ${:.2}",
        remaining_room
    );

    Ok(())
}

// ----------------------------------------------------
// FHSA Command Handler
// ----------------------------------------------------
pub fn run_fhsa(
    add_amount: Option<f64>,
    withdraw_amount: Option<f64>,
    contributions_amount: Option<f64>,
    opened_year_arg: Option<i32>,
    json_output: bool,
    markdown_output: bool,
) -> Result<(), String> {
    let current_year = chrono::Local::now().year();
    let registry = crate::profile::load_registry();
    let active_user = registry.active_user.clone();
    let user_profile = registry.profiles.get(&active_user).ok_or_else(|| {
        "User profile not initialized. Please run finance-bro interactively first to set up your profile.".to_string()
    })?;
    let birth_year = user_profile.birth_year;
    let min_allowed_year = std::cmp::max(2023, birth_year + 18);

    let mut profile: AccountsProfile =
        crate::storage::load_or_init(ACCOUNTS_STORAGE_FILE, AccountsProfile::default);

    if let Some(yr) = opened_year_arg {
        if yr < min_allowed_year || yr > current_year {
            return Err(format!(
                "Error: FHSA opened year must be between {} and {}.",
                min_allowed_year, current_year
            ));
        }
        profile.fhsa_opened_year = Some(yr);
        crate::storage::save_data(ACCOUNTS_STORAGE_FILE, &profile)
            .map_err(|e| format!("Failed to save profile: {}", e))?;
    }

    let opened_year = profile.fhsa_opened_year.unwrap_or(min_allowed_year);
    let total_room = calculate_total_fhsa_room(opened_year, current_year);

    if let Some(amt) = contributions_amount {
        if amt < 0.0 {
            return Err("Error: Contributions must be a non-negative number.".to_string());
        }
        if amt > 40000.0 {
            return Err("Error: Lifetime FHSA contributions cannot exceed $40,000.00.".to_string());
        }
        if amt > total_room {
            return Err("Error: Contributions exceed accumulated FHSA room.".to_string());
        }
        profile.fhsa_contributions_so_far = Some(amt);
        crate::storage::save_data(ACCOUNTS_STORAGE_FILE, &profile)
            .map_err(|e| format!("Failed to save profile: {}", e))?;
    }

    if let Some(amt) = withdraw_amount {
        if amt < 0.0 {
            return Err("Error: Cannot withdraw a negative amount.".to_string());
        }
        let existing = profile.fhsa_contributions_so_far.unwrap_or(0.0);
        if profile.fhsa_withdrawals_so_far + amt > existing {
            return Err(format!(
                "Error: Cannot withdraw ${:.2} because total FHSA contributions so far are only ${:.2}.",
                amt, existing
            ));
        }
        profile.fhsa_withdrawals_so_far += amt;
        crate::storage::save_data(ACCOUNTS_STORAGE_FILE, &profile)
            .map_err(|e| format!("Failed to save profile: {}", e))?;

        let remaining_room = (total_room - existing).max(0.0);

        if json_output || markdown_output {
            return render_fhsa_status(
                opened_year,
                total_room,
                existing,
                remaining_room,
                json_output,
                markdown_output,
            );
        }

        println!(
            "✓ Recorded FHSA withdrawal of ${:.2}. Lifetime contributions remain ${:.2}; withdrawal does not restore room. Remaining room: ${:.2}",
            amt, existing, remaining_room
        );
        return Ok(());
    }

    if let Some(amt) = add_amount {
        if amt < 0.0 {
            return Err("Error: Cannot add a negative contribution amount.".to_string());
        }
        let existing = profile.fhsa_contributions_so_far.unwrap_or(0.0);
        let new_total = existing + amt;
        if new_total > 40000.0 {
            return Err(format!(
                "Error: Total FHSA contributions cannot exceed the $40,000 lifetime cap (attempted: ${:.2}).",
                new_total
            ));
        }
        if new_total > total_room {
            return Err("Error: Contribution exceeds accumulated FHSA room.".to_string());
        }
        profile.fhsa_contributions_so_far = Some(new_total);
        crate::storage::save_data(ACCOUNTS_STORAGE_FILE, &profile)
            .map_err(|e| format!("Failed to save profile: {}", e))?;

        let remaining_room = (total_room - new_total).max(0.0);

        if json_output || markdown_output {
            return render_fhsa_status(
                opened_year,
                total_room,
                new_total,
                remaining_room,
                json_output,
                markdown_output,
            );
        }

        println!(
            "✓ Added ${:.2} to FHSA contributions. New total contributions: ${:.2}. Remaining room: ${:.2}",
            amt, new_total, remaining_room
        );
        return Ok(());
    }

    if let Some(amt) = contributions_amount {
        let remaining_room = (total_room - amt).max(0.0);

        if json_output || markdown_output {
            return render_fhsa_status(
                opened_year,
                total_room,
                amt,
                remaining_room,
                json_output,
                markdown_output,
            );
        }

        println!(
            "✓ FHSA contributions saved. Your remaining FHSA contribution room is: ${:.2}",
            remaining_room
        );
        return Ok(());
    }

    if json_output || markdown_output {
        let contributions = profile.fhsa_contributions_so_far.ok_or_else(|| {
            "Account profile not initialized. Please run 'accounts fhsa' interactively or pass --contributions."
                .to_string()
        })?;
        let remaining_room = (total_room - contributions).max(0.0);

        return render_fhsa_status(
            opened_year,
            total_room,
            contributions,
            remaining_room,
            json_output,
            markdown_output,
        );
    }

    // Interactive Mode
    println!(
        "Your accumulated FHSA contribution room is: ${:.2}",
        total_room
    );

    let contributions_so_far: f64 = loop {
        let default_str = profile
            .fhsa_contributions_so_far
            .map(|c| format!("{:.2}", c));
        let input = prompt_input(
            "Enter your total FHSA contributions so far",
            default_str.as_deref(),
        )?;
        match input.parse::<f64>() {
            Ok(amt) => {
                if amt < 0.0 {
                    println!("Error: Contributions must be a non-negative number.");
                } else if amt > 40000.0 {
                    println!("Error: Lifetime FHSA contributions cannot exceed $40,000.00.");
                } else {
                    break amt;
                }
            }
            Err(_) => {
                println!("Error: Please enter a valid number for contributions.");
            }
        }
    };

    profile.fhsa_contributions_so_far = Some(contributions_so_far);
    crate::storage::save_data(ACCOUNTS_STORAGE_FILE, &profile)
        .map_err(|e| format!("Failed to save profile: {}", e))?;

    let remaining_room = (total_room - contributions_so_far).max(0.0);
    println!(
        "✓ FHSA contributions saved. Your remaining FHSA room is: ${:.2}",
        remaining_room
    );

    Ok(())
}

// ----------------------------------------------------
// RRSP Command Handler
// ----------------------------------------------------
pub fn run_rrsp(
    add_amount: Option<f64>,
    withdraw_amount: Option<f64>,
    room_amount: Option<f64>,
    contributions_amount: Option<f64>,
    json_output: bool,
    markdown_output: bool,
) -> Result<(), String> {
    let mut profile: AccountsProfile =
        crate::storage::load_or_init(ACCOUNTS_STORAGE_FILE, AccountsProfile::default);

    let current_year = chrono::Local::now().year();

    if let Some(rm) = room_amount {
        if rm < 0.0 {
            return Err("Error: Contribution room must be a non-negative number.".to_string());
        }
        profile.rrsp_room_current_year = Some(rm);
    } else if profile.rrsp_room_current_year.is_none() {
        if let Some(est_inc) = crate::budget::get_estimated_annual_income() {
            let auto_room = estimate_rrsp_room_from_income(est_inc, current_year);
            profile.rrsp_room_current_year = Some(auto_room);
        }
    }

    if let Some(amt) = contributions_amount {
        if amt < 0.0 {
            return Err("Error: Contributions must be a non-negative number.".to_string());
        }
        profile.rrsp_contributions_so_far = Some(amt);
    }
    if room_amount.is_some() || contributions_amount.is_some() {
        crate::storage::save_data(ACCOUNTS_STORAGE_FILE, &profile)
            .map_err(|e| format!("Failed to save profile: {}", e))?;
    }

    if let Some(amt) = withdraw_amount {
        if amt < 0.0 {
            return Err("Error: Cannot withdraw a negative amount.".to_string());
        }
        let room = profile.rrsp_room_current_year.ok_or_else(|| {
            "Account profile not initialized. Please run 'accounts rrsp' interactively first."
                .to_string()
        })?;
        let existing = profile.rrsp_contributions_so_far.unwrap_or(0.0);
        if profile.rrsp_withdrawals_so_far + amt > existing {
            return Err(format!(
                "Error: Cannot withdraw ${:.2} because total contributions so far are only ${:.2}.",
                amt, existing
            ));
        }
        profile.rrsp_withdrawals_so_far += amt;
        crate::storage::save_data(ACCOUNTS_STORAGE_FILE, &profile)
            .map_err(|e| format!("Failed to save profile: {}", e))?;

        let remaining_room = room - existing;

        if json_output || markdown_output {
            return render_rrsp_status(
                room,
                existing,
                remaining_room,
                json_output,
                markdown_output,
            );
        }

        println!(
            "✓ Recorded RRSP withdrawal of ${:.2}. Total contributions remain ${:.2}. Remaining room: ${:.2}",
            amt, existing, remaining_room
        );
        println!("⚠️ Note: RRSP contribution room is lost permanently upon withdrawal and is not recovered.");
        return Ok(());
    }

    if let Some(amt) = add_amount {
        if amt < 0.0 {
            return Err("Error: Cannot add a negative contribution amount.".to_string());
        }
        let room = profile.rrsp_room_current_year.ok_or_else(|| {
            "Account profile not initialized. Please run 'accounts rrsp' interactively first."
                .to_string()
        })?;
        let existing = profile.rrsp_contributions_so_far.unwrap_or(0.0);
        let new_total = existing + amt;
        if new_total > room {
            return Err("Error: Contribution exceeds RRSP room.".to_string());
        }
        profile.rrsp_contributions_so_far = Some(new_total);
        crate::storage::save_data(ACCOUNTS_STORAGE_FILE, &profile)
            .map_err(|e| format!("Failed to save profile: {}", e))?;

        let remaining_room = room - new_total;

        if json_output || markdown_output {
            return render_rrsp_status(
                room,
                new_total,
                remaining_room,
                json_output,
                markdown_output,
            );
        }

        println!(
            "✓ Added ${:.2} to RRSP contributions. New total contributions: ${:.2}. Remaining room: ${:.2}",
            amt, new_total, remaining_room
        );
        return Ok(());
    }

    if (room_amount.is_some() || contributions_amount.is_some())
        && add_amount.is_none()
        && withdraw_amount.is_none()
    {
        let room = profile.rrsp_room_current_year.unwrap_or(0.0);
        let contributions = profile.rrsp_contributions_so_far.unwrap_or(0.0);
        let remaining_room = room - contributions;

        if json_output || markdown_output {
            return render_rrsp_status(
                room,
                contributions,
                remaining_room,
                json_output,
                markdown_output,
            );
        }

        println!(
            "✓ RRSP profile updated. Remaining RRSP contribution room: ${:.2}",
            remaining_room
        );
        return Ok(());
    }

    if json_output || markdown_output {
        let room = profile.rrsp_room_current_year.ok_or_else(|| {
            "Account profile not initialized. Please run 'accounts rrsp' interactively first."
                .to_string()
        })?;
        let contributions = profile.rrsp_contributions_so_far.ok_or_else(|| {
            "Account profile not initialized. Please run 'accounts rrsp' interactively first."
                .to_string()
        })?;
        let remaining_room = room - contributions;

        return render_rrsp_status(
            room,
            contributions,
            remaining_room,
            json_output,
            markdown_output,
        );
    }

    // Interactive Mode
    let rrsp_room_current_year: f64 = loop {
        let default_str = profile.rrsp_room_current_year.map(|r| format!("{:.2}", r));
        let input = prompt_input(
            "Enter your RRSP contribution room for the current year",
            default_str.as_deref(),
        )?;
        match input.parse::<f64>() {
            Ok(room) => {
                if room >= 0.0 {
                    break room;
                } else {
                    println!("Error: Contribution room must be a non-negative number.");
                }
            }
            Err(_) => {
                println!("Error: Please enter a valid number for RRSP contribution room.");
            }
        }
    };

    profile.rrsp_room_current_year = Some(rrsp_room_current_year);
    crate::storage::save_data(ACCOUNTS_STORAGE_FILE, &profile)
        .map_err(|e| format!("Failed to save profile: {}", e))?;

    println!("✓ RRSP contribution room saved.");

    let rrsp_contributions_so_far: f64 = loop {
        let default_str = profile
            .rrsp_contributions_so_far
            .map(|c| format!("{:.2}", c));
        let input = prompt_input(
            "Enter your RRSP contributions made so far this year",
            default_str.as_deref(),
        )?;
        match input.parse::<f64>() {
            Ok(amt) => {
                if amt >= 0.0 {
                    break amt;
                } else {
                    println!("Error: Contributions must be a non-negative number.");
                }
            }
            Err(_) => {
                println!("Error: Please enter a valid number for contributions.");
            }
        }
    };

    profile.rrsp_contributions_so_far = Some(rrsp_contributions_so_far);
    crate::storage::save_data(ACCOUNTS_STORAGE_FILE, &profile)
        .map_err(|e| format!("Failed to save profile: {}", e))?;

    let remaining_room = rrsp_room_current_year - rrsp_contributions_so_far;
    println!(
        "✓ Contributions saved. Your remaining RRSP contribution room is: ${:.2}",
        remaining_room
    );

    Ok(())
}

// ----------------------------------------------------
// Context-Aware Accounts Recommendation
// ----------------------------------------------------
pub fn run_recommend(
    cli_income: Option<f64>,
    cli_age: Option<u32>,
    home_goal: bool,
    country: Option<String>,
    json_output: bool,
    markdown_output: bool,
) -> Result<(), String> {
    let current_year = chrono::Local::now().year();
    let registry = crate::profile::load_registry();
    let active_user = registry.active_user.clone();
    let user_profile = registry.profiles.get(&active_user);

    let (age, age_source) = if let Some(a) = cli_age {
        if a > 120 {
            return Err("Age must be between 0 and 120.".to_string());
        }
        (a, "manual argument".to_string())
    } else if let Some(u) = user_profile {
        let a = (current_year - u.birth_year).max(0) as u32;
        (
            a,
            format!("inferred from profile birth year {}", u.birth_year),
        )
    } else {
        return Err(
            "Missing age. Specify --age <number> or set your profile birth year via -b <year>."
                .to_string(),
        );
    };

    let (income, income_source) = if let Some(inc) = cli_income {
        if inc < 0.0 {
            return Err("Income must be positive.".to_string());
        }
        (inc, "manual argument".to_string())
    } else if let Some(est_inc) = crate::budget::get_estimated_annual_income() {
        (
            est_inc,
            format!("inferred from budget salary history (${:.2}/yr)", est_inc),
        )
    } else {
        return Err("Missing income. Specify --income <number> or import salary transactions with 'finance-bro budget import <path>'.".to_string());
    };

    let country_str = country.unwrap_or_else(|| "CA".to_string()).to_uppercase();
    if country_str != "CA" && country_str != "US" {
        return Err("Country must be CA or US.".to_string());
    }
    let engine = get_tax_engine(&country_str);

    let accounts_profile: AccountsProfile =
        crate::storage::load_or_init(ACCOUNTS_STORAGE_FILE, AccountsProfile::default);

    // US account room depends on filing status, employer plan coverage, and plan eligibility.
    // The CLI does not track those inputs, so it must not manufacture a dollar allocation.
    if country_str == "US" {
        let base_rec = engine.recommend(&AdvisorProfile {
            income,
            age,
            has_home_goal: home_goal,
        });
        let context_rec = ContextRecommendation {
            country: country_str.clone(),
            age,
            age_source,
            income,
            income_source,
            has_home_goal: home_goal,
            monthly_savings_surplus: crate::budget::get_average_monthly_savings(),
            priority_list: base_rec.priority_list,
            account_statuses: Vec::new(),
            monthly_allocations: Vec::new(),
            rationale: base_rec.rationale,
            disclaimer: "Educational planning guidance only. It does not calculate US contribution room, state tax liability, or a personalized allocation.".to_string(),
        };
        return print_recommendation(&context_rec, json_output, markdown_output);
    }

    let birth_year = user_profile
        .map(|u| u.birth_year)
        .unwrap_or((current_year - (age as i32)).max(1900));

    // Calculate account statuses
    let total_tfsa = calculate_total_tfsa_room(birth_year, current_year);
    let tfsa_contrib = accounts_profile.contributions_so_far.unwrap_or(0.0);
    let tfsa_remaining = (total_tfsa - tfsa_contrib).max(0.0);
    let tfsa_maxed = tfsa_remaining <= 0.0 && accounts_profile.contributions_so_far.is_some();

    let fhsa_opened = accounts_profile
        .fhsa_opened_year
        .unwrap_or(2023)
        .max(birth_year + 18);
    let total_fhsa = calculate_total_fhsa_room(fhsa_opened, current_year);
    let fhsa_contrib = accounts_profile.fhsa_contributions_so_far.unwrap_or(0.0);
    let fhsa_remaining = (total_fhsa - fhsa_contrib).max(0.0);
    let fhsa_maxed = (fhsa_remaining <= 0.0 || fhsa_contrib >= 40000.0)
        && accounts_profile.fhsa_contributions_so_far.is_some();

    let total_rrsp = accounts_profile
        .rrsp_room_current_year
        .unwrap_or_else(|| estimate_rrsp_room_from_income(income, current_year));
    let rrsp_contrib = accounts_profile.rrsp_contributions_so_far.unwrap_or(0.0);
    let rrsp_remaining = (total_rrsp - rrsp_contrib).max(0.0);
    let rrsp_maxed = rrsp_remaining <= 0.0 && accounts_profile.rrsp_room_current_year.is_some();

    let account_statuses = vec![
        AccountStatusDetail {
            account: "TFSA".to_string(),
            total_room: total_tfsa,
            contributed: tfsa_contrib,
            remaining_room: tfsa_remaining,
            is_maxed: tfsa_maxed,
        },
        AccountStatusDetail {
            account: "RRSP".to_string(),
            total_room: total_rrsp,
            contributed: rrsp_contrib,
            remaining_room: rrsp_remaining,
            is_maxed: rrsp_maxed,
        },
        AccountStatusDetail {
            account: "FHSA".to_string(),
            total_room: total_fhsa,
            contributed: fhsa_contrib,
            remaining_room: fhsa_remaining,
            is_maxed: fhsa_maxed,
        },
    ];

    let base_rec = engine.recommend(&AdvisorProfile {
        income,
        age,
        has_home_goal: home_goal,
    });

    let monthly_savings = crate::budget::get_average_monthly_savings();
    let mut monthly_allocations: Vec<MonthlyAllocationItem> = Vec::new();

    if let Some(surplus) = monthly_savings {
        if surplus > 0.0 {
            let mut remaining_surplus = surplus;
            for acct in &base_rec.priority_list {
                if remaining_surplus <= 0.01 {
                    break;
                }
                match acct.as_str() {
                    "FHSA" => {
                        if !fhsa_maxed && fhsa_remaining > 0.0 {
                            let annual_target = fhsa_remaining.min(8000.0);
                            let monthly_target = (annual_target / 12.0).min(remaining_surplus);
                            remaining_surplus -= monthly_target;
                            monthly_allocations.push(MonthlyAllocationItem {
                                account: "FHSA".to_string(),
                                monthly_amount: monthly_target,
                                annual_target,
                                note: format!("Tax-deductible contributions for first home (target ${:.2}/yr)", annual_target),
                            });
                        }
                    }
                    "TFSA" => {
                        if !tfsa_maxed && tfsa_remaining > 0.0 {
                            let annual_target =
                                tfsa_remaining.min(get_annual_tfsa_limit(current_year));
                            let monthly_target = (annual_target / 12.0).min(remaining_surplus);
                            remaining_surplus -= monthly_target;
                            monthly_allocations.push(MonthlyAllocationItem {
                                account: "TFSA".to_string(),
                                monthly_amount: monthly_target,
                                annual_target,
                                note: format!(
                                    "100% Tax-free compounding growth (target ${:.2}/yr)",
                                    annual_target
                                ),
                            });
                        }
                    }
                    "RRSP" => {
                        if !rrsp_maxed && rrsp_remaining > 0.0 {
                            let annual_target = rrsp_remaining;
                            let monthly_target = (annual_target / 12.0).min(remaining_surplus);
                            remaining_surplus -= monthly_target;
                            monthly_allocations.push(MonthlyAllocationItem {
                                account: "RRSP".to_string(),
                                monthly_amount: monthly_target,
                                annual_target,
                                note: format!(
                                    "Pre-tax deduction against ${:.2} income (target ${:.2}/yr)",
                                    income, annual_target
                                ),
                            });
                        }
                    }
                    _ => {}
                }
            }
            if remaining_surplus > 0.01 {
                monthly_allocations.push(MonthlyAllocationItem {
                    account: "Non-Registered (Taxable Brokerage)".to_string(),
                    monthly_amount: remaining_surplus,
                    annual_target: remaining_surplus * 12.0,
                    note: "Unsheltered savings surplus after registered accounts allocation"
                        .to_string(),
                });
            }
        }
    }

    let context_rec = ContextRecommendation {
        country: country_str.clone(),
        age,
        age_source: age_source.clone(),
        income,
        income_source: income_source.clone(),
        has_home_goal: home_goal,
        monthly_savings_surplus: monthly_savings,
        priority_list: base_rec.priority_list.clone(),
        account_statuses: account_statuses.clone(),
        monthly_allocations: monthly_allocations.clone(),
        rationale: base_rec.rationale.clone(),
        disclaimer: "Educational estimate only. Account limits vary by jurisdiction, filing status, deductions, and official CRA records. Confirm with CRA and a qualified professional before acting.".to_string(),
    };

    print_recommendation(&context_rec, json_output, markdown_output)
}

pub fn run_accounts_summary(
    json_output: bool,
    markdown_output: bool,
    mermaid_output: bool,
) -> Result<(), String> {
    let current_year = chrono::Local::now().year();
    let registry = crate::profile::load_registry();
    let active_user = registry.active_user.clone();
    let user_profile = registry.profiles.get(&active_user);
    let birth_year = user_profile.map(|u| u.birth_year).unwrap_or(1995);

    let profile: AccountsProfile =
        crate::storage::load_or_init(ACCOUNTS_STORAGE_FILE, AccountsProfile::default);

    let total_tfsa = calculate_total_tfsa_room(birth_year, current_year);
    let tfsa_contrib = profile.contributions_so_far.unwrap_or(0.0);
    let tfsa_remaining = (total_tfsa - tfsa_contrib).max(0.0);
    let tfsa_util = if total_tfsa > 0.0 {
        (tfsa_contrib / total_tfsa * 100.0).min(100.0)
    } else {
        0.0
    };

    let total_rrsp = profile.rrsp_room_current_year.unwrap_or(0.0);
    let rrsp_contrib = profile.rrsp_contributions_so_far.unwrap_or(0.0);
    let rrsp_remaining = (total_rrsp - rrsp_contrib).max(0.0);
    let rrsp_util = if total_rrsp > 0.0 {
        (rrsp_contrib / total_rrsp * 100.0).min(100.0)
    } else {
        0.0
    };

    let fhsa_opened = profile
        .fhsa_opened_year
        .unwrap_or(2023)
        .max(birth_year + 18);
    let total_fhsa = calculate_total_fhsa_room(fhsa_opened, current_year);
    let fhsa_contrib = profile.fhsa_contributions_so_far.unwrap_or(0.0);
    let fhsa_remaining = (total_fhsa - fhsa_contrib).max(0.0);
    let fhsa_util = if total_fhsa > 0.0 {
        (fhsa_contrib / total_fhsa * 100.0).min(100.0)
    } else {
        0.0
    };

    let total_sheltered = tfsa_contrib + rrsp_contrib + fhsa_contrib;
    let total_remaining = tfsa_remaining + rrsp_remaining + fhsa_remaining;

    if json_output {
        let res = serde_json::json!({
            "birth_year": birth_year,
            "accounts": [
                {
                    "vehicle": "TFSA",
                    "total_room": total_tfsa,
                    "contributed": tfsa_contrib,
                    "remaining_room": tfsa_remaining,
                    "utilization_pct": (tfsa_util * 10.0).round() / 10.0
                },
                {
                    "vehicle": "RRSP",
                    "total_room": total_rrsp,
                    "contributed": rrsp_contrib,
                    "remaining_room": rrsp_remaining,
                    "utilization_pct": (rrsp_util * 10.0).round() / 10.0
                },
                {
                    "vehicle": "FHSA",
                    "total_room": total_fhsa,
                    "contributed": fhsa_contrib,
                    "remaining_room": fhsa_remaining,
                    "utilization_pct": (fhsa_util * 10.0).round() / 10.0
                }
            ],
            "total_sheltered_assets": total_sheltered,
            "total_remaining_capacity": total_remaining
        });
        println!("{}", serde_json::to_string_pretty(&res).unwrap());
        return Ok(());
    }

    if mermaid_output {
        println!("```mermaid");
        println!("pie title \"Registered Accounts Utilization (CAD)\"");
        if tfsa_contrib > 0.0 {
            println!(
                "    \"TFSA Sheltered (${:.0})\" : {:.2}",
                tfsa_contrib, tfsa_contrib
            );
        }
        if rrsp_contrib > 0.0 {
            println!(
                "    \"RRSP Sheltered (${:.0})\" : {:.2}",
                rrsp_contrib, rrsp_contrib
            );
        }
        if fhsa_contrib > 0.0 {
            println!(
                "    \"FHSA Sheltered (${:.0})\" : {:.2}",
                fhsa_contrib, fhsa_contrib
            );
        }
        if total_remaining > 0.0 {
            println!(
                "    \"Remaining Room (${:.0})\" : {:.2}",
                total_remaining, total_remaining
            );
        }
        println!("```");
        return Ok(());
    }

    if markdown_output {
        println!("# Registered Accounts Portfolio Summary");
        println!(
            "\n| Vehicle | Total Room ({}) | Contributed | Remaining Room | Utilization |",
            current_year
        );
        println!("| :--- | :--- | :--- | :--- | :--- |");
        println!(
            "| **TFSA** | ${:.2} | ${:.2} | ${:.2} | {:.1}% |",
            total_tfsa, tfsa_contrib, tfsa_remaining, tfsa_util
        );
        println!(
            "| **RRSP** | ${:.2} | ${:.2} | ${:.2} | {:.1}% |",
            total_rrsp, rrsp_contrib, rrsp_remaining, rrsp_util
        );
        println!(
            "| **FHSA** | ${:.2} | ${:.2} | ${:.2} | {:.1}% |",
            total_fhsa, fhsa_contrib, fhsa_remaining, fhsa_util
        );

        println!("\n## Overall Capacity Metrics");
        println!("- **Total Sheltered Capital:** ${:.2}", total_sheltered);
        println!(
            "- **Total Remaining Registered Capacity:** ${:.2}",
            total_remaining
        );
        return Ok(());
    }

    println!("📊 Registered Accounts Portfolio Summary (CA)");
    println!("==================================================");

    let mut table = Table::new();
    table.set_header(vec![
        "Vehicle",
        &format!("Total Room ({})", current_year),
        "Contributed",
        "Remaining Room",
        "Utilization",
    ]);

    table.add_row(vec![
        "TFSA",
        &format!("${:.2}", total_tfsa),
        &format!("${:.2}", tfsa_contrib),
        &format!("${:.2}", tfsa_remaining),
        &format!("{:.1}%", tfsa_util),
    ]);

    table.add_row(vec![
        "RRSP",
        &format!("${:.2}", total_rrsp),
        &format!("${:.2}", rrsp_contrib),
        &format!("${:.2}", rrsp_remaining),
        &format!("{:.1}%", rrsp_util),
    ]);

    table.add_row(vec![
        "FHSA",
        &format!("${:.2}", total_fhsa),
        &format!("${:.2}", fhsa_contrib),
        &format!("${:.2}", fhsa_remaining),
        &format!("{:.1}%", fhsa_util),
    ]);

    println!("{}", table);
    println!("\n💰 Total Sheltered Assets: ${:.2}", total_sheltered);
    println!(
        "📈 Total Remaining Registered Room: ${:.2}",
        total_remaining
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tfsa_limit_calculation() {
        assert_eq!(calculate_total_tfsa_room(1990, 2009), 5000.0);
        assert_eq!(calculate_total_tfsa_room(1990, 2026), 109000.0);
        assert_eq!(calculate_total_tfsa_room(2000, 2026), 57000.0);
        assert_eq!(calculate_total_tfsa_room(2010, 2026), 0.0);
    }

    #[test]
    fn test_tfsa_withdrawal_room_returns_next_year() {
        let mut profile = AccountsProfile {
            contributions_so_far: Some(10_000.0),
            ..AccountsProfile::default()
        };
        profile.tfsa_withdrawals_by_year.insert(2026, 1_500.0);

        assert_eq!(tfsa_remaining_room(&profile, 12_000.0, 2026), 2_000.0);
        assert_eq!(tfsa_remaining_room(&profile, 12_000.0, 2027), 3_500.0);
    }

    #[test]
    fn test_fhsa_limit_calculation() {
        assert_eq!(calculate_total_fhsa_room(2023, 2023), 8000.0);
        assert_eq!(calculate_total_fhsa_room(2023, 2024), 16000.0);
        assert_eq!(calculate_total_fhsa_room(2023, 2026), 32000.0);
        assert_eq!(calculate_total_fhsa_room(2023, 2030), 40000.0); // Capped at $40,000
    }

    #[test]
    fn test_rrsp_room_estimation() {
        let room = estimate_rrsp_room_from_income(100000.0, 2026);
        assert_eq!(room, 18000.0);

        let capped_room = estimate_rrsp_room_from_income(250000.0, 2026);
        assert_eq!(capped_room, 33810.0);
    }

    #[test]
    fn test_canadian_recommendation_underage() {
        let engine = get_tax_engine("CA");
        let profile = AdvisorProfile {
            income: 50000.0,
            age: 16,
            has_home_goal: true,
        };
        let rec = engine.recommend(&profile);
        assert!(rec.priority_list.is_empty());
        assert!(rec.rationale.contains("legally require you to be 18"));
    }

    #[test]
    fn test_canadian_recommendation_high_income_home() {
        let engine = get_tax_engine("CA");
        let profile = AdvisorProfile {
            income: 120000.0,
            age: 25,
            has_home_goal: true,
        };
        let rec = engine.recommend(&profile);
        assert_eq!(rec.priority_list, vec!["FHSA", "RRSP", "TFSA"]);
    }

    #[test]
    fn test_canadian_recommendation_low_income_no_home() {
        let engine = get_tax_engine("CA");
        let profile = AdvisorProfile {
            income: 45000.0,
            age: 30,
            has_home_goal: false,
        };
        let rec = engine.recommend(&profile);
        assert_eq!(rec.priority_list, vec!["TFSA", "RRSP"]);
    }

    #[test]
    fn test_us_tax_engine_recommendations() {
        let engine = get_tax_engine("US");

        // High Income
        let high_profile = AdvisorProfile {
            income: 150000.0,
            age: 35,
            has_home_goal: false,
        };
        let high_rec = engine.recommend(&high_profile);
        assert_eq!(
            high_rec.priority_list,
            vec!["HSA", "Traditional IRA", "Roth IRA"]
        );

        // Low Income
        let low_profile = AdvisorProfile {
            income: 45000.0,
            age: 24,
            has_home_goal: false,
        };
        let low_rec = engine.recommend(&low_profile);
        assert_eq!(
            low_rec.priority_list,
            vec!["HSA", "Roth IRA", "Traditional IRA"]
        );
    }
}
