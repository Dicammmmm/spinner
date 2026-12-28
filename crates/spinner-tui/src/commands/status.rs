use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use spinner_core::model::{ApiError, Device, PlayableItem, PlaybackState, PlaybackStatus};
use spinner_core::ports::Player;

use crate::soloist::SoloistPlayer;
use crate::soloist::discovery::read_live_ws_url;
use crate::soloist::version::{probe_version, resolve_soloist_binary};
use crate::spotify::auth::SpotifyAuth;
use crate::spotify::client::WebApiClient;
use crate::store::config::AppConfig;
use crate::store::keyring::KeyringTokenStore;

const INITIAL_STATE_TIMEOUT_MS: u64 = 2_500;

// Field names (`running`, `shuffle`) kept without `is_` for stable `--json` CLI output.
#[derive(Debug, Serialize)]
pub struct NowOutput {
    pub running: bool,
    pub status: String,
    pub item_type: Option<String>,
    pub name: Option<String>,
    pub subtitle: Option<String>,
    pub album_or_show: Option<String>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub shuffle: bool,
    pub repeat: String,
    pub volume_percent: u8,
    pub open_url: Option<String>,
}

impl NowOutput {
    pub fn idle() -> Self {
        Self {
            running: false,
            status: "idle".to_string(),
            item_type: None,
            name: None,
            subtitle: None,
            album_or_show: None,
            position_ms: 0,
            duration_ms: 0,
            shuffle: false,
            repeat: "off".to_string(),
            volume_percent: 0,
            open_url: None,
        }
    }
}

pub async fn run_now(config: &AppConfig, json: bool) -> Result<(), ApiError> {
    let mut soloist_running = false;
    let mut soloist_pb: Option<PlaybackState> = None;
    if let Ok(player) = SoloistPlayer::attach_existing().await {
        soloist_running = true;
        // Best-effort wait for initial state push; fall back to Web API or idle snapshot on timeout.
        let _ = player
            .wait_for_initial_state(Duration::from_millis(INITIAL_STATE_TIMEOUT_MS))
            .await;
        soloist_pb = player.playback_state().await?;
    }
    let output = if let Some(ref pb) = soloist_pb
        && pb.item.is_some()
    {
        build_now_output(pb)
    } else if let Some(web_pb) = fetch_web_playback_state(config).await
        && web_pb.item.is_some()
    {
        build_now_output(&web_pb)
    } else if soloist_running {
        build_now_output(&soloist_pb.unwrap_or_default())
    } else {
        NowOutput::idle()
    };
    print_now_output(&output, json);
    Ok(())
}

async fn fetch_web_playback_state(config: &AppConfig) -> Option<PlaybackState> {
    let cid = config.resolve_client_id()?;
    let store = KeyringTokenStore::from_platform().ok()?;
    let auth =
        Arc::new(SpotifyAuth::try_new(cid, config.auth.redirect_port, Arc::new(store)).ok()?);
    let client = WebApiClient::try_new(auth).ok()?;
    client.fetch_web_playback_state().await.ok().flatten()
}

fn build_now_output(pb: &PlaybackState) -> NowOutput {
    let (item_type, name, subtitle, album_or_show, duration_ms, open_url) = match &pb.item {
        Some(i) => {
            let kind = match i {
                PlayableItem::Track(_) => "track",
                PlayableItem::Episode(_) => "episode",
            };
            (
                Some(kind.to_string()),
                Some(i.name().to_string()),
                Some(i.subtitle()),
                Some(i.album_or_show_name().to_string()),
                i.duration_ms(),
                Some(i.external_url()),
            )
        }
        None => (None, None, None, None, 0, None),
    };
    let status = match pb.status {
        PlaybackStatus::Playing => "playing",
        PlaybackStatus::Paused => "paused",
        PlaybackStatus::Buffering => "buffering",
        PlaybackStatus::Idle => "idle",
    };
    NowOutput {
        running: true,
        status: status.to_string(),
        item_type,
        name,
        subtitle,
        album_or_show,
        position_ms: pb.position_ms,
        duration_ms,
        shuffle: pb.shuffle,
        repeat: format!("{:?}", pb.repeat).to_ascii_lowercase(),
        volume_percent: pb.volume_percent,
        open_url,
    }
}

fn print_now_output(output: &NowOutput, json: bool) {
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(output).unwrap_or_else(|_| "{}".to_string())
        );
    } else if !output.running {
        println!("spinner is not running.");
    } else if let Some(name) = &output.name {
        println!(
            "[{}] {} — {}",
            output.status,
            name,
            output.subtitle.as_deref().unwrap_or("")
        );
    } else {
        println!("[{}] Nothing playing.", output.status);
    }
}

#[derive(Debug, Serialize)]
pub struct DevicesOutput {
    pub soloist_binary: Option<String>,
    pub soloist_version: Option<String>,
    pub soloist_days_remaining: Option<i64>,
    pub soloist_ws_url: Option<String>,
    pub connect_devices: Vec<Device>,
}

pub async fn run_devices(config: &AppConfig, json: bool) -> Result<(), ApiError> {
    let bin = resolve_soloist_binary(config.playback.soloist_path.as_deref());
    let ver_info = bin.as_deref().and_then(probe_version);
    let ws_url = read_live_ws_url().await.map(|(_, url)| url);
    let connect_devices = fetch_connect_devices(config).await?;
    let out = DevicesOutput {
        soloist_binary: bin.map(|p| p.display().to_string()),
        soloist_version: ver_info.as_ref().map(|v| v.version.clone()),
        soloist_days_remaining: ver_info.as_ref().map(|v| v.days_remaining),
        soloist_ws_url: ws_url,
        connect_devices,
    };
    print_devices_output(&out, json);
    Ok(())
}

async fn fetch_connect_devices(config: &AppConfig) -> Result<Vec<Device>, ApiError> {
    let (Some(cid), Ok(store)) = (
        config.resolve_client_id(),
        KeyringTokenStore::from_platform(),
    ) else {
        return Ok(Vec::new());
    };
    let auth = Arc::new(SpotifyAuth::try_new(
        cid,
        config.auth.redirect_port,
        Arc::new(store),
    )?);
    let client = WebApiClient::try_new(auth)?;
    Ok(client.connect_devices().await.unwrap_or_default())
}

fn print_devices_output(out: &DevicesOutput, json: bool) {
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(out).unwrap_or_else(|_| "{}".to_string())
        );
        return;
    }
    println!(
        "Soloist: {} ({})",
        out.soloist_binary.as_deref().unwrap_or("not found"),
        out.soloist_ws_url.as_deref().unwrap_or("stopped")
    );
    if out.connect_devices.is_empty() {
        println!("Spotify Connect devices: none detected.");
        return;
    }
    println!("Spotify Connect devices:");
    for d in &out.connect_devices {
        let active = if d.is_active { " [active]" } else { "" };
        println!("  - {} ({}){active}", d.name, d.device_type);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn now_json_and_devices_json_serialize_clean_snapshots() {
        let val = serde_json::to_value(NowOutput::idle()).expect("serialize now");
        assert_eq!(val["running"], false);
        assert_eq!(val["status"], "idle");
        let devs = DevicesOutput {
            soloist_binary: Some("soloist.exe".to_string()),
            soloist_version: Some("2.1.1.4".to_string()),
            soloist_days_remaining: Some(85),
            soloist_ws_url: None,
            connect_devices: vec![],
        };
        let dv = serde_json::to_value(&devs).expect("serialize devices");
        assert_eq!(dv["soloist_version"], "2.1.1.4");
        assert_eq!(dv["soloist_days_remaining"], 85);
    }
}
