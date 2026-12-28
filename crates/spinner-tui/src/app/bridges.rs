use std::sync::Arc;

use secrecy::ExposeSecret;
use spinner_core::model::ApiError;
use spinner_core::ports::TokenStore;
use spinner_core::reducer::Action;
use spinner_core::state::SoloistStatus;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;

use crate::app::AppEvent;
use crate::media_controls::MediaControlEvent;
use crate::soloist::player::{SoloistNotification, SoloistPlayer, SoloistStartConfig};
use crate::soloist::version::SoloistMode;
use crate::spotify::client::WebApiClient;
use crate::store::config::AppConfig;
use crate::store::keyring::KeyringTokenStore;

pub(crate) fn spawn_smtc_bridge(
    tasks: &mut JoinSet<()>,
    mut smtc_rx: mpsc::Receiver<MediaControlEvent>,
    out: (mpsc::Sender<AppEvent>, watch::Receiver<bool>),
) {
    let (tx, mut shutdown) = out;
    tasks.spawn(async move {
        loop {
            tokio::select! {
                _ = shutdown.changed() => break,
                maybe_ev = smtc_rx.recv() => {
                    let Some(ev) = maybe_ev else { break };
                    let action = match ev {
                        MediaControlEvent::Play => Action::Play,
                        MediaControlEvent::Pause => Action::Pause,
                        MediaControlEvent::Stop => Action::Stop,
                        MediaControlEvent::Next => Action::NextTrack,
                        MediaControlEvent::Previous => Action::PrevTrack,
                        MediaControlEvent::Seek(ms) => Action::SeekTo(ms),
                        MediaControlEvent::SetShuffle(enabled) => Action::SetShuffle(enabled),
                        MediaControlEvent::SetRepeat(mode) => Action::SetRepeat(mode),
                    };
                    if tx.send(AppEvent::action(action)).await.is_err() {
                        break;
                    }
                }
            }
        }
    });
}

pub(crate) fn spawn_soloist_bridge(
    tasks: &mut JoinSet<()>,
    input: (mpsc::Receiver<SoloistNotification>, String),
    out: (mpsc::Sender<AppEvent>, watch::Receiver<bool>),
) {
    let (mut notify_rx, device_name) = input;
    let (tx, mut shutdown) = out;
    tasks.spawn(async move {
        loop {
            tokio::select! {
                _ = shutdown.changed() => break,
                maybe_note = notify_rx.recv() => {
                    let Some(note) = maybe_note else { break };
                    let action = match note {
                        SoloistNotification::Patch { patch, now_unix_ms } => {
                            Action::PlaybackPatched { patch, now_unix_ms }
                        }
                        SoloistNotification::QueueUpdated(q) => Action::QueueLoaded(*q),
                        SoloistNotification::AuthChanged { logged_in } => {
                            let status = if logged_in {
                                SoloistStatus::Connected { device_name: device_name.clone() }
                            } else {
                                SoloistStatus::Starting
                            };
                            Action::SoloistStatusUpdated(status)
                        }
                        SoloistNotification::Error(msg) => {
                            Action::ErrorOccurred(ApiError::PlayerUnavailable(msg))
                        }
                        SoloistNotification::Disconnected(msg) => {
                            Action::SoloistStatusUpdated(SoloistStatus::Error(msg))
                        }
                    };
                    if tx.send(AppEvent::action(action)).await.is_err() {
                        break;
                    }
                }
            }
        }
    });
}

pub(crate) fn spawn_soloist_startup(
    tasks: &mut JoinSet<()>,
    cfg_store: (&AppConfig, Option<Arc<KeyringTokenStore>>),
    handles: (
        Option<Arc<WebApiClient>>,
        mpsc::Sender<SoloistNotification>,
        mpsc::Sender<AppEvent>,
        watch::Receiver<bool>,
    ),
) {
    let (config, keyring_store) = cfg_store;
    let (web_client, notify_tx, tx, mut shutdown) = handles;
    let api_key = resolve_soloist_api_key(keyring_store.as_ref());
    let start_cfg_owned = (
        config.playback.soloist_path.clone(),
        config.playback.soloist_device_name.clone(),
        SoloistMode::from_config(&config.playback.soloist_mode),
    );
    tasks.spawn(async move {
        let (configured_path, device_name, mode) = start_cfg_owned;
        let start_cfg = SoloistStartConfig {
            configured_path: configured_path.as_deref(),
            device_name: device_name.clone(),
            api_key,
            mode,
            web_client,
            notify_tx: Some(notify_tx),
        };
        let start_result = tokio::select! {
            _ = shutdown.changed() => return,
            outcome = SoloistPlayer::start_managed(start_cfg) => outcome,
        };
        handle_soloist_start_result(start_result, device_name, tx).await;
    });
}

fn resolve_soloist_api_key(keyring_store: Option<&Arc<KeyringTokenStore>>) -> Option<String> {
    std::env::var("SOLOIST_API_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            keyring_store
                .and_then(|s| s.load_soloist_key().ok().flatten())
                .map(|secret| secret.expose_secret().to_string())
        })
}

async fn handle_soloist_start_result(
    start_result: Result<SoloistPlayer, ApiError>,
    device_name: String,
    tx: mpsc::Sender<AppEvent>,
) {
    match start_result {
        Ok(player) => {
            let p = Arc::new(player);
            if p.is_logged_in() {
                // Best-effort status push; receiver exits only on app quit.
                let _ = tx
                    .send(AppEvent::action(Action::SoloistStatusUpdated(
                        SoloistStatus::Connected { device_name },
                    )))
                    .await;
            }
            // Best-effort player handoff; receiver exits only on app quit.
            let _ = tx.send(AppEvent::SoloistConnected(p)).await;
        }
        Err(err) => {
            tracing::error!("Soloist startup failed: {err}");
            let status = soloist_error_status(&err);
            // Best-effort status push; receiver exits only on app quit.
            let _ = tx
                .send(AppEvent::action(Action::SoloistStatusUpdated(status)))
                .await;
            // Best-effort error push; receiver exits only on app quit.
            let _ = tx.send(AppEvent::action(Action::ErrorOccurred(err))).await;
        }
    }
}

fn soloist_error_status(err: &ApiError) -> SoloistStatus {
    match err {
        ApiError::SoloistExpired { message } => SoloistStatus::Expired(message.clone()),
        ApiError::SoloistNotPaired => SoloistStatus::NotPaired,
        other @ (ApiError::RateLimited { .. }
        | ApiError::QuotaExceeded { .. }
        | ApiError::InvalidGrant
        | ApiError::AuthCancelled
        | ApiError::AuthDenied(_)
        | ApiError::Unauthorized
        | ApiError::PremiumRequired
        | ApiError::InsufficientScope(_)
        | ApiError::Forbidden(_)
        | ApiError::EditorialPlaylistUnavailable
        | ApiError::NotFound
        | ApiError::SoloistCrash { .. }
        | ApiError::PlayerUnavailable(_)
        | ApiError::Config(_)
        | ApiError::Network(_)
        | ApiError::Decode(_)
        | ApiError::TokenStore(_)) => SoloistStatus::Error(other.to_string()),
    }
}
