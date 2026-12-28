use std::path::{Path, PathBuf};

use spinner_core::model::ApiError;

pub const APP_USER_MODEL_ID: &str = "Spinner.SpotifyTui";
pub const SHORTCUT_FILE_NAME: &str = "spinner.lnk";

pub fn default_shortcut_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA").filter(|v| !v.is_empty())?;
    Some(
        PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join(SHORTCUT_FILE_NAME),
    )
}

pub fn build_conhost_shortcut_args(exe_path: &Path) -> String {
    format!("\"{}\"", exe_path.display())
}

pub fn build_wt_shortcut_args(exe_path: &Path) -> String {
    format!("-w spinner --title spinner -- \"{}\"", exe_path.display())
}

pub fn resolve_wt_binary() -> Option<PathBuf> {
    if let Some(local_appdata) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        let candidate = PathBuf::from(local_appdata)
            .join("Microsoft")
            .join("WindowsApps")
            .join("wt.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if let Some(path_env) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_env) {
            let candidate = dir.join("wt.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn resolve_icon_path(exe_path: &Path) -> PathBuf {
    if let Some(parent) = exe_path.parent() {
        let beside = parent.join("spinner.ico");
        if beside.is_file() {
            return beside;
        }
    }
    exe_path.to_path_buf()
}

pub fn run_shortcut(action: &str, host: &str) -> Result<(), ApiError> {
    match action.trim().to_ascii_lowercase().as_str() {
        "install" => install_shortcut(host),
        "remove" | "uninstall" => remove_shortcut(),
        other => Err(ApiError::Config(format!(
            "unknown shortcut action '{other}' (expected 'install' or 'remove')"
        ))),
    }
}

pub fn refresh_installed_shortcut() -> Result<bool, ApiError> {
    #[cfg(target_os = "windows")]
    {
        if default_shortcut_path().is_some_and(|p| p.is_file()) {
            install_shortcut("wt")?;
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(target_os = "windows")]
fn resolve_shortcut_host(
    host: &str,
    exe_path: &Path,
) -> Result<(PathBuf, String, &'static str), ApiError> {
    let conhost_fallback = || {
        let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
        (
            PathBuf::from(sys_root).join("System32").join("conhost.exe"),
            build_conhost_shortcut_args(exe_path),
            "conhost.exe",
        )
    };
    match host.trim().to_ascii_lowercase().as_str() {
        "" | "wt" | "terminal" => {
            if let Some(wt) = resolve_wt_binary() {
                Ok((wt, build_wt_shortcut_args(exe_path), "Windows Terminal"))
            } else {
                println!("Note: Windows Terminal (wt.exe) not found; falling back to conhost.exe.");
                Ok(conhost_fallback())
            }
        }
        "conhost" => Ok(conhost_fallback()),
        other => Err(ApiError::Config(format!(
            "unknown shortcut host '{other}' (expected 'wt' or 'conhost')"
        ))),
    }
}

#[cfg(target_os = "windows")]
fn install_shortcut(host: &str) -> Result<(), ApiError> {
    let exe_path = std::env::current_exe()
        .map_err(|e| ApiError::Config(format!("failed to locate spinner.exe: {e}")))?;
    let lnk_path = default_shortcut_path()
        .ok_or_else(|| ApiError::Config("APPDATA environment variable is not set".to_string()))?;
    if let Some(parent) = lnk_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| ApiError::Config(format!("failed to create Start Menu directory: {e}")))?;
    }
    let (target_path, args, host_label) = resolve_shortcut_host(host, &exe_path)?;
    let icon_path = resolve_icon_path(&exe_path);
    let work_dir = exe_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let spec = crate::platform::windows_shortcut::ShortcutSpec {
        lnk_path: &lnk_path,
        target_path: &target_path,
        arguments: &args,
        working_dir: &work_dir,
        description: "spinner - Lightweight Spotify Terminal Client",
        icon_path: &icon_path,
        icon_index: 0,
        app_user_model_id: APP_USER_MODEL_ID,
    };
    crate::platform::windows_shortcut::create_shortcut_with_aumid(&spec)
        .map_err(ApiError::Config)?;
    println!(
        "Installed Start Menu shortcut ({host_label}): {}",
        lnk_path.display()
    );
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn install_shortcut(_host: &str) -> Result<(), ApiError> {
    Err(ApiError::Config(
        "Start Menu shortcut installation is supported on Windows only.".to_string(),
    ))
}

#[cfg(target_os = "windows")]
fn remove_shortcut() -> Result<(), ApiError> {
    let lnk_path = default_shortcut_path()
        .ok_or_else(|| ApiError::Config("APPDATA environment variable is not set".to_string()))?;
    if lnk_path.exists() {
        std::fs::remove_file(&lnk_path).map_err(|e| {
            ApiError::Config(format!("failed to remove {}: {e}", lnk_path.display()))
        })?;
        println!("Removed Start Menu shortcut: {}", lnk_path.display());
    } else {
        println!("No Start Menu shortcut found at {}", lnk_path.display());
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn remove_shortcut() -> Result<(), ApiError> {
    Err(ApiError::Config(
        "Start Menu shortcut removal is supported on Windows only.".to_string(),
    ))
}
