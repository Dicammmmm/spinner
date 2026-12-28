#[cfg(unix)]
pub mod unix_proc;
#[cfg(windows)]
pub mod windows_console;
#[cfg(windows)]
pub mod windows_display;
#[cfg(windows)]
pub mod windows_job;
#[cfg(windows)]
pub mod windows_shell;
#[cfg(windows)]
pub mod windows_shortcut;
#[cfg(windows)]
pub mod windows_smtc;
#[cfg(windows)]
mod windows_smtc_events;

use std::process::{Child, Command};

use spinner_core::state::DetectedOrientation;

#[cfg(windows)]
pub use windows_job::{JobObjectHandle, bind_child_to_kill_on_close_job};

pub fn validate_external_browser_url(raw: &str) -> Result<&str, String> {
    if raw.is_empty() {
        return Err("browser URL is empty".to_string());
    }
    if raw.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("browser URL contains disallowed control or whitespace characters".to_string());
    }
    let url = raw;
    if let Some(rest) = url.strip_prefix("https://") {
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        if host.is_empty() {
            return Err("https URL is missing host".to_string());
        }
        return Ok(url);
    }
    if url.starts_with("http://127.0.0.1:") || url.starts_with("http://[::1]:") {
        return Ok(url);
    }
    Err("only https:// and loopback http:// URLs may be opened in a browser".to_string())
}

pub fn open_browser_url(raw: &str) -> Result<(), String> {
    let url = validate_external_browser_url(raw)?;
    #[cfg(windows)]
    {
        windows_shell::open_url(url)
    }
    #[cfg(not(windows))]
    {
        open::that_detached(url).map_err(|e| format!("failed to open browser URL: {e}"))
    }
}

pub fn system_prefers_animations() -> bool {
    #[cfg(windows)]
    {
        windows_display::system_prefers_animations()
    }
    #[cfg(not(windows))]
    {
        true
    }
}

pub fn detect_monitor_orientation(
    viewport_width: u16,
    viewport_height: u16,
) -> DetectedOrientation {
    let scaled_h = u32::from(viewport_height).saturating_mul(2);
    let w = u32::from(viewport_width);
    if scaled_h > w {
        return DetectedOrientation::Vertical;
    }
    if w > scaled_h.saturating_add(16) {
        return DetectedOrientation::Horizontal;
    }
    #[cfg(windows)]
    if let Some(orientation) = windows_display::detect_monitor_orientation() {
        return orientation;
    }
    DetectedOrientation::Horizontal
}

pub fn is_pid_alive(pid: u32) -> bool {
    #[cfg(windows)]
    {
        windows_job::is_pid_alive(pid)
    }
    #[cfg(unix)]
    {
        unix_proc::is_pid_alive(pid)
    }
    #[cfg(not(any(windows, unix)))]
    {
        // Unsupported target cannot probe PID liveness.
        let _ = pid;
        false
    }
}

pub fn terminate_child(child: &mut Child) {
    #[cfg(target_os = "macos")]
    {
        unix_proc::terminate_graceful(child);
    }
    #[cfg(not(target_os = "macos"))]
    {
        // Best-effort child shutdown during Drop; process may have already exited.
        let _ = child.kill();
        // Reap exit status to avoid zombies; failure only occurs if already waited.
        let _ = child.wait();
    }
}

pub fn configure_linux_parent_death(cmd: &mut Command) {
    #[cfg(target_os = "linux")]
    unix_proc::configure_linux_parent_death(cmd);
    #[cfg(not(target_os = "linux"))]
    {
        // Parameter is only used on Linux targets.
        let _ = cmd;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_external_browser_url_allows_https_and_loopback_only() {
        assert!(validate_external_browser_url("https://open.spotify.com/track/123").is_ok());
        assert!(validate_external_browser_url("http://127.0.0.1:43821/callback").is_ok());
        assert!(validate_external_browser_url("http://[::1]:43821/callback").is_ok());
        assert!(validate_external_browser_url("http://example.com").is_err());
        assert!(validate_external_browser_url("file:///etc/passwd").is_err());
        assert!(validate_external_browser_url("javascript:alert(1)").is_err());
        assert!(validate_external_browser_url("https://open.spotify.com/\r\n").is_err());
    }
}
