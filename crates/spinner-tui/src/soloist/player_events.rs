use std::sync::Arc;
use std::time::Duration;

use futures::{SinkExt, StreamExt};
use spinner_core::model::{PlayableItem, PlaybackState, PlaybackStatus, QueueState};
use tokio::sync::{RwLock, mpsc, watch};
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::Message;

const WS_SEND_TIMEOUT: Duration = Duration::from_secs(3);

use crate::soloist::player::{SoloistNotification, now_unix_ms, schedule_deferred_queue_sync};
use crate::soloist::protocol_parse::event_to_patch;
use crate::soloist::protocol_types::{
    SoloistCommandEnvelope, SoloistCommandInner, SoloistEntityItem, SoloistEvent, SoloistQueueEntry,
};
use crate::spotify::client::WebApiClient;

pub(crate) struct ReaderCtx {
    pub state: Arc<RwLock<PlaybackState>>,
    pub queue: Arc<RwLock<Vec<PlayableItem>>>,
    pub web_client: Option<Arc<WebApiClient>>,
    pub notify_tx: Option<mpsc::Sender<SoloistNotification>>,
    pub cmd_tx: mpsc::Sender<SoloistCommandEnvelope>,
    pub logged_in_tx: watch::Sender<bool>,
    pub active_tx: watch::Sender<bool>,
    pub state_version_tx: watch::Sender<u64>,
    pub queue_version_tx: watch::Sender<u64>,
    pub shutdown_rx: watch::Receiver<bool>,
}

pub(crate) fn spawn_ws_writer<S>(
    mut sink: S,
    mut cmd_rx: mpsc::Receiver<SoloistCommandEnvelope>,
) -> JoinHandle<()>
where
    S: futures::Sink<Message> + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        while let Some(cmd) = cmd_rx.recv().await {
            if let Ok(json) = serde_json::to_string(&cmd) {
                let send_result =
                    tokio::time::timeout(WS_SEND_TIMEOUT, sink.send(Message::Text(json.into())))
                        .await;
                if !matches!(send_result, Ok(Ok(()))) {
                    break;
                }
            }
        }
    })
}

pub(crate) async fn run_reader_loop<S>(mut stream: S, ctx: ReaderCtx)
where
    S: futures::Stream<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let mut shutdown_rx = ctx.shutdown_rx.clone();
    let mut synced_after_auth = false;
    loop {
        let next_msg = tokio::select! {
            _ = shutdown_rx.changed() => break,
            item = stream.next() => item,
        };
        let Some(msg) = next_msg else {
            break;
        };
        match msg {
            Ok(Message::Text(text)) => handle_text_event(&ctx, &text, &mut synced_after_auth).await,
            Ok(Message::Close(_)) => {
                send_notify(
                    &ctx.notify_tx,
                    SoloistNotification::Disconnected("Soloist WebSocket closed".to_string()),
                );
                break;
            }
            Err(err) => {
                send_notify(
                    &ctx.notify_tx,
                    SoloistNotification::Disconnected(format!("Soloist WebSocket error: {err}")),
                );
                break;
            }
            Ok(Message::Binary(_) | Message::Ping(_) | Message::Pong(_) | Message::Frame(_)) => {}
        }
    }
}

fn send_notify(tx: &Option<mpsc::Sender<SoloistNotification>>, note: SoloistNotification) {
    if let Some(sender) = tx {
        // Non-blocking notification; UI loop drops excess updates rather than stalling WS reader.
        let _ = sender.try_send(note);
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "flat Soloist state-event patch routing"
)]
#[expect(
    clippy::cognitive_complexity,
    reason = "linear Soloist playback event routing and optimistic queue pop"
)]
async fn handle_text_event(ctx: &ReaderCtx, text: &str, synced_after_auth: &mut bool) {
    let Ok(event) = serde_json::from_str::<SoloistEvent>(text) else {
        tracing::debug!("unparsed Soloist event");
        return;
    };
    if let SoloistEvent::PlaybackState { .. }
    | SoloistEvent::PlaybackChanged { .. }
    | SoloistEvent::TrackChanged { .. }
    | SoloistEvent::ContextChanged { .. }
    | SoloistEvent::PositionSync { .. }
    | SoloistEvent::VolumeChanged { .. }
    | SoloistEvent::OptionsChanged { .. }
    | SoloistEvent::DeviceChanged { .. } = &event
    {
        if let SoloistEvent::PositionSync {
            position_ms, speed, ..
        } = &event
        {
            tracing::debug!(position_ms, speed, "received Soloist position_sync");
        }
        let ts_ms = now_unix_ms();
        let (maybe_patch, current_item) = {
            let mut guard = ctx.state.write().await;
            let patch = event_to_patch(&event, &guard, ts_ms);
            if let Some(ref p) = patch {
                guard.apply_patch(p, ts_ms);
            }
            // Ignore if watch receiver was dropped during shutdown.
            let _ = ctx.active_tx.send(guard.is_active);
            (patch, guard.item.clone())
        };
        if matches!(
            event,
            SoloistEvent::PlaybackState { .. }
                | SoloistEvent::PlaybackChanged { .. }
                | SoloistEvent::TrackChanged { .. }
        ) {
            let next_sv = ctx.state_version_tx.borrow().wrapping_add(1);
            // Ignore if all state-version receivers were dropped during shutdown.
            let _ = ctx.state_version_tx.send(next_sv);
        }
        if let Some(patch) = maybe_patch {
            send_notify(
                &ctx.notify_tx,
                SoloistNotification::Patch {
                    patch: Box::new(patch),
                    now_unix_ms: ts_ms,
                },
            );
        }
        if matches!(event, SoloistEvent::TrackChanged { .. })
            && let Some(ref cur) = current_item
        {
            optimistically_pop_started_track(ctx, cur).await;
        }
        if matches!(
            event,
            SoloistEvent::TrackChanged { .. } | SoloistEvent::ContextChanged { .. }
        ) {
            schedule_deferred_queue_sync(&ctx.queue_version_tx, &ctx.cmd_tx, &ctx.shutdown_rx);
        }
        return;
    }
    handle_control_event(ctx, event, synced_after_auth).await;
}

async fn optimistically_pop_started_track(ctx: &ReaderCtx, cur: &PlayableItem) {
    let updated = {
        let mut q = ctx.queue.write().await;
        if q.first().map(PlayableItem::uri) == Some(cur.uri()) {
            q.remove(0);
            Some(q.clone())
        } else {
            None
        }
    };
    if let Some(remaining) = updated {
        send_notify(
            &ctx.notify_tx,
            SoloistNotification::QueueUpdated(Box::new(QueueState {
                currently_playing: Some(cur.clone()),
                queue: remaining,
            })),
        );
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "flat exhaustive Soloist control event dispatch"
)]
async fn handle_control_event(ctx: &ReaderCtx, event: SoloistEvent, synced_after_auth: &mut bool) {
    match event {
        SoloistEvent::AuthState { logged_in } => {
            // Receiver may be dropped during shutdown.
            let _ = ctx.logged_in_tx.send(logged_in);
            if logged_in && !*synced_after_auth {
                *synced_after_auth = true;
                // Initial state sync; ignore if command queue is closed during teardown.
                let _ = ctx
                    .cmd_tx
                    .try_send(SoloistCommandEnvelope::new(SoloistCommandInner::GetState));
                // Initial queue sync; ignore if command queue is closed during teardown.
                let _ = ctx
                    .cmd_tx
                    .try_send(SoloistCommandEnvelope::new(SoloistCommandInner::GetQueue));
            } else if !logged_in {
                *synced_after_auth = false;
            }
            send_notify(
                &ctx.notify_tx,
                SoloistNotification::AuthChanged { logged_in },
            );
        }
        SoloistEvent::QueueChanged {
            upcoming,
            previous,
            items,
        } => {
            tracing::debug!(
                upcoming = upcoming.len(),
                previous = previous.len(),
                items = items.len(),
                "received Soloist queue_changed"
            );
            let mut parsed: Vec<PlayableItem> = if !upcoming.is_empty() {
                upcoming
                    .into_iter()
                    .filter_map(SoloistQueueEntry::into_playable_item)
                    .collect()
            } else {
                items
                    .into_iter()
                    .filter_map(SoloistEntityItem::into_playable_item)
                    .collect()
            };
            let (cur, is_playing) = {
                let st = ctx.state.read().await;
                (st.item.clone(), st.status == PlaybackStatus::Playing)
            };
            if parsed.is_empty()
                && is_playing
                && let Some(client) = &ctx.web_client
                && let Ok(web_q) = client.fetch_web_queue().await
                && !web_q.queue.is_empty()
            {
                parsed = web_q.queue;
            }
            *ctx.queue.write().await = parsed.clone();
            let next_ver = ctx.queue_version_tx.borrow().wrapping_add(1);
            // Ignore if all receivers were dropped during shutdown.
            let _ = ctx.queue_version_tx.send(next_ver);
            send_notify(
                &ctx.notify_tx,
                SoloistNotification::QueueUpdated(Box::new(QueueState {
                    currently_playing: cur,
                    queue: parsed,
                })),
            );
        }
        SoloistEvent::PlayRequestRejected { reason } => send_notify(
            &ctx.notify_tx,
            SoloistNotification::Error(
                reason.unwrap_or_else(|| "Playback request rejected by Soloist.".to_string()),
            ),
        ),
        SoloistEvent::ActivationRejected { reason } => send_notify(
            &ctx.notify_tx,
            SoloistNotification::Error(
                reason.unwrap_or_else(|| "Device activation rejected by Soloist.".to_string()),
            ),
        ),
        SoloistEvent::Error { message } => {
            send_notify(&ctx.notify_tx, SoloistNotification::Error(message))
        }
        SoloistEvent::CommandResult { .. }
        | SoloistEvent::Unknown
        | SoloistEvent::PlaybackState { .. }
        | SoloistEvent::PlaybackChanged { .. }
        | SoloistEvent::TrackChanged { .. }
        | SoloistEvent::ContextChanged { .. }
        | SoloistEvent::PositionSync { .. }
        | SoloistEvent::VolumeChanged { .. }
        | SoloistEvent::OptionsChanged { .. }
        | SoloistEvent::DeviceChanged { .. } => {}
    }
}
