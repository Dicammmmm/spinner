use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use secrecy::{ExposeSecret, SecretString};
use spinner_core::model::ApiError;
use spinner_core::ports::TokenStore;

use crate::commands::setup_input::{
    PromptAction, PromptOptions, mask_secret_preview, read_prompt_raw, validate_soloist_api_key,
};
use crate::commands::soloist_install::{
    PlatformDownloadSpec, current_platform_download_spec, detect_default_downloaded_soloist,
    install_soloist_from_path, sanitize_user_path, user_home_dir,
};
use crate::soloist::version::{
    EXPIRY_WARN_DAYS_REMAINING, SOLOIST_DOWNLOADS_URL, probe_version, resolve_soloist_binary,
};
use crate::spotify::auth::open_browser_url;
use crate::store::config::AppConfig;
use crate::store::keyring::KeyringTokenStore;

pub use crate::commands::setup_spotify::{step_soloist_pairing, step_spotify_client_id};

pub const DASHBOARD_URL: &str = "https://developer.spotify.com/dashboard";
pub const SOLOIST_AUTH_URL: &str =
    "https://developer.spotify.com/personal/documentation/soloist/concepts/authentication";

pub fn check_terms_accepted(answer: &str) -> bool {
    matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "a" | "accept" | "y" | "yes"
    )
}

pub fn keyring_store_label() -> &'static str {
    if cfg!(target_os = "windows") {
        "Windows Credential Manager"
    } else if cfg!(target_os = "macos") {
        "macOS Keychain"
    } else {
        "Linux Secret Service"
    }
}

pub fn prompt_line(label: &str) -> Result<String, ApiError> {
    print!("{label}");
    io::stdout()
        .flush()
        .map_err(|e| ApiError::Config(format!("stdout flush failed: {e}")))?;
    let mut buf = String::new();
    io::stdin()
        .lock()
        .read_line(&mut buf)
        .map_err(|e| ApiError::Config(format!("stdin read failed: {e}")))?;
    Ok(buf)
}

pub fn step_soloist_binary(config: &AppConfig) -> Result<Option<PathBuf>, ApiError> {
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!("Step 1/5: Spotify Soloist (standalone audio engine)");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    let existing = resolve_soloist_binary(config.playback.soloist_path.as_deref());
    if let Some(ref bin) = existing {
        println!("\n  Found Soloist binary at: {}", bin.display());
        if let Some(info) = probe_version(bin) {
            let tag = if info.days_remaining <= EXPIRY_WARN_DAYS_REMAINING {
                "[WARN] "
            } else {
                ""
            };
            println!(
                "  {tag}Version {} ({} day(s) remaining)",
                info.version,
                info.days_remaining.max(0)
            );
        }
        if !prompt_line("  Press Enter to keep existing, or [u] to install/update: ")?
            .trim()
            .eq_ignore_ascii_case("u")
        {
            return Ok(existing);
        }
    }
    install_soloist_prompt(existing)
}

fn install_soloist_prompt(existing: Option<PathBuf>) -> Result<Option<PathBuf>, ApiError> {
    let Some(spec) = current_platform_download_spec() else {
        println!("  [WARN] Could not determine home dir. Download from: {SOLOIST_DOWNLOADS_URL}");
        return Ok(existing);
    };
    println!(
        "\n  Detected: {} ({}) — {} -> {}",
        spec.os_label,
        spec.arch_label,
        spec.example_archive,
        spec.install_path.display()
    );
    if let Some(note) = spec.platform_note {
        println!("  Note: {note}");
    }
    let home = user_home_dir();
    loop {
        if let Some(path) = try_install_soloist_once(&spec, home.as_deref())? {
            return Ok(Some(path));
        }
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line interactive install prompt"
)]
fn try_install_soloist_once(
    spec: &PlatformDownloadSpec,
    home: Option<&Path>,
) -> Result<Option<PathBuf>, ApiError> {
    let detected = detect_default_downloaded_soloist().map(|p| p.display().to_string());
    let label = detected.as_ref().map_or(
        "\n  Path to downloaded Soloist archive/binary (Ctrl+Enter = open page): ",
        |f| {
            println!("\n  Auto-detected in Downloads: {f}");
            "  Path [Enter = detected, Ctrl+Enter = open page]: "
        },
    );
    let opts = PromptOptions {
        label,
        default_value: detected.as_deref(),
        mask: false,
        allow_open_link: true,
        allow_copy: false,
    };
    match read_prompt_raw(&opts)? {
        PromptAction::OpenLink => {
            open_browser_url(SOLOIST_DOWNLOADS_URL);
            println!("  Opened Soloist downloads page.");
            Ok(None)
        }
        PromptAction::CopyText => Ok(None),
        PromptAction::Cancel => Err(ApiError::AuthCancelled),
        PromptAction::Submit(raw) if raw.trim().is_empty() => {
            println!("  [ERR] Please enter a path.");
            Ok(None)
        }
        PromptAction::Submit(raw) => match install_soloist_from_path(
            &sanitize_user_path(&raw, home),
            &spec.install_dir,
            spec.binary_name,
        ) {
            Ok(inst) => {
                println!("  Installed Soloist to: {}\n", inst.binary_path.display());
                Ok(Some(inst.binary_path))
            }
            Err(err) => {
                println!("  [ERR] {err}");
                Ok(None)
            }
        },
    }
}

pub fn step_soloist_api_key(store: &KeyringTokenStore) -> Result<Option<SecretString>, ApiError> {
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!("Step 2/5: Soloist API Key (masked) — Docs: {SOLOIST_AUTH_URL}");
    let env_key = std::env::var("SOLOIST_API_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let keyring_key = store.load_soloist_key().ok().flatten();
    if let Some(p) = env_key
        .as_deref()
        .or_else(|| keyring_key.as_ref().map(ExposeSecret::expose_secret))
        .map(mask_secret_preview)
    {
        println!("  Existing key found in {}: {p}", keyring_store_label());
    }
    loop {
        if let Some(api_key) =
            read_soloist_key_once(store, env_key.as_deref(), keyring_key.as_ref())?
        {
            return Ok(api_key);
        }
    }
}

fn read_soloist_key_once(
    store: &KeyringTokenStore,
    env_key: Option<&str>,
    keyring_key: Option<&SecretString>,
) -> Result<Option<Option<SecretString>>, ApiError> {
    let opts = PromptOptions {
        label: "  Paste Soloist API key (masked; Enter = keep/skip, Ctrl+R = reveal, Ctrl+Enter = docs): ",
        default_value: None,
        mask: true,
        allow_open_link: true,
        allow_copy: false,
    };
    match read_prompt_raw(&opts)? {
        PromptAction::OpenLink => {
            open_browser_url(SOLOIST_AUTH_URL);
            println!("  Opened Soloist auth docs.");
            Ok(None)
        }
        PromptAction::CopyText => Ok(None),
        PromptAction::Cancel => Err(ApiError::AuthCancelled),
        PromptAction::Submit(raw) if raw.trim().is_empty() => Ok(Some(
            env_key
                .map(SecretString::from)
                .or_else(|| keyring_key.cloned()),
        )),
        PromptAction::Submit(raw) => save_soloist_key_input(store, &raw),
    }
}

fn save_soloist_key_input(
    store: &KeyringTokenStore,
    raw: &str,
) -> Result<Option<Option<SecretString>>, ApiError> {
    match validate_soloist_api_key(raw) {
        Ok((key, warn)) => {
            if let Some(w) = warn {
                println!("  [WARN] {w}");
            }
            let secret = SecretString::from(key);
            store.save_soloist_key(&secret)?;
            println!(
                "  Saved Soloist API key ({}).\n",
                mask_secret_preview(secret.expose_secret())
            );
            Ok(Some(Some(secret)))
        }
        Err(msg) => {
            println!("  [ERR] {msg}");
            Ok(None)
        }
    }
}
