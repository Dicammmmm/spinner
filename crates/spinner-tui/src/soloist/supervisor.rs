use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use spinner_core::model::ApiError;

use crate::soloist::discovery::{
    clear_stale_discovery_files, default_data_dir, read_discovery_ws_url, tcp_reachable,
};
use crate::soloist::version::{
    SOLOIST_DOWNLOADS_URL, SoloistMode, check_version_warning, classify_exit_code,
    resolve_soloist_binary,
};

pub struct SoloistProcess {
    child: Child,
    managed_data_dir: Option<PathBuf>,
    #[cfg(target_os = "windows")]
    _job: Option<crate::platform::JobObjectHandle>,
}

impl Drop for SoloistProcess {
    fn drop(&mut self) {
        crate::platform::terminate_child(&mut self.child);
        if let Some(dir) = &self.managed_data_dir {
            clear_stale_discovery_files(dir);
        }
    }
}

pub struct EnsureParams<'a> {
    pub configured_path: Option<&'a str>,
    pub device_name: &'a str,
    pub api_key: Option<&'a str>,
    pub mode: SoloistMode,
}

pub async fn ensure_running(
    params: EnsureParams<'_>,
) -> Result<(String, Option<SoloistProcess>, Option<String>), ApiError> {
    let data_dir = default_data_dir().ok_or_else(|| {
        ApiError::PlayerUnavailable("could not determine Soloist data directory".to_string())
    })?;
    if let Some(ws_url) = check_existing_daemon(&data_dir).await? {
        return Ok((ws_url, None, None));
    }
    if params.mode == SoloistMode::Attach {
        return Err(ApiError::PlayerUnavailable(
            "soloist_mode = \"attach\" is set, but no running Soloist instance with --ws was found."
                .to_string(),
        ));
    }
    let bin = resolve_soloist_binary(params.configured_path).ok_or_else(|| {
        ApiError::PlayerUnavailable(format!(
            "soloist.exe not found (checked config, SOLOIST_PATH, PATH, and %USERPROFILE%\\soloist.exe). Download at {SOLOIST_DOWNLOADS_URL}"
        ))
    })?;
    let warning = check_version_warning(&bin);
    let mut process = spawn_managed(&bin, &params, &data_dir)?;
    let ws_url = wait_for_ws(&mut process, &data_dir).await?;
    Ok((ws_url, Some(process), warning))
}

async fn check_existing_daemon(data_dir: &Path) -> Result<Option<String>, ApiError> {
    let Some(pid) = std::fs::read_to_string(data_dir.join("soloist.pid"))
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
    else {
        return Ok(None);
    };
    if crate::platform::is_pid_alive(pid) {
        if let Some((_, ws_url)) = read_discovery_ws_url(data_dir)
            && tcp_reachable(&ws_url).await
        {
            tracing::info!("attaching to running Soloist PID {pid}");
            return Ok(Some(ws_url));
        }
        return Err(ApiError::PlayerUnavailable(format!(
            "Another soloist.exe (PID {pid}) is already running without --ws. Stop it so spinner can manage soloist automatically, or run it with --ws 127.0.0.1:0."
        )));
    }
    tracing::info!("removing stale Soloist discovery files (dead PID {pid})");
    clear_stale_discovery_files(data_dir);
    Ok(None)
}

fn spawn_managed(
    bin: &Path,
    params: &EnsureParams<'_>,
    data_dir: &Path,
) -> Result<SoloistProcess, ApiError> {
    let mut cmd = Command::new(bin);
    cmd.arg("--device-name")
        .arg(params.device_name)
        .arg("--ws")
        .arg("127.0.0.1:0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    crate::platform::configure_linux_parent_death(&mut cmd);
    if let Some(key) = params.api_key.map(str::trim).filter(|s| !s.is_empty()) {
        cmd.arg("--api-key").arg(key);
    }
    let child = spawn_child_process(&mut cmd, bin)?;
    #[cfg(target_os = "windows")]
    let job = crate::platform::bind_child_to_kill_on_close_job(&child);
    Ok(SoloistProcess {
        child,
        managed_data_dir: Some(data_dir.to_path_buf()),
        #[cfg(target_os = "windows")]
        _job: job,
    })
}

fn spawn_child_process(cmd: &mut Command, bin: &Path) -> Result<std::process::Child, ApiError> {
    cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            ApiError::PlayerUnavailable(format!(
                "Access denied launching {} (os error 5) — antivirus/SmartScreen may have blocked it.",
                bin.display()
            ))
        } else {
            ApiError::PlayerUnavailable(format!("failed to spawn {}: {e}", bin.display()))
        }
    })
}

async fn wait_for_ws(process: &mut SoloistProcess, data_dir: &Path) -> Result<String, ApiError> {
    let child_pid = process.child.id();
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Ok(Some(status)) = process.child.try_wait() {
            return Err(classify_exit_code(status.code()));
        }
        if let Some((pid_opt, ws_url)) = read_discovery_ws_url(data_dir)
            && pid_opt.is_none_or(|p| p == child_pid)
            && tcp_reachable(&ws_url).await
        {
            tracing::info!("Soloist PID {child_pid} ready");
            return Ok(ws_url);
        }
        tokio::time::sleep(Duration::from_millis(120)).await;
    }
    Err(ApiError::PlayerUnavailable(
        "Soloist started but did not open its loopback WebSocket within 10s (--ws bind may have failed).".to_string(),
    ))
}
