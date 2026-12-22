use std::io::{self, BufRead, Write};

use spinner_core::model::ApiError;
use spinner_core::ports::TokenStore;

use crate::soloist::discovery::{default_data_dir, read_live_ws_url};
use crate::store::config::AppConfig;
use crate::store::keyring::KeyringTokenStore;

pub fn confirm_logout_answer(answer: &str) -> bool {
    matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "d" | "delete" | "y" | "yes"
    )
}

pub async fn run_logout(all: bool, yes: bool) -> Result<(), ApiError> {
    if !yes && !prompt_confirm(all)? {
        println!("Logout cancelled. No local data was removed.");
        return Ok(());
    }

    if let Some((pid, _)) = read_live_ws_url().await {
        let pid_note = pid.map_or_else(String::new, |p| format!(" (PID {p})"));
        eprintln!(
            "spinner: warning: a Soloist process{pid_note} is still running; stop it to clear its active session."
        );
    }

    let mut errors = Vec::new();
    clear_keyring_entries(&mut errors);
    remove_cache_dir(&mut errors);
    if all {
        remove_config_file(&mut errors);
    }

    if !errors.is_empty() {
        for err in &errors {
            eprintln!("spinner: error: {err}");
        }
        return Err(ApiError::Config(format!(
            "logout completed with {} error(s); some local data may remain",
            errors.len()
        )));
    }
    print_logout_summary(all);
    Ok(())
}

fn print_logout_summary(all: bool) {
    println!("Local Spotify tokens, Soloist API key (if stored), and temporary caches removed.");
    if all {
        println!("Configuration file removed (--all).");
    }
    if let Some(soloist_dir) = default_data_dir() {
        println!(
            "Soloist Connect session data directory (remove manually if desired): {}",
            soloist_dir.display()
        );
    }
    println!("To revoke app access with Spotify, visit: https://www.spotify.com/account/apps");
}

fn prompt_confirm(all: bool) -> Result<bool, ApiError> {
    let suffix = if all { " (and config.toml)" } else { "" };
    println!(
        "This will delete your local Spotify OAuth tokens, Soloist API key, and temporary caches{suffix}."
    );
    print!("[C] Cancel (default)    [D] Delete & Logout: ");
    io::stdout()
        .flush()
        .map_err(|e| ApiError::Config(format!("stdout flush failed: {e}")))?;
    let mut answer = String::new();
    io::stdin()
        .lock()
        .read_line(&mut answer)
        .map_err(|e| ApiError::Config(format!("stdin read failed: {e}")))?;
    Ok(confirm_logout_answer(&answer))
}

fn clear_keyring_entries(errors: &mut Vec<String>) {
    match KeyringTokenStore::from_platform() {
        Ok(store) => {
            if let Err(err) = store.clear_tokens() {
                errors.push(format!("failed to delete OAuth tokens: {err}"));
            }
            if let Err(err) = store.clear_soloist_key() {
                errors.push(format!("failed to delete Soloist API key: {err}"));
            }
        }
        Err(err) => errors.push(format!("could not access OS keyring: {err}")),
    }
}

fn remove_cache_dir(errors: &mut Vec<String>) {
    if let Some(cache_dir) = AppConfig::default_cache_dir()
        && cache_dir.exists()
        && let Err(err) = std::fs::remove_dir_all(&cache_dir)
    {
        errors.push(format!(
            "failed to remove cache directory {}: {err}",
            cache_dir.display()
        ));
    }
}

fn remove_config_file(errors: &mut Vec<String>) {
    if let Some(cfg_path) = AppConfig::default_config_path()
        && cfg_path.exists()
        && let Err(err) = std::fs::remove_file(&cfg_path)
    {
        errors.push(format!(
            "failed to remove config file {}: {err}",
            cfg_path.display()
        ));
    }
}
