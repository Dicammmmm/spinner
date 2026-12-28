use std::io::Write;
use std::path::Path;

use reqwest::Client;
use sha2::{Digest, Sha256};
use spinner_core::model::ApiError;

use crate::commands::shortcut;
use crate::commands::soloist_archive::{TempExtractDir, extract_zip, find_binary_recursive};
use crate::commands::update::{
    DEFAULT_GITHUB_RELEASE_BASE, GITHUB_REPO, MAX_RELEASE_META_BYTES, WINDOWS_TARGET,
    digest_to_hex, fetch_ok_response, parse_sha256sums_for_target, replace_current_executable,
};
use crate::spotify::http::read_bounded_text;

const MAX_RELEASE_ARCHIVE_BYTES: u64 = 64 * 1024 * 1024;

async fn stream_download_and_sha256(
    http: &Client,
    url: &str,
    dest_path: &Path,
) -> Result<String, ApiError> {
    let mut resp = fetch_ok_response(http, url, None).await?;
    if let Some(len) = resp.content_length()
        && len > MAX_RELEASE_ARCHIVE_BYTES
    {
        return Err(ApiError::Network(format!(
            "release archive at {url} exceeds {MAX_RELEASE_ARCHIVE_BYTES} byte limit"
        )));
    }
    let mut file = std::fs::File::create(dest_path)
        .map_err(|e| ApiError::Config(format!("failed to create temporary archive: {e}")))?;
    let mut hasher = Sha256::new();
    let mut total_bytes: u64 = 0;
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| ApiError::Network(format!("failed to read {url}: {e}")))?
    {
        total_bytes = total_bytes.saturating_add(u64::try_from(chunk.len()).unwrap_or(u64::MAX));
        if total_bytes > MAX_RELEASE_ARCHIVE_BYTES {
            return Err(ApiError::Network(format!(
                "release archive at {url} exceeds {MAX_RELEASE_ARCHIVE_BYTES} byte limit"
            )));
        }
        hasher.update(&chunk);
        file.write_all(&chunk)
            .map_err(|e| ApiError::Config(format!("failed to write temporary archive: {e}")))?;
    }
    Ok(digest_to_hex(&hasher.finalize()))
}

pub(crate) async fn perform_windows_update(http: &Client, tag: &str) -> Result<(), ApiError> {
    let base = format!("{DEFAULT_GITHUB_RELEASE_BASE}/{GITHUB_REPO}/releases/download/{tag}");
    println!("Downloading SHA256SUMS.txt for spinner {tag}...");
    let sums_url = format!("{base}/SHA256SUMS.txt");
    let sums_resp = fetch_ok_response(http, &sums_url, None).await?;
    let sums_text = read_bounded_text(sums_resp, MAX_RELEASE_META_BYTES, &sums_url).await?;
    let (expected_hash, asset_name) = parse_sha256sums_for_target(&sums_text, WINDOWS_TARGET)
        .ok_or_else(|| {
            ApiError::Config(format!(
                "Could not find a {WINDOWS_TARGET} release archive in SHA256SUMS.txt."
            ))
        })?;
    let temp = TempExtractDir::create()?;
    let zip_path = temp.path().join(&asset_name);
    println!("Downloading {asset_name}...");
    let actual_hash =
        stream_download_and_sha256(http, &format!("{base}/{asset_name}"), &zip_path).await?;
    if actual_hash != expected_hash {
        return Err(ApiError::Config(format!(
            "SHA-256 mismatch for {asset_name} (expected {expected_hash}, got {actual_hash})."
        )));
    }
    println!("Checksum verified.");
    let extract_dir = temp.path().join("extract");
    std::fs::create_dir_all(&extract_dir)
        .map_err(|e| ApiError::Config(format!("failed to create extract directory: {e}")))?;
    extract_zip(&zip_path, &extract_dir)?;
    install_extracted_windows_binary(&extract_dir, &asset_name, tag)
}

fn install_extracted_windows_binary(
    extract_dir: &Path,
    asset_name: &str,
    tag: &str,
) -> Result<(), ApiError> {
    let new_exe = find_binary_recursive(extract_dir, "spinner.exe", 3)
        .ok_or_else(|| ApiError::Config(format!("spinner.exe not found inside {asset_name}")))?;
    let current_exe = std::env::current_exe()
        .map_err(|e| ApiError::Config(format!("failed to locate current spinner.exe: {e}")))?;
    replace_current_executable(&current_exe, &new_exe)?;
    if let Some(new_ico) = find_binary_recursive(extract_dir, "spinner.ico", 3)
        && let Some(parent) = current_exe.parent()
    {
        // Best-effort icon refresh alongside updated executable.
        let _ = std::fs::copy(&new_ico, parent.join("spinner.ico"));
    }
    if let Ok(true) = shortcut::refresh_installed_shortcut() {
        println!("Refreshed Start Menu shortcut.");
    }
    println!("Updated spinner to {tag} at {}", current_exe.display());
    Ok(())
}
