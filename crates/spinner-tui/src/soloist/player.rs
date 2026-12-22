use std::sync::Arc;
use std::time::Duration;

use futures::{SinkExt, StreamExt};
use spinner_core::model::{ApiError, PlayableItem, PlaybackState, QueueState};
use tokio::sync::{RwLock, mpsc, watch};
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::Message;

use crate::soloist::discovery::read_live_ws_url;
use crate::soloist::player_events::{ReaderCtx, run_reader_loop};
use crate::soloist::protocol_types::{SoloistCommandEnvelope, SoloistCommandInner};
use crate::soloist::supervisor::{EnsureParams, SoloistProcess, ensure_running};
use crate::soloist::version::SoloistMode;
use crate::spotify::client::WebApiClient;

const WS_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const WS_SEND_TIMEOUT: Duration = Duration::from_secs(3);
const CMD_CHANNEL_CAP: usize = 64;

#[derive(Debug, Clone)]
pub enum SoloistNotification {
    StateUpdated(Box<PlaybackState>),
    QueueUpdated(Box<QueueState>),
    AuthChanged { logged_in: bool },
    Error(String),
    Disconnected(String),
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
    writer_task: JoinHandle<()>,
    reader_task: JoinHandle<()>,
    cmd_tx: mpsc::Sender<SoloistCommandEnvelope>,
    pub(crate) state: Arc<RwLock<PlaybackState>>,
    pub(crate) queue: Arc<RwLock<Vec<PlayableItem>>>,
    pub(crate) web_client: Option<Arc<WebApiClient>>,
    logged_in: watch::Receiver<bool>,
    pub(crate) active_rx: watch::Receiver<bool>,
    pub(crate) device_name: String,
    ws_url: String,
    pub expiry_warning: Option<String>,
}

impl Drop for SoloistPlayer {
    fn drop(&mut self) {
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

        let writer_task = spawn_ws_writer(sink, cmd_rx);
        let reader_ctx = ReaderCtx {
            state: Arc::clone(&state),
            queue: Arc::clone(&queue),
            notify_tx,
            cmd_tx: cmd_tx.clone(),
            logged_in_tx,
            active_tx,
        };
        let reader_task = tokio::spawn(run_reader_loop(stream, reader_ctx));
        let player = Self {
            _process: process,
            writer_task,
            reader_task,
            cmd_tx,
            state,
            queue,
            web_client,
            logged_in: logged_in_rx,
            active_rx,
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

fn spawn_ws_writer<S>(
    mut sink: S,
    mut cmd_rx: mpsc::Receiver<SoloistCommandEnvelope>,
) -> JoinHandle<()>
where
    S: futures::Sink<Message> + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        while let Some(cmd) = cmd_rx.recv().await {
            if let Ok(json) = serde_json::to_string(&cmd) {
                let res =
                    tokio::time::timeout(WS_SEND_TIMEOUT, sink.send(Message::Text(json.into())))
                        .await;
                if !matches!(res, Ok(Ok(()))) {
                    break;
                }
            }
        }
    })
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
        let waited = tokio::time::timeout(Duration::from_millis(4000), async {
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
        let _ = tokio::time::timeout(Duration::from_secs(2), async {
            while rx.changed().await.is_ok() {
                if *rx.borrow() {
                    break;
                }
            }
        })
        .await;
        Ok(())
    }
}
