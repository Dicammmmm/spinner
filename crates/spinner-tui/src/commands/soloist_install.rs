use std::path::{Path, PathBuf};
use std::time::SystemTime;

use spinner_core::model::ApiError;

use crate::commands::soloist_archive::{
    TempExtractDir, extract_tar_gz, extract_zip, find_binary_recursive,
};
use crate::soloist::version::{VersionInfo, probe_version};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformDownloadSpec {
    pub os_label: &'static str,
    pub arch_label: &'static str,
    pub example_archive: &'static str,
    pub binary_name: &'static str,
    pub install_dir: PathBuf,
    pub install_path: PathBuf,
    pub platform_note: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledSoloist {
    pub binary_path: PathBuf,
    pub version_info: Option<VersionInfo>,
}

#[expect(clippy::too_many_lines, reason = "flat OS/arch download spec table")]
pub fn platform_download_spec_for(os: &str, arch: &str, home_dir: PathBuf) -> PlatformDownloadSpec {
    let (os_label, arch_label, example_archive, binary_name, platform_note) = match (os, arch) {
        ("windows", "x86_64") => (
            "Windows",
            "x86_64",
            "soloist_release_windows_x86_64.zip",
            "soloist.exe",
            None,
        ),
        ("windows", a) => (
            "Windows",
            if a == "aarch64" { "aarch64" } else { "unknown" },
            "soloist_release_windows_x86_64.zip",
            "soloist.exe",
            Some("Spotify Soloist officially targets Windows x86_64."),
        ),
        ("macos", "aarch64") => (
            "macOS",
            "arm64 (Apple Silicon)",
            "soloist_release_macos_arm64.tar.gz",
            "soloist",
            Some("Requires macOS 13+ on Apple Silicon."),
        ),
        ("macos", _) => (
            "macOS",
            "x86_64",
            "soloist_release_macos_arm64.tar.gz",
            "soloist",
            Some(
                "Warning: Spotify Soloist macOS builds currently target Apple Silicon (arm64) only.",
            ),
        ),
        ("linux", "aarch64") => (
            "Linux",
            "aarch64",
            "soloist_release_linux_arm64.tar.gz",
            "soloist",
            Some("Requires glibc 2.38+ and PipeWire or PulseAudio."),
        ),
        ("linux", "arm") => (
            "Linux",
            "armv7",
            "soloist_release_linux_armv7.tar.gz",
            "soloist",
            Some("Requires glibc 2.38+ and PipeWire or PulseAudio."),
        ),
        ("linux", _) => (
            "Linux",
            "x86_64",
            "soloist_release_linux_x86_64.tar.gz",
            "soloist",
            Some("Requires glibc 2.38+ and PipeWire or PulseAudio."),
        ),
        _ => (
            "Unknown OS",
            "unknown",
            "soloist_release_<os>_<arch>.tar.gz",
            "soloist",
            None,
        ),
    };
    let install_path = home_dir.join(binary_name);
    PlatformDownloadSpec {
        os_label,
        arch_label,
        example_archive,
        binary_name,
        install_dir: home_dir,
        install_path,
        platform_note,
    }
}

pub fn user_home_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let env_home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let env_home = std::env::var_os("HOME").map(PathBuf::from);

    env_home.or_else(|| directories::UserDirs::new().map(|u| u.home_dir().to_path_buf()))
}

pub fn current_platform_download_spec() -> Option<PlatformDownloadSpec> {
    let home = user_home_dir()?;
    Some(platform_download_spec_for(
        std::env::consts::OS,
        std::env::consts::ARCH,
        home,
    ))
}

fn is_candidate_soloist_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if !lower.starts_with("soloist") {
        return false;
    }
    lower == "soloist"
        || lower.ends_with(".zip")
        || lower.ends_with(".tar.gz")
        || lower.ends_with(".tgz")
        || lower.ends_with(".exe")
}

pub fn detect_downloaded_soloist(download_dir: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(download_dir).ok()?;
    let mut best: Option<(SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !is_candidate_soloist_filename(name) {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        if best.as_ref().is_none_or(|(t, _)| modified > *t) {
            best = Some((modified, path));
        }
    }
    best.map(|(_, path)| path)
}

pub fn detect_default_downloaded_soloist() -> Option<PathBuf> {
    let download_dir = directories::UserDirs::new()?.download_dir()?.to_path_buf();
    detect_downloaded_soloist(&download_dir)
}

pub fn sanitize_user_path(raw: &str, home_dir: Option<&Path>) -> PathBuf {
    let mut trimmed = raw.trim();
    if trimmed.len() >= 2
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
    {
        trimmed = &trimmed[1..trimmed.len() - 1];
    }
    if let Some(home) = home_dir {
        if trimmed == "~" {
            return home.to_path_buf();
        }
        if let Some(rest) = trimmed
            .strip_prefix("~/")
            .or_else(|| trimmed.strip_prefix("~\\"))
        {
            return home.join(rest);
        }
    }
    PathBuf::from(trimmed)
}

fn resolve_binary_source(
    source: &Path,
    binary_name: &str,
) -> Result<(PathBuf, Option<TempExtractDir>), ApiError> {
    if source.is_dir() {
        let found = find_binary_recursive(source, binary_name, 3).ok_or_else(|| {
            ApiError::Config(format!(
                "Could not find `{binary_name}` inside {}",
                source.display()
            ))
        })?;
        return Ok((found, None));
    }
    let lower = source
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if lower.ends_with(".zip") || lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        let extract_dir = TempExtractDir::create()?;
        if lower.ends_with(".zip") {
            extract_zip(source, extract_dir.path())?;
        } else {
            extract_tar_gz(source, extract_dir.path())?;
        }
        let found = find_binary_recursive(extract_dir.path(), binary_name, 4).ok_or_else(|| {
            ApiError::Config(format!(
                "Archive {} did not contain `{binary_name}`.",
                source.display()
            ))
        })?;
        return Ok((found, Some(extract_dir)));
    }
    if source.is_file() {
        return Ok((source.to_path_buf(), None));
    }
    Err(ApiError::Config(format!(
        "Unsupported path: {}",
        source.display()
    )))
}

pub fn install_soloist_from_path(
    source: &Path,
    dest_dir: &Path,
    binary_name: &str,
) -> Result<InstalledSoloist, ApiError> {
    if !source.exists() {
        return Err(ApiError::Config(format!(
            "Path does not exist: {}",
            source.display()
        )));
    }
    let (binary_source, _temp_guard) = resolve_binary_source(source, binary_name)?;
    std::fs::create_dir_all(dest_dir).map_err(|e| {
        ApiError::Config(format!(
            "failed to create directory {}: {e}",
            dest_dir.display()
        ))
    })?;
    let dest_path = dest_dir.join(binary_name);
    copy_binary(&binary_source, &dest_path, binary_name)?;
    #[cfg(unix)]
    make_executable(&dest_path);
    let version_info = probe_version(&dest_path);
    Ok(InstalledSoloist {
        binary_path: dest_path,
        version_info,
    })
}

fn copy_binary(src: &Path, dest: &Path, binary_name: &str) -> Result<(), ApiError> {
    let same = matches!((std::fs::canonicalize(src), std::fs::canonicalize(dest)), (Ok(a), Ok(b)) if a == b);
    if same {
        return Ok(());
    }
    std::fs::copy(src, dest).map(|_| ()).map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            ApiError::Config(format!("Permission denied writing {} — stop any running `{binary_name}` or check antivirus.", dest.display()))
        } else {
            ApiError::Config(format!("failed to copy `{binary_name}` to {}: {e}", dest.display()))
        }
    })
}

#[cfg(unix)]
fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = std::fs::metadata(path) {
        let mut perms = meta.permissions();
        perms.set_mode(0o755);
        // Best-effort chmod +x; copy already succeeded.
        let _ = std::fs::set_permissions(path, perms);
    }
}
