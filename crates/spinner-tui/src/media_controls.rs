use spinner_core::model::{PlaybackRestrictions, PlaybackState, PlaybackStatus, RepeatMode};
use tokio::sync::mpsc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaControlEvent {
    Play,
    Pause,
    Stop,
    Next,
    Previous,
    Seek(u64),
    SetShuffle(bool),
    SetRepeat(RepeatMode),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaControlSnapshot {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub status: PlaybackStatus,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub restrictions: PlaybackRestrictions,
}

impl MediaControlSnapshot {
    pub fn from_playback(pb: &PlaybackState, now_unix_ms: u64) -> Self {
        let (title, artist, album, status, position_ms, duration_ms) = match &pb.item {
            Some(item) => (
                item.name().to_string(),
                item.subtitle(),
                item.album_or_show_name().to_string(),
                pb.status,
                pb.effective_position_ms(now_unix_ms),
                item.duration_ms(),
            ),
            None => (
                String::new(),
                String::new(),
                String::new(),
                PlaybackStatus::Idle,
                0,
                0,
            ),
        };
        Self {
            title,
            artist,
            album,
            status,
            position_ms,
            duration_ms,
            shuffle: pb.shuffle,
            repeat: pb.repeat,
            restrictions: pb.restrictions,
        }
    }
}

pub fn ms_to_timespan_ticks(ms: u64) -> i64 {
    i64::try_from(ms.saturating_mul(10_000)).unwrap_or(i64::MAX)
}

pub fn timespan_ticks_to_ms(ticks: i64) -> u64 {
    if ticks <= 0 {
        0
    } else {
        u64::try_from(ticks).unwrap_or(0) / 10_000
    }
}

pub fn should_push_snapshot(
    prev: Option<&MediaControlSnapshot>,
    next: &MediaControlSnapshot,
) -> bool {
    let Some(p) = prev else {
        return !next.title.is_empty() || next.status != PlaybackStatus::Idle;
    };
    if p.title != next.title
        || p.artist != next.artist
        || p.album != next.album
        || p.status != next.status
        || p.duration_ms != next.duration_ms
        || p.shuffle != next.shuffle
        || p.repeat != next.repeat
        || p.restrictions != next.restrictions
    {
        return true;
    }
    p.position_ms.abs_diff(next.position_ms) >= 2_000
}

pub struct OsMediaControls {
    #[cfg(target_os = "windows")]
    inner: Option<crate::platform::windows_smtc::WindowsSmtcHandle>,
    last_snapshot: Option<MediaControlSnapshot>,
}

impl OsMediaControls {
    pub fn start(enabled: bool, event_tx: mpsc::Sender<MediaControlEvent>) -> Self {
        if !enabled {
            return Self {
                #[cfg(target_os = "windows")]
                inner: None,
                last_snapshot: None,
            };
        }
        #[cfg(target_os = "windows")]
        {
            let inner = match crate::platform::windows_smtc::WindowsSmtcHandle::spawn(event_tx) {
                Ok(h) => {
                    tracing::info!("Windows SMTC media controls active");
                    Some(h)
                }
                Err(err) => {
                    tracing::warn!("Windows SMTC unavailable: {err}");
                    None
                }
            };
            Self {
                inner,
                last_snapshot: None,
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            // Media control events are only hooked on Windows SMTC currently.
            let _ = event_tx;
            Self {
                last_snapshot: None,
            }
        }
    }

    pub fn sync(&mut self, pb: &PlaybackState, now_unix_ms: u64) {
        let next = MediaControlSnapshot::from_playback(pb, now_unix_ms);
        if !should_push_snapshot(self.last_snapshot.as_ref(), &next) {
            return;
        }
        self.last_snapshot = Some(next.clone());
        #[cfg(target_os = "windows")]
        if let Some(handle) = &self.inner {
            handle.push(next);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_snap(pos_ms: u64) -> MediaControlSnapshot {
        MediaControlSnapshot {
            title: "Night Signal".to_string(),
            artist: "Test Artist".to_string(),
            album: "Test Album".to_string(),
            status: PlaybackStatus::Playing,
            position_ms: pos_ms,
            duration_ms: 200_000,
            shuffle: false,
            repeat: RepeatMode::Off,
            restrictions: PlaybackRestrictions::default(),
        }
    }

    #[test]
    fn timespan_conversion_roundtrips_milliseconds() {
        assert_eq!(ms_to_timespan_ticks(12_345), 123_450_000);
        assert_eq!(timespan_ticks_to_ms(123_450_000), 12_345);
        assert_eq!(timespan_ticks_to_ms(-50), 0);
    }

    #[test]
    fn should_push_snapshot_tracks_restrictions_and_throttles_ticks() {
        let s1 = sample_snap(10_000);
        assert!(should_push_snapshot(None, &s1));
        assert!(!should_push_snapshot(Some(&s1), &sample_snap(10_500)));
        assert!(should_push_snapshot(Some(&s1), &sample_snap(12_000)));
        let mut restricted = s1.clone();
        restricted.restrictions.set_disallows_skipping_next(true);
        assert!(should_push_snapshot(Some(&s1), &restricted));
    }
}
