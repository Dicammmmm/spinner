use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn default_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("soloist").join("data"))
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|p| {
            PathBuf::from(p)
                .join("Library")
                .join("Application Support")
                .join("soloist")
        })
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("STATE_DIRECTORY")
            .map(|p| PathBuf::from(p).join("soloist"))
            .or_else(|| std::env::var_os("XDG_DATA_HOME").map(|p| PathBuf::from(p).join("soloist")))
            .or_else(|| {
                std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share/soloist"))
            })
    }
}

pub fn validate_loopback_ws_addr(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_start_matches('[').trim_end_matches(']');
    if trimmed.is_empty() {
        return Some("127.0.0.1".to_string());
    }
    let ip: IpAddr = trimmed.parse().ok()?;
    if !ip.is_loopback() {
        return None;
    }
    match ip {
        IpAddr::V4(v4) => Some(v4.to_string()),
        IpAddr::V6(v6) => Some(format!("[{v6}]")),
    }
}

pub fn read_discovery_ws_url(data_dir: &Path) -> Option<(Option<u32>, String)> {
    let port_str = std::fs::read_to_string(data_dir.join("ws.port")).ok()?;
    let port = port_str.trim().parse::<u16>().ok()?;
    if port == 0 {
        return None;
    }
    let raw_addr = std::fs::read_to_string(data_dir.join("ws.addr"))
        .ok()
        .unwrap_or_default();
    let host = validate_loopback_ws_addr(&raw_addr)?;
    let pid = std::fs::read_to_string(data_dir.join("soloist.pid"))
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok());
    Some((pid, format!("ws://{host}:{port}")))
}

pub async fn read_live_ws_url() -> Option<(Option<u32>, String)> {
    let data_dir = default_data_dir()?;
    let (pid, ws_url) = read_discovery_ws_url(&data_dir)?;
    if let Some(p) = pid
        && !crate::platform::is_pid_alive(p)
    {
        return None;
    }
    tcp_reachable(&ws_url).await.then_some((pid, ws_url))
}

pub fn clear_stale_discovery_files(data_dir: &Path) {
    for name in ["soloist.pid", "ws.addr", "ws.port"] {
        // Stale discovery files may already be absent.
        let _ = std::fs::remove_file(data_dir.join(name));
    }
}

pub async fn tcp_reachable(ws_url: &str) -> bool {
    let host_port = ws_url.strip_prefix("ws://").unwrap_or(ws_url);
    tokio::time::timeout(
        Duration::from_millis(350),
        tokio::net::TcpStream::connect(host_port),
    )
    .await
    .is_ok_and(|r| r.is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_rejects_non_loopback_ws_addr() {
        assert_eq!(
            validate_loopback_ws_addr("127.0.0.1"),
            Some("127.0.0.1".to_string())
        );
        assert_eq!(validate_loopback_ws_addr("::1"), Some("[::1]".to_string()));
        assert_eq!(
            validate_loopback_ws_addr("[::1]"),
            Some("[::1]".to_string())
        );
        assert_eq!(validate_loopback_ws_addr(""), Some("127.0.0.1".to_string()));
        assert_eq!(validate_loopback_ws_addr("0.0.0.0"), None);
        assert_eq!(validate_loopback_ws_addr("192.168.1.50"), None);
        assert_eq!(validate_loopback_ws_addr("evil.example.com"), None);
    }
}
