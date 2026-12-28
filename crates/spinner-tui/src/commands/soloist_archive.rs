use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::time::{Duration, Instant, SystemTime};

use spinner_core::model::ApiError;

const ARCHIVE_EXTRACT_TIMEOUT_SECS: u64 = 60;
const PROCESS_POLL_INTERVAL_MS: u64 = 25;

pub fn run_command_with_timeout(
    mut cmd: Command,
    timeout: Duration,
    label: &str,
) -> Result<ExitStatus, ApiError> {
    let mut child = cmd
        .spawn()
        .map_err(|e| ApiError::Config(format!("failed to run {label}: {e}")))?;
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| ApiError::Config(format!("failed waiting on {label}: {e}")))?
        {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            // Timed out; force-kill and reap child to avoid orphaned processes.
            let _ = child.kill();
            // Reap exit status after forced kill.
            let _ = child.wait();
            return Err(ApiError::Config(format!(
                "{label} timed out after {}s",
                timeout.as_secs()
            )));
        }
        std::thread::sleep(Duration::from_millis(PROCESS_POLL_INTERVAL_MS));
    }
}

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
        } else {
            // Skip symlinks, special files, and directories beyond max_depth.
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
    let timeout = Duration::from_secs(ARCHIVE_EXTRACT_TIMEOUT_SECS);
    let mut tar_cmd = Command::new("tar");
    tar_cmd.arg("-xf").arg(source).arg("-C").arg(dest);
    if run_command_with_timeout(tar_cmd, timeout, "tar").is_ok_and(|s| s.success()) {
        return Ok(());
    }
    let src_escaped = source.display().to_string().replace('\'', "''");
    let dst_escaped = dest.display().to_string().replace('\'', "''");
    let ps_cmd = format!(
        "Expand-Archive -LiteralPath '{src_escaped}' -DestinationPath '{dst_escaped}' -Force"
    );
    let mut ps = Command::new("powershell");
    ps.args(["-NoProfile", "-NonInteractive", "-Command", &ps_cmd]);
    let status = run_command_with_timeout(ps, timeout, "PowerShell Expand-Archive")?;
    check_extract_status(status, source)
}

#[cfg(not(target_os = "windows"))]
fn extract_zip_unix(source: &Path, dest: &Path) -> Result<(), ApiError> {
    let timeout = Duration::from_secs(ARCHIVE_EXTRACT_TIMEOUT_SECS);
    let mut unzip_cmd = Command::new("unzip");
    unzip_cmd.arg("-oq").arg(source).arg("-d").arg(dest);
    if run_command_with_timeout(unzip_cmd, timeout, "unzip").is_ok_and(|s| s.success()) {
        return Ok(());
    }
    let mut tar_cmd = Command::new("tar");
    tar_cmd.arg("-xf").arg(source).arg("-C").arg(dest);
    let status = run_command_with_timeout(tar_cmd, timeout, "tar")?;
    check_extract_status(status, source)
}

pub fn extract_tar_gz(source: &Path, dest: &Path) -> Result<(), ApiError> {
    let timeout = Duration::from_secs(ARCHIVE_EXTRACT_TIMEOUT_SECS);
    let mut tar_cmd = Command::new("tar");
    tar_cmd.arg("-xzf").arg(source).arg("-C").arg(dest);
    let status = run_command_with_timeout(tar_cmd, timeout, "tar")?;
    check_extract_status(status, source)
}

fn check_extract_status(status: ExitStatus, source: &Path) -> Result<(), ApiError> {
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
