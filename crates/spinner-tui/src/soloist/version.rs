use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use spinner_core::model::ApiError;

pub const SOLOIST_DOWNLOADS_URL: &str =
    "https://developer.spotify.com/personal/documentation/soloist/reference/downloads-and-updates";
pub const EXPIRY_TOTAL_DAYS: i64 = 90;
pub const EXPIRY_WARN_DAYS_REMAINING: i64 = 14;
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SoloistMode {
    #[default]
    Managed,
    Attach,
}

impl SoloistMode {
    pub fn from_config(s: &str) -> Self {
        if s.trim().eq_ignore_ascii_case("attach") {
            Self::Attach
        } else {
            Self::Managed
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionInfo {
    pub version: String,
    pub build_unix: i64,
    pub days_remaining: i64,
}

pub fn parse_soloist_version(output: &str, now_unix: i64) -> Option<VersionInfo> {
    let mut parts = output.split_whitespace();
    let _bin = parts.next()?;
    let version = parts.next()?.to_string();
    if parts.next()? != "build" {
        return None;
    }
    let build_unix = parts.next()?.parse::<i64>().ok()?;
    let age_days = now_unix.saturating_sub(build_unix) / 86_400;
    Some(VersionInfo {
        version,
        build_unix,
        days_remaining: EXPIRY_TOTAL_DAYS - age_days,
    })
}

pub fn probe_version(bin: &Path) -> Option<VersionInfo> {
    let mut child = Command::new(bin)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = Instant::now() + PROBE_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(25));
            }
            _ => {
                // Probe timed out or failed; terminate child so it cannot hang startup.
                let _ = child.kill();
                // Reap exit status to prevent zombie processes.
                let _ = child.wait();
                return None;
            }
        }
    }
    let output = child.wait_with_output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0);
    parse_soloist_version(&text, now)
}

pub fn check_version_warning(bin: &Path) -> Option<String> {
    let info = probe_version(bin)?;
    if info.days_remaining <= EXPIRY_WARN_DAYS_REMAINING {
        Some(format!(
            "Soloist {} expires in {} day(s) — update at {SOLOIST_DOWNLOADS_URL}",
            info.version,
            info.days_remaining.max(0)
        ))
    } else {
        None
    }
}

pub fn classify_exit_code(code: Option<i32>) -> ApiError {
    match code {
        Some(10) => ApiError::SoloistExpired {
            message: format!(
                "Your Soloist build expired (90-day limit). Download a fresh build at {SOLOIST_DOWNLOADS_URL}"
            ),
        },
        Some(-1073740791) => ApiError::SoloistCrash {
            exit_code: code,
            hint: "Windows stack buffer overrun (0xC0000409). If your host has >8 IPv4 addresses (WSL2/Docker/VPN), disable unused adapters per spotify/soloist#39.".to_string(),
        },
        Some(-1073741819) => ApiError::SoloistCrash {
            exit_code: code,
            hint: "Windows access violation (0xC0000005) — known upstream Soloist issue (spotify/soloist#28). Try updating Soloist.".to_string(),
        },
        Some(1) => ApiError::SoloistCrash {
            exit_code: code,
            hint: "Soloist exited with code 1 (possibly another instance holds the session .lock file or the API key/pairing is invalid).".to_string(),
        },
        other => ApiError::SoloistCrash {
            exit_code: other,
            hint: "Soloist terminated unexpectedly before opening its loopback WebSocket.".to_string(),
        },
    }
}

pub fn resolve_soloist_binary(configured: Option<&str>) -> Option<PathBuf> {
    let soloist_env = std::env::var("SOLOIST_PATH").ok();
    let path_env = std::env::var_os("PATH");
    #[cfg(target_os = "windows")]
    let home_dir = std::env::var("USERPROFILE").ok().map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let home_dir = std::env::var("HOME").ok().map(PathBuf::from);
    resolve_soloist_binary_with_env(
        configured,
        soloist_env.as_deref(),
        (path_env.as_deref(), home_dir.as_deref()),
    )
}

pub fn resolve_soloist_binary_with_env(
    configured: Option<&str>,
    soloist_path_env: Option<&str>,
    envs: (Option<&std::ffi::OsStr>, Option<&Path>),
) -> Option<PathBuf> {
    let (path_env, home_dir) = envs;
    if let Some(p) = configured.map(str::trim).filter(|s| !s.is_empty())
        && let Some(abs) = absolutize_if_file(PathBuf::from(p))
    {
        return Some(abs);
    }
    if let Some(env_path) = soloist_path_env.map(str::trim).filter(|s| !s.is_empty())
        && let Some(abs) = absolutize_if_file(PathBuf::from(env_path))
    {
        return Some(abs);
    }
    let exe_name = if cfg!(windows) {
        "soloist.exe"
    } else {
        "soloist"
    };
    if let Some(path_var) = path_env {
        for dir in std::env::split_paths(path_var) {
            if !dir.as_os_str().is_empty()
                && let Some(abs) = absolutize_if_file(dir.join(exe_name))
            {
                return Some(abs);
            }
        }
    }
    home_dir.and_then(|h| absolutize_if_file(h.join(exe_name)))
}

fn absolutize_if_file(path: PathBuf) -> Option<PathBuf> {
    if !path.is_file() {
        return None;
    }
    if path.is_relative() {
        std::env::current_dir().ok().map(|cwd| cwd.join(&path))
    } else {
        Some(path)
    }
}
