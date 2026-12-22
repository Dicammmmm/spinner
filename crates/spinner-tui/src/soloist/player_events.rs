use std::sync::Arc;

use futures::StreamExt;
use spinner_core::model::{PlayableItem, PlaybackState, QueueState};
use tokio::sync::{RwLock, mpsc, watch};
use tokio_tungstenite::tungstenite::Message;

use crate::soloist::player::SoloistNotification;
use crate::soloist::protocol_parse::apply_event_to_state;
use crate::soloist::protocol_types::{
    SoloistCommandEnvelope, SoloistCommandInner, SoloistEntityItem, SoloistEvent,
};

pub(crate) struct ReaderCtx {
    pub state: Arc<RwLock<PlaybackState>>,
    pub queue: Arc<RwLock<Vec<PlayableItem>>>,
    pub notify_tx: Option<mpsc::Sender<SoloistNotification>>,
    pub cmd_tx: mpsc::Sender<SoloistCommandEnvelope>,
    pub logged_in_tx: watch::Sender<bool>,
    pub active_tx: watch::Sender<bool>,
}

pub(crate) async fn run_reader_loop<S>(mut stream: S, ctx: ReaderCtx)
where
    S: futures::Stream<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let mut synced_after_auth = false;
    while let Some(msg) = stream.next().await {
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
        let updated = {
            let mut guard = ctx.state.write().await;
            apply_event_to_state(&mut guard, &event);
            // Ignore if watch receiver was dropped during shutdown.
            let _ = ctx.active_tx.send(guard.is_active);
            guard.clone()
        };
        send_notify(
            &ctx.notify_tx,
            SoloistNotification::StateUpdated(Box::new(updated)),
        );
        return;
    }
    handle_control_event(ctx, event, synced_after_auth).await;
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
        SoloistEvent::QueueChanged { items } => {
            let parsed: Vec<PlayableItem> = items
                .into_iter()
                .filter_map(SoloistEntityItem::into_playable_item)
                .collect();
            let cur = ctx.state.read().await.item.clone();
            *ctx.queue.write().await = parsed.clone();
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
