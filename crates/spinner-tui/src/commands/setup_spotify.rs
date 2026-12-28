use std::io;
use std::io::Write;
use std::path::Path;
use std::process::Command;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use secrecy::{ExposeSecret, SecretString};
use spinner_core::model::ApiError;

use crate::commands::setup_input::{
    PromptAction, PromptOptions, mask_secret_preview, read_prompt_raw,
};
use crate::commands::setup_steps::{DASHBOARD_URL, check_terms_accepted, prompt_line};
use crate::soloist::discovery::default_data_dir;
use crate::spotify::auth::open_browser_url;
use crate::store::config::{AppConfig, validate_client_id};

fn copy_to_clipboard_with_osc52(text: &str) -> Result<bool, String> {
    if let Ok(mut cb) = arboard::Clipboard::new()
        && cb.set_text(text.to_string()).is_ok()
    {
        return Ok(true);
    }
    let b64 = STANDARD.encode(text.as_bytes());
    // Best-effort OSC 52 clipboard escape for headless/SSH terminals.
    let _ = write!(io::stdout(), "\x1b]52;c;{b64}\x07");
    // Best-effort flush of OSC 52 sequence.
    let _ = io::stdout().flush();
    Ok(false)
}

fn has_existing_soloist_session(data_dir: &Path) -> bool {
    std::fs::read_dir(data_dir).is_ok_and(|mut entries| {
        entries.any(|entry| {
            entry.ok().is_some_and(|e| {
                let name = e.file_name().to_string_lossy().to_ascii_lowercase();
                !matches!(name.as_str(), "soloist.pid" | "ws.addr" | "ws.port")
            })
        })
    })
}

pub fn step_soloist_pairing(
    config: &mut AppConfig,
    bin: Option<&Path>,
    api_key: Option<&SecretString>,
) -> Result<(), ApiError> {
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!("Step 3/5: One-Time Soloist Pairing");
    let (Some(bin_path), Some(key)) = (bin, api_key) else {
        println!("  Skipping pairing (missing Soloist binary or API key).\n");
        return Ok(());
    };
    let name = prompt_device_name(config)?;
    let already = default_data_dir().is_some_and(|d| has_existing_soloist_session(&d));
    let prompt = if already {
        "  Existing session detected. Re-run `--pair`? [y/N]: "
    } else {
        "  Run one-time `soloist --pair` now? [Y/n]: "
    };
    let ans = prompt_line(prompt)?;
    let should_pair = if already {
        check_terms_accepted(&ans)
    } else {
        ans.trim().is_empty() || check_terms_accepted(&ans)
    };
    if should_pair {
        run_soloist_pair(bin_path, &name, key);
    }
    Ok(())
}

fn prompt_device_name(config: &mut AppConfig) -> Result<String, ApiError> {
    let current = config.playback.soloist_device_name.clone();
    let label = format!("  Device name [{current}]: ");
    let opts = PromptOptions {
        label: &label,
        default_value: Some(&current),
        mask: false,
        allow_open_link: false,
        allow_copy: false,
    };
    let name = match read_prompt_raw(&opts)? {
        PromptAction::Cancel => return Err(ApiError::AuthCancelled),
        PromptAction::Submit(s) if !s.trim().is_empty() => s.trim().to_string(),
        PromptAction::Submit(_) | PromptAction::OpenLink | PromptAction::CopyText => current,
    };
    if name != config.playback.soloist_device_name {
        config.playback.soloist_device_name = name.clone();
        // Non-fatal if device name cannot be persisted before pairing.
        let _ = config.save_default();
    }
    Ok(name)
}

fn run_soloist_pair(bin_path: &Path, name: &str, key: &SecretString) {
    let pair_status = Command::new(bin_path)
        .args([
            "--device-name",
            name,
            "--api-key",
            key.expose_secret(),
            "--pair",
        ])
        .status();
    match pair_status {
        Ok(s) if s.success() => println!("  Pairing completed.\n"),
        Ok(s) => println!("  [WARN] Soloist pairing exited with status {s}.\n"),
        Err(e) => println!("  [ERR] Failed to start Soloist for pairing: {e}\n"),
    }
}

pub fn step_spotify_client_id(
    config: &mut AppConfig,
    redirect_uri: &str,
) -> Result<String, ApiError> {
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!(
        "Step 4/5: Spotify Developer App & Client ID\n  Dashboard: {DASHBOARD_URL}\n  Redirect URI (NEVER localhost): {redirect_uri}"
    );
    let existing = config.resolve_client_id();
    if let Some(ref id) = existing {
        println!("  Existing Client ID: {}", mask_secret_preview(id));
    }
    loop {
        if let Some(id) = read_client_id_once(config, redirect_uri, existing.as_deref())? {
            return Ok(id);
        }
    }
}

fn read_client_id_once(
    config: &mut AppConfig,
    redirect_uri: &str,
    existing: Option<&str>,
) -> Result<Option<String>, ApiError> {
    let label = "\n  Paste Client ID (masked; Ctrl+R = reveal, Ctrl+Y = copy URI, Ctrl+Enter = Dashboard): ";
    let opts = PromptOptions {
        label,
        default_value: None,
        mask: true,
        allow_open_link: true,
        allow_copy: true,
    };
    match read_prompt_raw(&opts)? {
        PromptAction::OpenLink => {
            open_browser_url(DASHBOARD_URL);
            println!("  Opened Dashboard.");
            Ok(None)
        }
        PromptAction::CopyText => {
            if let Err(e) = copy_to_clipboard_with_osc52(redirect_uri) {
                println!("  [WARN] Copy failed: {e}");
            }
            Ok(None)
        }
        PromptAction::Cancel => Err(ApiError::AuthCancelled),
        PromptAction::Submit(raw) if raw.trim().is_empty() && existing.is_some() => {
            Ok(existing.map(str::to_string))
        }
        PromptAction::Submit(raw) => match validate_client_id(&raw) {
            Ok((id, warn)) => {
                if let Some(w) = warn {
                    println!("  [WARN] {w}");
                }
                config.auth.client_id = id.clone();
                let saved = config.save_default()?;
                println!("  Saved Client ID to: {}\n", saved.display());
                Ok(Some(id))
            }
            Err(msg) => {
                println!("  [ERR] {msg}");
                Ok(None)
            }
        },
    }
}
