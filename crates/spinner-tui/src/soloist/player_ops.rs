use std::time::Duration;

use spinner_core::model::{ApiError, Device, PlayRequest, PlaybackState, QueueState, RepeatMode};
use spinner_core::ports::Player;

use crate::soloist::player::{SoloistPlayer, now_unix_ms};
use crate::soloist::protocol_types::SoloistCommandInner;

const QUEUE_BUMP_WAIT_MS: u64 = 800;
const RESUME_SEEK_DELAY_MS: u64 = 250;
const UNSOLICITED_QUEUE_WAIT_MS: u64 = 500;
const FALLBACK_QUEUE_WAIT_MS: u64 = 700;

impl SoloistPlayer {
    async fn try_play_context_web(
        &self,
        context_uri: &str,
        opts: (Option<String>, Option<u64>, Option<bool>),
    ) -> Option<String> {
        let (offset_uri, position_ms, shuffle) = opts;
        if let Some(shuf) = shuffle {
            // Apply shuffle state strictly before starting context playback.
            let _ = self.send(SoloistCommandInner::SetShuffle { enabled: shuf });
            if let Some(client) = &self.web_client {
                // Best-effort Web API shuffle sync before starting context playback.
                let _ = client.set_shuffle_web(shuf).await;
            }
        }
        if let Some(client) = &self.web_client {
            match client
                .play_context(context_uri, (offset_uri.as_deref(), position_ms))
                .await
            {
                Ok(()) => return None,
                Err(err) => {
                    tracing::debug!("Web API play_context fallback to Soloist WS: {err}");
                }
            }
        }
        Some(if shuffle == Some(true) {
            context_uri.to_string()
        } else {
            offset_uri.unwrap_or_else(|| context_uri.to_string())
        })
    }

    async fn try_play_uris_web(
        &self,
        uris: &[String],
        opts: (Option<String>, Option<u64>, Option<bool>),
    ) -> Option<String> {
        let (offset_uri, position_ms, shuffle) = opts;
        if let Some(shuf) = shuffle {
            // Best-effort local shuffle sync before starting URI playback.
            let _ = self.send(SoloistCommandInner::SetShuffle { enabled: shuf });
            if let Some(client) = &self.web_client {
                // Best-effort Web API shuffle sync before starting URI playback.
                let _ = client.set_shuffle_web(shuf).await;
            }
        }
        if let Some(client) = &self.web_client {
            match client
                .play_uris(uris, (offset_uri.as_deref(), position_ms))
                .await
            {
                Ok(()) => return None,
                Err(err) => {
                    tracing::debug!("Web API play_uris fallback to Soloist WS: {err}");
                }
            }
        }
        offset_uri.or_else(|| uris.first().cloned())
    }
}

impl Player for SoloistPlayer {
    async fn playback_state(&self) -> Result<Option<PlaybackState>, ApiError> {
        let mut snap = self.state.read().await.clone();
        snap.position_ms = snap.effective_position_ms(now_unix_ms());
        Ok(Some(snap))
    }

    async fn devices(&self) -> Result<Vec<Device>, ApiError> {
        let is_active = *self.active_rx.borrow();
        let volume_percent = self.state.read().await.volume_percent;
        Ok(vec![Device {
            id: "soloist-local".to_string(),
            name: self.device_name.clone(),
            device_type: "Computer".to_string(),
            is_active,
            is_restricted: false,
            volume_percent: Some(volume_percent),
        }])
    }

    async fn queue(&self) -> Result<QueueState, ApiError> {
        if self.is_logged_in() {
            let prev = *self.queue_version_rx.borrow();
            // Request fresh queue from Soloist and await its live push briefly.
            let _ = self.send(SoloistCommandInner::GetQueue);
            // Timeout is non-fatal; fall back to cached or Web API queue below.
            let _ = self
                .wait_for_queue_bump(prev, Duration::from_millis(QUEUE_BUMP_WAIT_MS))
                .await;
        }
        let items = self.queue.read().await.clone();
        if !items.is_empty() {
            return Ok(QueueState {
                currently_playing: self.state.read().await.item.clone(),
                queue: items,
            });
        }
        if let Some(client) = &self.web_client
            && let Ok(web_q) = client.fetch_web_queue().await
        {
            return Ok(web_q);
        }
        Ok(QueueState {
            currently_playing: self.state.read().await.item.clone(),
            queue: items,
        })
    }

    #[expect(
        clippy::too_many_lines,
        reason = "flat PlayRequest variant dispatch with optional resume seek"
    )]
    async fn play(&self, request: PlayRequest) -> Result<(), ApiError> {
        self.ensure_logged_in().await?;
        self.ensure_active().await?;
        let (uri, seek_ms) = match request {
            PlayRequest::Resume => (None, None),
            PlayRequest::Item { uri, position_ms } => (Some(uri), position_ms),
            PlayRequest::Uris {
                uris,
                offset_uri,
                position_ms,
                shuffle,
            } => {
                if let Some(fallback_uri) = self
                    .try_play_uris_web(&uris, (offset_uri, position_ms, shuffle))
                    .await
                {
                    (Some(fallback_uri), position_ms)
                } else {
                    return Ok(());
                }
            }
            PlayRequest::Context {
                context_uri,
                offset_uri,
                position_ms,
                shuffle,
            } => {
                if let Some(fallback_uri) = self
                    .try_play_context_web(&context_uri, (offset_uri, position_ms, shuffle))
                    .await
                {
                    (Some(fallback_uri), position_ms)
                } else {
                    return Ok(());
                }
            }
        };
        self.send(SoloistCommandInner::Play { uri })?;
        if let Some(pos) = seek_ms.filter(|&ms| ms > 0) {
            tokio::time::sleep(Duration::from_millis(RESUME_SEEK_DELAY_MS)).await;
            // Follow-up resume seek is best-effort after starting playback.
            let _ = self.send(SoloistCommandInner::Seek { position_ms: pos });
        }
        Ok(())
    }

    async fn pause(&self) -> Result<(), ApiError> {
        self.ensure_logged_in().await?;
        self.send(SoloistCommandInner::Pause)
    }

    async fn next_track(&self) -> Result<(), ApiError> {
        self.ensure_logged_in().await?;
        self.send(SoloistCommandInner::SkipNext)
    }

    async fn prev_track(&self) -> Result<(), ApiError> {
        self.ensure_logged_in().await?;
        self.send(SoloistCommandInner::SkipPrev)
    }

    async fn seek(&self, position_ms: u64) -> Result<(), ApiError> {
        self.ensure_logged_in().await?;
        self.send(SoloistCommandInner::Seek { position_ms })?;
        self.state
            .write()
            .await
            .reanchor_at(position_ms, now_unix_ms());
        tracing::debug!(position_ms, "sent Soloist seek");
        Ok(())
    }

    async fn set_volume(&self, percent: u8) -> Result<(), ApiError> {
        self.ensure_logged_in().await?;
        self.send(SoloistCommandInner::SetVolume {
            volume: percent.min(100),
        })
    }

    async fn set_shuffle(&self, enabled: bool) -> Result<(), ApiError> {
        self.ensure_logged_in().await?;
        self.send(SoloistCommandInner::SetShuffle { enabled })
    }

    async fn set_repeat(&self, mode: RepeatMode) -> Result<(), ApiError> {
        self.ensure_logged_in().await?;
        let current = self.state.read().await.repeat;
        if current == mode {
            return Ok(());
        }
        match (current, mode) {
            (RepeatMode::Track, RepeatMode::Off) => {
                self.send(SoloistCommandInner::SetRepeatTrack { enabled: false })?
            }
            (RepeatMode::Context, RepeatMode::Off) => {
                self.send(SoloistCommandInner::SetRepeatContext { enabled: false })?
            }
            (RepeatMode::Track, RepeatMode::Context) => {
                self.send(SoloistCommandInner::SetRepeatTrack { enabled: false })?;
                self.send(SoloistCommandInner::SetRepeatContext { enabled: true })?;
            }
            (RepeatMode::Context, RepeatMode::Track) => {
                self.send(SoloistCommandInner::SetRepeatContext { enabled: false })?;
                self.send(SoloistCommandInner::SetRepeatTrack { enabled: true })?;
            }
            (RepeatMode::Off, RepeatMode::Track) => {
                self.send(SoloistCommandInner::SetRepeatTrack { enabled: true })?
            }
            (RepeatMode::Off, RepeatMode::Context) => {
                self.send(SoloistCommandInner::SetRepeatContext { enabled: true })?
            }
            (RepeatMode::Off, RepeatMode::Off)
            | (RepeatMode::Context, RepeatMode::Context)
            | (RepeatMode::Track, RepeatMode::Track) => {}
        }
        self.state.write().await.repeat = mode;
        Ok(())
    }

    #[expect(
        clippy::cognitive_complexity,
        reason = "linear add-to-queue with unsolicited push wait and fallback"
    )]
    async fn add_to_queue(&self, uri: &str) -> Result<(), ApiError> {
        self.ensure_logged_in().await?;
        self.ensure_active().await?;
        let prev = *self.queue_version_rx.borrow();
        if uri.starts_with("spotify:episode:") {
            let client = self.web_client.as_ref().ok_or_else(|| {
                ApiError::PlayerUnavailable(
                    "Podcast episode queueing requires Spotify Web API sign-in.".to_string(),
                )
            })?;
            client.queue_uri(uri).await?;
        } else {
            self.send(SoloistCommandInner::AddToQueue {
                uri: uri.to_string(),
            })?;
        }
        // Wait briefly for Soloist's unsolicited QueueChanged push before requesting GetQueue,
        // avoiding a redundant GetQueue that can overwrite a full context queue with a smaller window.
        let mut updated = self
            .wait_for_queue_bump(prev, Duration::from_millis(UNSOLICITED_QUEUE_WAIT_MS))
            .await;
        if !updated {
            // Request explicit queue snapshot if unsolicited push did not arrive in time.
            let _ = self.send(SoloistCommandInner::GetQueue);
            updated = self
                .wait_for_queue_bump(prev, Duration::from_millis(FALLBACK_QUEUE_WAIT_MS))
                .await;
        }
        if !updated
            && let Some(client) = &self.web_client
            && let Ok(web_q) = client.fetch_web_queue().await
        {
            *self.queue.write().await = web_q.queue.clone();
            if let Some(tx) = &self.notify_tx {
                // Non-blocking UI notification; drop if UI channel is full/closed.
                let _ = tx.try_send(crate::soloist::player::SoloistNotification::QueueUpdated(
                    Box::new(web_q),
                ));
            }
        }
        Ok(())
    }
}
