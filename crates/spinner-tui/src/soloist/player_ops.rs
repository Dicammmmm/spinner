use std::time::Duration;

use spinner_core::model::{ApiError, Device, PlayRequest, PlaybackState, QueueState, RepeatMode};
use spinner_core::ports::Player;

use crate::soloist::player::SoloistPlayer;
use crate::soloist::protocol_types::SoloistCommandInner;

impl Player for SoloistPlayer {
    async fn playback_state(&self) -> Result<Option<PlaybackState>, ApiError> {
        Ok(Some(self.state.read().await.clone()))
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
            // Opportunistic refresh; cached queue or Web API fallback is still returned.
            let _ = self.send(SoloistCommandInner::GetQueue);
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

    async fn play(&self, request: PlayRequest) -> Result<(), ApiError> {
        self.ensure_logged_in().await?;
        self.ensure_active().await?;
        let (uri, seek_ms) = match request {
            PlayRequest::Resume => (None, None),
            PlayRequest::Item { uri, position_ms } => (Some(uri), position_ms),
            PlayRequest::Context {
                offset_uri: Some(u),
                position_ms,
                ..
            } => (Some(u), position_ms),
            PlayRequest::Context {
                context_uri,
                position_ms,
                ..
            } => (Some(context_uri), position_ms),
        };
        self.send(SoloistCommandInner::Play { uri })?;
        if let Some(pos) = seek_ms.filter(|&ms| ms > 0) {
            tokio::time::sleep(Duration::from_millis(250)).await;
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
        self.state.write().await.position_ms = position_ms;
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

    async fn add_to_queue(&self, uri: &str) -> Result<(), ApiError> {
        self.ensure_logged_in().await?;
        self.ensure_active().await?;
        if uri.starts_with("spotify:episode:") {
            let client = self.web_client.as_ref().ok_or_else(|| {
                ApiError::PlayerUnavailable(
                    "Podcast episode queueing requires Spotify Web API sign-in.".to_string(),
                )
            })?;
            return client.queue_uri(uri).await;
        }
        self.send(SoloistCommandInner::AddToQueue {
            uri: uri.to_string(),
        })
    }
}
