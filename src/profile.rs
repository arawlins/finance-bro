use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{self, IsTerminal, Write};

const PROFILES_STORAGE_FILE: &str = "profiles.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UserProfile {
    pub name: String,
    pub birth_year: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProfilesRegistry {
    pub active_user: String,
    pub profiles: HashMap<String, UserProfile>,
}

pub fn sanitize_username(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Username cannot be empty.".to_string());
    }
    if trimmed.len() > 32 {
        return Err("Username cannot exceed 32 characters.".to_string());
    }
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains("..") {
        return Err("Username cannot contain path traversal sequences or slashes.".to_string());
    }
    for c in trimmed.chars() {
        if !c.is_alphanumeric() && c != '_' && c != '-' && c != ' ' {
            return Err(format!(
                "Username contains invalid character: '{}'. Only letters, numbers, underscores, and dashes are allowed.",
                c
            ));
        }
    }
    Ok(trimmed.to_string())
}

pub fn validate_birth_year(input: &str, current_year: i32) -> Result<i32, String> {
    let trimmed = input.trim();
    let year: i32 = trimmed
        .parse()
        .map_err(|_| "Birth year must be a valid integer.".to_string())?;
    if year < 1900 || year > current_year {
        return Err(format!(
            "Birth year must be between 1900 and {}.",
            current_year
        ));
    }
    Ok(year)
}

pub fn load_registry() -> ProfilesRegistry {
    crate::storage::load_root_data(PROFILES_STORAGE_FILE, ProfilesRegistry::default)
}

pub fn save_registry(registry: &ProfilesRegistry) -> Result<(), String> {
    crate::storage::save_root_data(PROFILES_STORAGE_FILE, registry)
        .map_err(|e| format!("Failed to save profiles registry: {}", e))
}

fn prompt_line(prompt: &str) -> Result<String, String> {
    print!("{}: ", prompt);
    io::stdout().flush().map_err(|e| e.to_string())?;
    let mut input = String::new();
    let bytes_read = io::stdin()
        .read_line(&mut input)
        .map_err(|e| e.to_string())?;
    if bytes_read == 0 {
        return Err("Unexpected EOF while reading input.".to_string());
    }
    Ok(input)
}

pub fn get_or_create_profile(
    cli_user: Option<String>,
    cli_birth_year: Option<i32>,
    json_mode: bool,
    markdown_mode: bool,
) -> Result<UserProfile, String> {
    let mut registry = load_registry();
    let current_year = chrono::Local::now()
        .format("%Y")
        .to_string()
        .parse::<i32>()
        .unwrap_or(2026);

    if let Some(by) = cli_birth_year {
        validate_birth_year(&by.to_string(), current_year)?;
    }

    let target_name = if let Some(u) = cli_user {
        sanitize_username(&u)?
    } else if !registry.active_user.is_empty() {
        registry.active_user.clone()
    } else {
        "default".to_string()
    };

    if let Some(mut profile) = registry.profiles.get(&target_name).cloned() {
        if let Some(by) = cli_birth_year {
            profile.birth_year = by;
            registry
                .profiles
                .insert(target_name.clone(), profile.clone());
        }
        registry.active_user = target_name.clone();
        let _ = save_registry(&registry);
        crate::storage::set_active_user(Some(target_name));
        return Ok(profile);
    }

    let initial_birth_year = cli_birth_year.unwrap_or(1995);

    if json_mode || markdown_mode {
        let profile = UserProfile {
            name: target_name.clone(),
            birth_year: initial_birth_year,
        };
        registry.active_user = target_name.clone();
        registry
            .profiles
            .insert(target_name.clone(), profile.clone());
        let _ = save_registry(&registry);
        crate::storage::set_active_user(Some(target_name));
        return Ok(profile);
    }

    let is_terminal = io::stdin().is_terminal();
    if !is_terminal || cli_birth_year.is_some() {
        let profile = UserProfile {
            name: target_name.clone(),
            birth_year: initial_birth_year,
        };
        registry.active_user = target_name.clone();
        registry
            .profiles
            .insert(target_name.clone(), profile.clone());
        let _ = save_registry(&registry);
        crate::storage::set_active_user(Some(target_name));
        return Ok(profile);
    }

    println!("👤 Setup User Profile");
    println!("==================================================");

    let name = if target_name != "default" {
        target_name
    } else {
        loop {
            let input = prompt_line("Enter your username (name)")?;
            match sanitize_username(&input) {
                Ok(valid_name) => break valid_name,
                Err(err) => println!("Error: {}", err),
            }
        }
    };

    let birth_year = loop {
        let input = prompt_line("Enter your year of birth")?;
        match validate_birth_year(&input, current_year) {
            Ok(valid_year) => break valid_year,
            Err(err) => println!("Error: {}", err),
        }
    };

    let profile = UserProfile {
        name: name.clone(),
        birth_year,
    };

    registry.active_user = name.clone();
    registry.profiles.insert(name.clone(), profile.clone());
    save_registry(&registry)?;

    crate::storage::set_active_user(Some(name));
    println!("✓ User profile initialized successfully!\n");

    Ok(profile)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_username_valid() {
        assert_eq!(sanitize_username("alex").unwrap(), "alex");
        assert_eq!(sanitize_username("  alice_99  ").unwrap(), "alice_99");
        assert_eq!(sanitize_username("bob-smith").unwrap(), "bob-smith");
    }

    #[test]
    fn test_sanitize_username_invalid() {
        assert!(sanitize_username("").is_err());
        assert!(sanitize_username("   ").is_err());
        assert!(sanitize_username("../admin").is_err());
        assert!(sanitize_username("user/name").is_err());
        assert!(sanitize_username("user\\name").is_err());
        assert!(sanitize_username("user*name").is_err());
    }

    #[test]
    fn test_validate_birth_year_valid() {
        assert_eq!(validate_birth_year("1995", 2026).unwrap(), 1995);
        assert_eq!(validate_birth_year("1900", 2026).unwrap(), 1900);
        assert_eq!(validate_birth_year("2026", 2026).unwrap(), 2026);
    }

    #[test]
    fn test_validate_birth_year_invalid() {
        assert!(validate_birth_year("1899", 2026).is_err());
        assert!(validate_birth_year("2027", 2026).is_err());
        assert!(validate_birth_year("abc", 2026).is_err());
        assert!(validate_birth_year("1995.5", 2026).is_err());
    }
}
