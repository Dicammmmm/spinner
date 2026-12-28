use std::path::Path;
use std::time::Duration;

use reqwest::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use spinner_core::model::ApiError;

use crate::soloist::version::{check_version_warning, resolve_soloist_binary};
use crate::spotify::http::read_bounded_text;
use crate::store::config::AppConfig;

pub const DEFAULT_GITHUB_API_BASE: &str = "https://api.github.com";
pub const DEFAULT_GITHUB_RELEASE_BASE: &str = "https://github.com";
pub const GITHUB_REPO: &str = "dicammmmm/spinner";
pub const WINDOWS_TARGET: &str = "x86_64-pc-windows-msvc";

const UPDATE_HTTP_TIMEOUT_SECS: u64 = 60;
pub(crate) const MAX_RELEASE_META_BYTES: usize = 1024 * 1024;

#[derive(Debug, Deserialize)]
struct LatestReleaseResponse {
    tag_name: String,
    #[serde(default)]
    html_url: Option<String>,
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        // Fall back to normalized string inequality for non-semver tags.
        _ => current.trim().trim_start_matches('v') != candidate.trim().trim_start_matches('v'),
    }
}

pub fn normalize_tag(version: &str) -> String {
    let trimmed = version.trim();
    if trimmed.starts_with('v') || trimmed.starts_with('V') {
        format!("v{}", &trimmed[1..])
    } else {
        format!("v{trimmed}")
    }
}

pub fn parse_sha256sums_for_target(text: &str, target: &str) -> Option<(String, String)> {
    let suffix = format!("-{target}.zip");
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(raw_name) = parts.next() else {
            continue;
        };
        let name = raw_name.trim_start_matches('*');
        if hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && name.starts_with("spinner-")
            && name.ends_with(&suffix)
        {
            return Some((hash.to_ascii_lowercase(), name.to_string()));
        }
    }
    None
}

pub fn sha256_bytes_hex(bytes: &[u8]) -> String {
    digest_to_hex(&Sha256::digest(bytes))
}

pub(crate) fn digest_to_hex(digest: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(digest.len() * 2);
    for &b in digest {
        out.push(char::from(HEX[usize::from(b >> 4)]));
        out.push(char::from(HEX[usize::from(b & 0x0f)]));
    }
    out
}

pub(crate) async fn fetch_ok_response(
    http: &Client,
    url: &str,
    accept: Option<&str>,
) -> Result<reqwest::Response, ApiError> {
    let mut req = http.get(url).header(
        reqwest::header::USER_AGENT,
        format!("spinner/{}", env!("CARGO_PKG_VERSION")),
    );
    if let Some(media_type) = accept {
        req = req.header(reqwest::header::ACCEPT, media_type);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| ApiError::Network(format!("GET {url} failed: {e}")))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(ApiError::Network(format!(
            "GET {url} returned HTTP {status}"
        )));
    }
    Ok(resp)
}

pub async fn fetch_latest_release(
    http: &Client,
    api_base: &str,
) -> Result<(String, Option<String>), ApiError> {
    let url = format!(
        "{}/repos/{GITHUB_REPO}/releases/latest",
        api_base.trim_end_matches('/')
    );
    let resp = fetch_ok_response(http, &url, Some("application/vnd.github+json")).await?;
    let body = read_bounded_text(resp, MAX_RELEASE_META_BYTES, &url).await?;
    let parsed: LatestReleaseResponse = serde_json::from_str(&body)
        .map_err(|e| ApiError::Decode(format!("invalid GitHub release JSON: {e}")))?;
    Ok((parsed.tag_name, parsed.html_url))
}

pub async fn run_update(
    config: &AppConfig,
    is_check_only: bool,
    requested_version: Option<&str>,
) -> Result<(), ApiError> {
    let http = Client::builder()
        .timeout(Duration::from_secs(UPDATE_HTTP_TIMEOUT_SECS))
        .build()
        .map_err(|e| ApiError::Network(format!("failed to build HTTP client: {e}")))?;
    let current = env!("CARGO_PKG_VERSION");
    let (target_tag, html_url) = match requested_version {
        Some(v) => (normalize_tag(v), None),
        None => fetch_latest_release(&http, DEFAULT_GITHUB_API_BASE).await?,
    };
    let is_newer = is_newer_version(current, &target_tag);
    if is_check_only {
        print_check_status((current, &target_tag), is_newer, html_url.as_deref());
        print_soloist_expiry_notice(config);
        return Ok(());
    }
    if requested_version.is_none() && !is_newer {
        println!("spinner v{current} is already up to date (latest: {target_tag}).");
        print_soloist_expiry_notice(config);
        return Ok(());
    }
    #[cfg(not(target_os = "windows"))]
    {
        // Parameters only used by Windows self-update path.
        let _ = (&http, &target_tag);
        return Err(ApiError::Config(
            "Self-updating binary releases is currently supported on Windows x86_64 only; rebuild via `cargo install --git https://github.com/dicammmmm/spinner spinner-tui`.".to_string(),
        ));
    }
    #[cfg(target_os = "windows")]
    {
        crate::commands::update_windows::perform_windows_update(&http, &target_tag).await?;
        print_soloist_expiry_notice(config);
        Ok(())
    }
}

fn print_check_status(versions: (&str, &str), is_newer: bool, html_url: Option<&str>) {
    let (current, latest_tag) = versions;
    if is_newer {
        println!("Update available: spinner v{current} -> {latest_tag}");
        if let Some(url) = html_url {
            println!("Release notes: {url}");
        }
        println!("Run `spinner update` to install.");
    } else {
        println!("spinner v{current} is up to date (latest: {latest_tag}).");
    }
}

fn print_soloist_expiry_notice(config: &AppConfig) {
    if let Some(bin) = resolve_soloist_binary(config.playback.soloist_path.as_deref())
        && let Some(warning) = check_version_warning(&bin)
    {
        println!("Note: {warning}");
    }
}

pub fn replace_current_executable(current_exe: &Path, new_exe: &Path) -> Result<(), ApiError> {
    let backup = current_exe.with_extension("exe.old");
    if backup.exists() {
        // Best-effort removal of stale backup executable before renaming current one.
        let _ = std::fs::remove_file(&backup);
    }
    std::fs::rename(current_exe, &backup).map_err(|e| {
        ApiError::Config(format!(
            "failed to move current binary {} aside: {e}",
            current_exe.display()
        ))
    })?;
    if let Err(copy_err) = std::fs::copy(new_exe, current_exe) {
        // Best-effort rollback to previous executable if copying the new binary fails.
        let _ = std::fs::rename(&backup, current_exe);
        return Err(ApiError::Config(format!(
            "failed to install new binary to {}: {copy_err}",
            current_exe.display()
        )));
    }
    Ok(())
}
