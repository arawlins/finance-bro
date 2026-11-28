use std::fs;
use std::path::PathBuf;

const SKILL_CONTENT: &str = include_str!("../SKILL.md");

struct SkillTarget {
    llm_dir: &'static str,
    skill_rel_path: &'static str,
}

const SKILL_TARGETS: &[SkillTarget] = &[
    SkillTarget {
        llm_dir: ".gemini",
        skill_rel_path: ".gemini/skills/finance-bro/SKILL.md",
    },
    SkillTarget {
        llm_dir: ".gemini/config",
        skill_rel_path: ".gemini/config/skills/finance-bro/SKILL.md",
    },
    SkillTarget {
        llm_dir: ".agents",
        skill_rel_path: ".agents/skills/finance-bro/SKILL.md",
    },
    SkillTarget {
        llm_dir: ".config/agents",
        skill_rel_path: ".config/agents/skills/finance-bro/SKILL.md",
    },
    SkillTarget {
        llm_dir: ".config/opencode",
        skill_rel_path: ".config/opencode/skills/finance-bro/SKILL.md",
    },
    SkillTarget {
        llm_dir: ".hermes",
        skill_rel_path: ".hermes/skills/finance-bro/SKILL.md",
    },
    SkillTarget {
        llm_dir: ".config/devin",
        skill_rel_path: ".config/devin/skills/finance-bro/SKILL.md",
    },
    SkillTarget {
        llm_dir: ".claude",
        skill_rel_path: ".claude/skills/finance-bro/SKILL.md",
    },
    SkillTarget {
        llm_dir: ".aider",
        skill_rel_path: ".aider/finance-bro/SKILL.md",
    },
    SkillTarget {
        llm_dir: ".copilot",
        skill_rel_path: ".copilot/skills/finance-bro/SKILL.md",
    },
    SkillTarget {
        llm_dir: ".openclaw",
        skill_rel_path: ".openclaw/skills/finance-bro/SKILL.md",
    },
    SkillTarget {
        llm_dir: ".factory",
        skill_rel_path: ".factory/skills/finance-bro/SKILL.md",
    },
    SkillTarget {
        llm_dir: ".trae",
        skill_rel_path: ".trae/skills/finance-bro/SKILL.md",
    },
    SkillTarget {
        llm_dir: ".trae-cn",
        skill_rel_path: ".trae-cn/skills/finance-bro/SKILL.md",
    },
    SkillTarget {
        llm_dir: ".kiro",
        skill_rel_path: ".kiro/skills/finance-bro/SKILL.md",
    },
    SkillTarget {
        llm_dir: ".pi",
        skill_rel_path: ".pi/agent/skills/finance-bro/SKILL.md",
    },
    SkillTarget {
        llm_dir: ".codebuddy",
        skill_rel_path: ".codebuddy/skills/finance-bro/SKILL.md",
    },
    SkillTarget {
        llm_dir: ".kimi",
        skill_rel_path: ".kimi/skills/finance-bro/SKILL.md",
    },
];

pub fn install_skills(base_dir: &std::path::Path) -> usize {
    let mut installed_count = 0;

    for target in SKILL_TARGETS {
        let llm_dir_path = base_dir.join(target.llm_dir);
        if !llm_dir_path.is_dir() {
            continue;
        }

        let target_file = base_dir.join(target.skill_rel_path);

        if let Some(parent) = target_file.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                eprintln!(
                    "Warning: Failed to create directory {}: {}",
                    parent.display(),
                    e
                );
                continue;
            }
        }

        match fs::write(&target_file, SKILL_CONTENT) {
            Ok(_) => {
                println!("  skill installed  ->  {}", target_file.display());
                installed_count += 1;
            }
            Err(e) => {
                eprintln!(
                    "Warning: Failed to write to {}: {}",
                    target_file.display(),
                    e
                );
            }
        }
    }

    installed_count
}

/// Uninstalls the skill file from all target locations relative to `base_dir`.
///
/// Returns the number of skill files that were successfully removed.
pub fn uninstall_skills(base_dir: &std::path::Path) -> usize {
    let mut uninstalled_count = 0;

    for target in SKILL_TARGETS {
        let target_file = base_dir.join(target.skill_rel_path);
        if target_file.exists() {
            if let Err(e) = fs::remove_file(&target_file) {
                eprintln!(
                    "Warning: Failed to remove file {}: {}",
                    target_file.display(),
                    e
                );
                continue;
            }
            println!("  skill removed    ->  {}", target_file.display());
            uninstalled_count += 1;

            // Try to remove parent directory if empty
            if let Some(parent) = target_file.parent() {
                let _ = fs::remove_dir(parent); // Ignore errors if not empty
            }
        }
    }

    uninstalled_count
}

pub fn run_install(project: bool) -> Result<(), String> {
    let base_dir = if project {
        std::env::current_dir().map_err(|e| format!("Failed to get current directory: {}", e))?
    } else {
        let home = std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .map_err(|_| "Failed to determine home directory for installation. Use --project for local install.".to_string())?;
        PathBuf::from(home)
    };

    let installed_count = install_skills(&base_dir);

    if installed_count > 0 {
        println!(
            "✓ Successfully installed finance-bro skill to {} locations.",
            installed_count
        );
        if project {
            println!("Project-scoped install complete. Make sure to commit the generated files.");
        }
    } else {
        println!("No existing LLM directories found. No skill files were installed.");
    }

    Ok(())
}

pub fn run_uninstall(project: bool) -> Result<(), String> {
    let base_dir = if project {
        std::env::current_dir().map_err(|e| format!("Failed to get current directory: {}", e))?
    } else {
        let home = std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .map_err(|_| "Failed to determine home directory for uninstallation. Use --project for local uninstall.".to_string())?;
        PathBuf::from(home)
    };

    let uninstalled_count = uninstall_skills(&base_dir);

    if uninstalled_count > 0 {
        println!(
            "✓ Successfully uninstalled finance-bro skill from {} locations.",
            uninstalled_count
        );
    } else {
        println!("No existing skill installations found to remove.");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get_test_dir(test_name: &str) -> PathBuf {
        let mut dir = std::env::temp_dir();
        let unique_id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        dir.push(format!(
            "finance_bro_install_test_{}_{}",
            test_name, unique_id
        ));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn test_install_skills_empty_directory() {
        let test_dir = get_test_dir("empty");
        let count = install_skills(&test_dir);
        assert_eq!(count, 0);

        // Verify no LLM directories were created
        assert!(!test_dir.join(".claude").exists());
        assert!(!test_dir.join(".gemini").exists());
        assert!(!test_dir.join(".agents").exists());
        assert!(!test_dir.join(".aider").exists());

        let _ = fs::remove_dir_all(test_dir);
    }

    #[test]
    fn test_install_and_uninstall_skills() {
        let test_dir = get_test_dir("existing");
        fs::create_dir_all(test_dir.join(".claude")).unwrap();
        fs::create_dir_all(test_dir.join(".config").join("devin")).unwrap();

        let count = install_skills(&test_dir);
        assert_eq!(count, 2);

        let claude_skill = test_dir
            .join(".claude")
            .join("skills")
            .join("finance-bro")
            .join("SKILL.md");
        let devin_skill = test_dir
            .join(".config")
            .join("devin")
            .join("skills")
            .join("finance-bro")
            .join("SKILL.md");
        assert!(claude_skill.exists());
        assert!(devin_skill.exists());

        // Verify other LLM directories were not created
        assert!(!test_dir.join(".gemini").exists());
        assert!(!test_dir.join(".agents").exists());
        assert!(!test_dir.join(".aider").exists());
        assert!(!test_dir.join(".copilot").exists());

        let uninstalled = uninstall_skills(&test_dir);
        assert_eq!(uninstalled, 2);
        assert!(!claude_skill.exists());
        assert!(!devin_skill.exists());

        let _ = fs::remove_dir_all(test_dir);
    }
}
