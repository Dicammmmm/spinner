use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use spinner_core::model::{ApiError, PlayableItem, PlaybackPatch, PlaybackState, QueueState};
use tokio::sync::{RwLock, mpsc, watch};
use tokio::task::JoinHandle;

use crate::soloist::discovery::read_live_ws_url;
use crate::soloist::player_events::{ReaderCtx, run_reader_loop, spawn_ws_writer};
use crate::soloist::protocol_types::{SoloistCommandEnvelope, SoloistCommandInner};
use crate::soloist::supervisor::{EnsureParams, SoloistProcess, ensure_running};
use crate::soloist::version::SoloistMode;
use crate::spotify::client::WebApiClient;

const WS_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const AUTH_WAIT_TIMEOUT_MS: u64 = 4_000;
const ACTIVATE_WAIT_TIMEOUT_SECS: u64 = 2;
const DEFERRED_QUEUE_SYNC_MS: u64 = 350;
const CMD_CHANNEL_CAP: usize = 64;

#[derive(Debug, Clone)]
pub enum SoloistNotification {
    Patch {
        patch: Box<PlaybackPatch>,
        now_unix_ms: u64,
    },
    QueueUpdated(Box<QueueState>),
    AuthChanged {
        logged_in: bool,
    },
    Error(String),
    Disconnected(String),
}

pub fn now_unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

pub type ConnectExtras = (
    Option<SoloistProcess>,
    Option<String>,
    Option<Arc<WebApiClient>>,
    Option<mpsc::Sender<SoloistNotification>>,
);

pub struct SoloistStartConfig<'a> {
    pub configured_path: Option<&'a str>,
    pub device_name: String,
    pub api_key: Option<String>,
    pub mode: SoloistMode,
    pub web_client: Option<Arc<WebApiClient>>,
    pub notify_tx: Option<mpsc::Sender<SoloistNotification>>,
}

pub struct SoloistPlayer {
    _process: Option<SoloistProcess>,
    shutdown_tx: watch::Sender<bool>,
    writer_task: JoinHandle<()>,
    reader_task: JoinHandle<()>,
    cmd_tx: mpsc::Sender<SoloistCommandEnvelope>,
    pub(crate) state: Arc<RwLock<PlaybackState>>,
    pub(crate) queue: Arc<RwLock<Vec<PlayableItem>>>,
    pub(crate) web_client: Option<Arc<WebApiClient>>,
    pub(crate) notify_tx: Option<mpsc::Sender<SoloistNotification>>,
    logged_in: watch::Receiver<bool>,
    pub(crate) active_rx: watch::Receiver<bool>,
    pub(crate) state_version_rx: watch::Receiver<u64>,
    pub(crate) queue_version_rx: watch::Receiver<u64>,
    pub(crate) device_name: String,
    ws_url: String,
    pub expiry_warning: Option<String>,
}

impl Drop for SoloistPlayer {
    fn drop(&mut self) {
        // Signal cooperative shutdown to reader and deferred sync tasks before aborting.
        let _ = self.shutdown_tx.send(true);
        self.writer_task.abort();
        self.reader_task.abort();
    }
}

impl SoloistPlayer {
    pub async fn start_managed(cfg: SoloistStartConfig<'_>) -> Result<Self, ApiError> {
        let params = EnsureParams {
            configured_path: cfg.configured_path,
            device_name: &cfg.device_name,
            api_key: cfg.api_key.as_deref(),
            mode: cfg.mode,
        };
        let (ws_url, process, expiry_warning) = ensure_running(params).await?;
        Self::connect_ws(
            ws_url,
            cfg.device_name,
            (process, expiry_warning, cfg.web_client, cfg.notify_tx),
        )
        .await
    }

    pub async fn attach_existing() -> Result<Self, ApiError> {
        let (_, ws_url) = read_live_ws_url()
            .await
            .ok_or_else(|| ApiError::PlayerUnavailable("Soloist is not running.".to_string()))?;
        Self::connect_ws(ws_url, "spinner".to_string(), (None, None, None, None)).await
    }

    #[expect(
        clippy::too_many_lines,
        reason = "straight-line WebSocket stream setup and reader/writer spawn"
    )]
    pub async fn connect_ws(
        ws_url: String,
        device_name: String,
        extras: ConnectExtras,
    ) -> Result<Self, ApiError> {
        let (process, expiry_warning, web_client, notify_tx) = extras;
        let ws_stream = open_ws_stream(&ws_url).await?;
        let (sink, stream) = ws_stream.split();
        let (cmd_tx, cmd_rx) = mpsc::channel::<SoloistCommandEnvelope>(CMD_CHANNEL_CAP);
        let state = Arc::new(RwLock::new(PlaybackState {
            device_name: device_name.clone(),
            ..PlaybackState::default()
        }));
        let queue = Arc::new(RwLock::new(Vec::new()));
        let (logged_in_tx, logged_in_rx) = watch::channel(false);
        let (active_tx, active_rx) = watch::channel(false);
        let (state_version_tx, state_version_rx) = watch::channel(0u64);
        let (queue_version_tx, queue_version_rx) = watch::channel(0u64);
        let (shutdown_tx, shutdown_rx) = watch::channel(false);

        let writer_task = spawn_ws_writer(sink, cmd_rx);
        let reader_ctx = ReaderCtx {
            state: Arc::clone(&state),
            queue: Arc::clone(&queue),
            web_client: web_client.clone(),
            notify_tx: notify_tx.clone(),
            cmd_tx: cmd_tx.clone(),
            logged_in_tx,
            active_tx,
            state_version_tx,
            queue_version_tx,
            shutdown_rx,
        };
        let reader_task = tokio::spawn(run_reader_loop(stream, reader_ctx));
        let player = Self {
            _process: process,
            shutdown_tx,
            writer_task,
            reader_task,
            cmd_tx,
            state,
            queue,
            web_client,
            notify_tx,
            logged_in: logged_in_rx,
            active_rx,
            state_version_rx,
            queue_version_rx,
            device_name,
            ws_url,
            expiry_warning,
        };
        player.send(SoloistCommandInner::GetAuthState)?;
        Ok(player)
    }

    pub fn ws_url(&self) -> &str {
        &self.ws_url
    }
}

pub(crate) fn schedule_deferred_queue_sync(
    queue_version_tx: &watch::Sender<u64>,
    cmd_tx: &mpsc::Sender<SoloistCommandEnvelope>,
    shutdown_rx: &watch::Receiver<bool>,
) {
    let ver_before = *queue_version_tx.borrow();
    let ver_rx = queue_version_tx.subscribe();
    let cmd_tx = cmd_tx.clone();
    let mut shutdown_rx = shutdown_rx.clone();
    tokio::spawn(async move {
        tokio::select! {
            _ = shutdown_rx.changed() => return,
            () = tokio::time::sleep(Duration::from_millis(DEFERRED_QUEUE_SYNC_MS)) => {}
        }
        if *ver_rx.borrow() == ver_before {
            // Best-effort deferred queue refresh; ignore if command channel is full or closed.
            let _ = cmd_tx.try_send(SoloistCommandEnvelope::new(SoloistCommandInner::GetQueue));
        }
    });
}

async fn open_ws_stream(
    ws_url: &str,
) -> Result<
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
    ApiError,
> {
    let (ws_stream, _) =
        tokio::time::timeout(WS_CONNECT_TIMEOUT, tokio_tungstenite::connect_async(ws_url))
            .await
            .map_err(|_| {
                ApiError::PlayerUnavailable("timed out connecting to Soloist WebSocket".to_string())
            })?
            .map_err(|e| {
                ApiError::PlayerUnavailable(format!("failed to connect to Soloist WebSocket: {e}"))
            })?;
    Ok(ws_stream)
}

impl SoloistPlayer {
    pub fn is_logged_in(&self) -> bool {
        *self.logged_in.borrow()
    }

    pub(crate) fn send(&self, inner: SoloistCommandInner) -> Result<(), ApiError> {
        self.cmd_tx
            .try_send(SoloistCommandEnvelope::new(inner))
            .map_err(|_| {
                ApiError::PlayerUnavailable("Soloist command queue full or closed".to_string())
            })
    }

    pub(crate) async fn ensure_logged_in(&self) -> Result<(), ApiError> {
        if *self.logged_in.borrow() {
            return Ok(());
        }
        let mut rx = self.logged_in.clone();
        let waited = tokio::time::timeout(Duration::from_millis(AUTH_WAIT_TIMEOUT_MS), async {
            while rx.changed().await.is_ok() {
                if *rx.borrow() {
                    return true;
                }
            }
            false
        })
        .await;
        if matches!(waited, Ok(true)) || *self.logged_in.borrow() {
            Ok(())
        } else {
            Err(ApiError::SoloistNotPaired)
        }
    }

    pub(crate) async fn ensure_active(&self) -> Result<(), ApiError> {
        if *self.active_rx.borrow() {
            return Ok(());
        }
        self.send(SoloistCommandInner::Activate)?;
        let mut rx = self.active_rx.clone();
        // Activation may complete asynchronously or time out if device is unavailable.
        let _ = tokio::time::timeout(Duration::from_secs(ACTIVATE_WAIT_TIMEOUT_SECS), async {
            while rx.changed().await.is_ok() {
                if *rx.borrow() {
                    break;
                }
            }
        })
        .await;
        Ok(())
    }

    pub async fn wait_for_initial_state(&self, timeout: Duration) -> bool {
        if *self.state_version_rx.borrow() > 0 {
            return true;
        }
        let mut rx = self.state_version_rx.clone();
        matches!(
            tokio::time::timeout(timeout, async {
                while rx.changed().await.is_ok() {
                    if *rx.borrow() > 0 {
                        return true;
                    }
                }
                false
            })
            .await,
            Ok(true)
        )
    }

    pub(crate) async fn wait_for_queue_bump(&self, prev: u64, timeout: Duration) -> bool {
        if *self.queue_version_rx.borrow() > prev {
            return true;
        }
        let mut rx = self.queue_version_rx.clone();
        matches!(
            tokio::time::timeout(timeout, async {
                while rx.changed().await.is_ok() {
                    if *rx.borrow() > prev {
                        return true;
                    }
                }
                false
            })
            .await,
            Ok(true)
        )
    }
}
