use std::cell::RefCell;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

thread_local! {
    static TEST_DB_DIR: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    static ACTIVE_USER: RefCell<Option<String>> = const { RefCell::new(None) };
}

#[allow(dead_code)]
pub fn set_test_db_dir(path: Option<PathBuf>) {
    TEST_DB_DIR.with(|t| *t.borrow_mut() = path);
}

pub fn set_active_user(username: Option<String>) {
    ACTIVE_USER.with(|u| *u.borrow_mut() = username);
}

pub fn get_db_dir() -> PathBuf {
    if let Some(path) = TEST_DB_DIR.with(|t| t.borrow().clone()) {
        return path;
    }
    if let Ok(override_path) = std::env::var("FINANCE_BRO_DB_DIR") {
        return PathBuf::from(override_path);
    }
    let base = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join(".finance-bro")
}

pub fn get_user_db_dir() -> PathBuf {
    let base_dir = get_db_dir();
    if let Some(user) = ACTIVE_USER.with(|u| u.borrow().clone()) {
        return base_dir.join("users").join(user);
    }
    base_dir
}

fn load_file_or_init<T>(dir: PathBuf, filename: &str, init_default: impl FnOnce() -> T) -> T
where
    T: serde::Serialize + serde::de::DeserializeOwned,
{
    if !dir.exists() {
        let _ = fs::create_dir_all(&dir);
    }
    let file_path = dir.join(filename);
    if !file_path.exists() {
        let default_val = init_default();
        let _ = save_file(&dir, filename, &default_val);
        return default_val;
    }

    let content = match fs::read_to_string(&file_path) {
        Ok(c) => c,
        Err(_) => {
            eprintln!(
                "Warning: Failed to read file {}. Initializing clean database.",
                filename
            );
            let default_val = init_default();
            let _ = save_file(&dir, filename, &default_val);
            return default_val;
        }
    };

    match serde_json::from_str::<T>(&content) {
        Ok(data) => data,
        Err(err) => {
            eprintln!(
                "Warning: Corrupted JSON structure detected in {}: {}. Backing up to {}.bak and initializing a clean database.",
                filename, err, filename
            );
            let bak_path = dir.join(format!("{}.bak", filename));
            let _ = fs::rename(&file_path, &bak_path);

            let default_val = init_default();
            let _ = save_file(&dir, filename, &default_val);
            default_val
        }
    }
}

fn save_file<T>(dir: &Path, filename: &str, data: &T) -> Result<(), std::io::Error>
where
    T: serde::Serialize,
{
    if !dir.exists() {
        fs::create_dir_all(dir)?;
    }
    let json_str = serde_json::to_string_pretty(data)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    write_atomic(dir, filename, json_str.as_bytes())
}

pub fn load_or_init<T>(filename: &str, init_default: impl FnOnce() -> T) -> T
where
    T: serde::Serialize + serde::de::DeserializeOwned,
{
    load_file_or_init(get_user_db_dir(), filename, init_default)
}

pub fn save_data<T>(filename: &str, data: &T) -> Result<(), std::io::Error>
where
    T: serde::Serialize,
{
    save_file(&get_user_db_dir(), filename, data)
}

pub fn load_root_data<T>(filename: &str, init_default: impl FnOnce() -> T) -> T
where
    T: serde::Serialize + serde::de::DeserializeOwned,
{
    load_file_or_init(get_db_dir(), filename, init_default)
}

pub fn save_root_data<T>(filename: &str, data: &T) -> Result<(), std::io::Error>
where
    T: serde::Serialize,
{
    save_file(&get_db_dir(), filename, data)
}

fn write_atomic(dir: &Path, filename: &str, contents: &[u8]) -> Result<(), std::io::Error> {
    let target = dir.join(filename);
    let nonce = chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default();
    let tmp = dir.join(format!(".{}.{}.tmp", filename, nonce));

    let mut open_opts = fs::OpenOptions::new();
    open_opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        open_opts.mode(0o600);
    }
    let mut file = open_opts.open(&tmp)?;
    file.write_all(contents)?;
    file.sync_all()?;
    drop(file);

    if let Err(err) = fs::rename(&tmp, &target) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }

    Ok(())
}
