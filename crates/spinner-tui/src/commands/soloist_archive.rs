use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use spinner_core::model::ApiError;

pub fn find_binary_recursive(dir: &Path, binary_name: &str, max_depth: usize) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let target_lower = binary_name.to_ascii_lowercase();
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                let matches = if cfg!(windows) {
                    name.to_ascii_lowercase() == target_lower
                } else {
                    name == binary_name
                };
                if matches {
                    return Some(path);
                }
            }
        } else if path.is_dir() && max_depth > 0 {
            subdirs.push(path);
        }
    }
    for sub in subdirs {
        if let Some(found) = find_binary_recursive(&sub, binary_name, max_depth - 1) {
            return Some(found);
        }
    }
    None
}

pub fn extract_zip(source: &Path, dest: &Path) -> Result<(), ApiError> {
    #[cfg(target_os = "windows")]
    {
        extract_zip_windows(source, dest)
    }
    #[cfg(not(target_os = "windows"))]
    {
        extract_zip_unix(source, dest)
    }
}

#[cfg(target_os = "windows")]
fn extract_zip_windows(source: &Path, dest: &Path) -> Result<(), ApiError> {
    let tar_ok = Command::new("tar")
        .arg("-xf")
        .arg(source)
        .arg("-C")
        .arg(dest)
        .status()
        .is_ok_and(|s| s.success());
    if tar_ok {
        return Ok(());
    }
    let src_escaped = source.display().to_string().replace('\'', "''");
    let dst_escaped = dest.display().to_string().replace('\'', "''");
    let ps_cmd = format!(
        "Expand-Archive -LiteralPath '{src_escaped}' -DestinationPath '{dst_escaped}' -Force"
    );
    let status = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps_cmd])
        .status()
        .map_err(|e| ApiError::Config(format!("failed to run PowerShell Expand-Archive: {e}")))?;
    check_extract_status(status, source)
}

#[cfg(not(target_os = "windows"))]
fn extract_zip_unix(source: &Path, dest: &Path) -> Result<(), ApiError> {
    let unzip_ok = Command::new("unzip")
        .arg("-oq")
        .arg(source)
        .arg("-d")
        .arg(dest)
        .status()
        .is_ok_and(|s| s.success());
    if unzip_ok {
        return Ok(());
    }
    let status = Command::new("tar")
        .arg("-xf")
        .arg(source)
        .arg("-C")
        .arg(dest)
        .status()
        .map_err(|e| ApiError::Config(format!("failed to extract archive with tar: {e}")))?;
    check_extract_status(status, source)
}

pub fn extract_tar_gz(source: &Path, dest: &Path) -> Result<(), ApiError> {
    let status = Command::new("tar")
        .arg("-xzf")
        .arg(source)
        .arg("-C")
        .arg(dest)
        .status()
        .map_err(|e| ApiError::Config(format!("failed to run tar: {e}")))?;
    check_extract_status(status, source)
}

fn check_extract_status(status: std::process::ExitStatus, source: &Path) -> Result<(), ApiError> {
    if status.success() {
        Ok(())
    } else {
        Err(ApiError::Config(format!(
            "failed to extract archive {}",
            source.display()
        )))
    }
}

pub struct TempExtractDir(PathBuf);

impl TempExtractDir {
    pub fn create() -> Result<Self, ApiError> {
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "spinner-soloist-extract-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir)
            .map_err(|e| ApiError::Config(format!("failed to create temp dir: {e}")))?;
        Ok(Self(dir))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempExtractDir {
    fn drop(&mut self) {
        // Best-effort cleanup of temporary extraction directory on drop.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
