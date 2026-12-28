use secrecy::SecretString;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaybackStatus {
    #[default]
    Idle,
    Buffering,
    Playing,
    Paused,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepeatMode {
    #[default]
    Off,
    Context,
    Track,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Context,
            Self::Context => Self::Track,
            Self::Track => Self::Off,
        }
    }
}

const DISALLOW_SEEKING: u8 = 1 << 0;
const DISALLOW_SKIP_NEXT: u8 = 1 << 1;
const DISALLOW_SKIP_PREV: u8 = 1 << 2;
const DISALLOW_TOGGLE_SHUFFLE: u8 = 1 << 3;
const DISALLOW_REPEAT_CONTEXT: u8 = 1 << 4;
const DISALLOW_REPEAT_TRACK: u8 = 1 << 5;
const DISALLOW_PAUSING: u8 = 1 << 6;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaybackRestrictions(u8);

impl PlaybackRestrictions {
    pub const fn allow_all() -> Self {
        Self(0)
    }

    fn set_flag(&mut self, bit: u8, disallowed: bool) {
        if disallowed {
            self.0 |= bit;
        } else {
            self.0 &= !bit;
        }
    }

    pub const fn disallows_seeking(self) -> bool {
        (self.0 & DISALLOW_SEEKING) != 0
    }

    pub const fn can_seek(self) -> bool {
        !self.disallows_seeking()
    }

    pub fn set_disallows_seeking(&mut self, disallowed: bool) {
        self.set_flag(DISALLOW_SEEKING, disallowed);
    }

    pub const fn disallows_skipping_next(self) -> bool {
        (self.0 & DISALLOW_SKIP_NEXT) != 0
    }

    pub const fn can_skip_next(self) -> bool {
        !self.disallows_skipping_next()
    }

    pub fn set_disallows_skipping_next(&mut self, disallowed: bool) {
        self.set_flag(DISALLOW_SKIP_NEXT, disallowed);
    }

    pub const fn disallows_skipping_prev(self) -> bool {
        (self.0 & DISALLOW_SKIP_PREV) != 0
    }

    pub const fn can_skip_prev(self) -> bool {
        !self.disallows_skipping_prev()
    }

    pub fn set_disallows_skipping_prev(&mut self, disallowed: bool) {
        self.set_flag(DISALLOW_SKIP_PREV, disallowed);
    }

    pub const fn disallows_toggling_shuffle(self) -> bool {
        (self.0 & DISALLOW_TOGGLE_SHUFFLE) != 0
    }

    pub const fn can_toggle_shuffle(self) -> bool {
        !self.disallows_toggling_shuffle()
    }

    pub fn set_disallows_toggling_shuffle(&mut self, disallowed: bool) {
        self.set_flag(DISALLOW_TOGGLE_SHUFFLE, disallowed);
    }

    pub const fn disallows_toggling_repeat_context(self) -> bool {
        (self.0 & DISALLOW_REPEAT_CONTEXT) != 0
    }

    pub const fn can_toggle_repeat_context(self) -> bool {
        !self.disallows_toggling_repeat_context()
    }

    pub fn set_disallows_toggling_repeat_context(&mut self, disallowed: bool) {
        self.set_flag(DISALLOW_REPEAT_CONTEXT, disallowed);
    }

    pub const fn disallows_toggling_repeat_track(self) -> bool {
        (self.0 & DISALLOW_REPEAT_TRACK) != 0
    }

    pub const fn can_toggle_repeat_track(self) -> bool {
        !self.disallows_toggling_repeat_track()
    }

    pub fn set_disallows_toggling_repeat_track(&mut self, disallowed: bool) {
        self.set_flag(DISALLOW_REPEAT_TRACK, disallowed);
    }

    pub const fn disallows_pausing(self) -> bool {
        (self.0 & DISALLOW_PAUSING) != 0
    }

    pub const fn can_pause(self) -> bool {
        !self.disallows_pausing()
    }

    pub fn set_disallows_pausing(&mut self, disallowed: bool) {
        self.set_flag(DISALLOW_PAUSING, disallowed);
    }
}

const DEFAULT_VOLUME_PERCENT: u8 = 50;
const SECS_PER_DAY: i64 = 86_400;
const SECS_PER_HOUR: i64 = 3_600;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaybackState {
    pub item: Option<crate::model::PlayableItem>,
    pub context_uri: Option<String>,
    pub status: PlaybackStatus,
    pub position_ms: u64,
    pub position_anchor_unix_ms: Option<u64>,
    pub speed: f64,
    pub volume_percent: u8,
    // Kept as `shuffle` (without `is_`) for serialized wire/CLI JSON compatibility.
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub is_active: bool,
    pub device_name: String,
    #[serde(default)]
    pub restrictions: PlaybackRestrictions,
}

impl PlaybackState {
    pub fn duration_ms(&self) -> u64 {
        self.item
            .as_ref()
            .map(crate::model::PlayableItem::duration_ms)
            .unwrap_or(0)
    }
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            item: None,
            context_uri: None,
            status: PlaybackStatus::Idle,
            position_ms: 0,
            position_anchor_unix_ms: None,
            speed: 1.0,
            volume_percent: DEFAULT_VOLUME_PERCENT,
            shuffle: false,
            repeat: RepeatMode::Off,
            is_active: false,
            device_name: String::new(),
            restrictions: PlaybackRestrictions::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayRequest {
    Resume,
    Item {
        uri: String,
        position_ms: Option<u64>,
    },
    Uris {
        uris: Vec<String>,
        offset_uri: Option<String>,
        position_ms: Option<u64>,
        #[serde(default)]
        shuffle: Option<bool>,
    },
    Context {
        context_uri: String,
        offset_uri: Option<String>,
        position_ms: Option<u64>,
        #[serde(default)]
        shuffle: Option<bool>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub device_type: String,
    pub is_active: bool,
    pub is_restricted: bool,
    pub volume_percent: Option<u8>,
}

#[derive(Debug, Clone)]
pub struct StoredTokens {
    pub access_token: SecretString,
    pub refresh_token: SecretString,
    pub expires_at_unix: i64,
    pub authorized_at_unix: i64,
    pub scopes: Vec<String>,
}

impl StoredTokens {
    pub fn is_expired_at(&self, now_unix: i64, buffer_secs: i64) -> bool {
        now_unix.saturating_add(buffer_secs) >= self.expires_at_unix
    }

    pub fn days_since_authorized(&self, now_unix: i64) -> i64 {
        now_unix.saturating_sub(self.authorized_at_unix).max(0) / SECS_PER_DAY
    }

    pub fn hours_since_authorized(&self, now_unix: i64) -> i64 {
        now_unix.saturating_sub(self.authorized_at_unix).max(0) / SECS_PER_HOUR
    }
}
