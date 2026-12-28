use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum SoloistCommandInner {
    Play {
        #[serde(skip_serializing_if = "Option::is_none")]
        uri: Option<String>,
    },
    Pause,
    SkipNext,
    SkipPrev,
    Seek {
        position_ms: u64,
    },
    SetVolume {
        volume: u8,
    },
    SetShuffle {
        enabled: bool,
    },
    SetRepeatTrack {
        enabled: bool,
    },
    SetRepeatContext {
        enabled: bool,
    },
    AddToQueue {
        uri: String,
    },
    Activate,
    Deactivate,
    GetState,
    GetAuthState,
    GetQueue,
}

#[derive(Debug, Clone, Serialize)]
pub struct SoloistCommandEnvelope {
    #[serde(rename = "type")]
    pub msg_type: &'static str,
    #[serde(flatten)]
    pub inner: SoloistCommandInner,
}

impl SoloistCommandEnvelope {
    pub fn new(inner: SoloistCommandInner) -> Self {
        Self {
            msg_type: "command",
            inner,
        }
    }
}

pub(crate) fn default_speed() -> f64 {
    1.0
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SoloistOptions {
    #[serde(default)]
    pub shuffle: bool,
    #[serde(default)]
    pub repeat: String,
    #[serde(default)]
    pub playback_speed: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SoloistPosition {
    #[serde(default)]
    pub position_ms: u64,
    #[serde(default)]
    pub timestamp_ms: Option<u64>,
    #[serde(default = "default_speed")]
    pub speed: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum PositionField {
    Object(SoloistPosition),
    Flat(u64),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum SoloistActionEntry {
    Name(String),
    Object {
        #[serde(default, alias = "action", alias = "id")]
        name: String,
        #[serde(default)]
        step_ms: Option<u64>,
    },
}

impl SoloistActionEntry {
    pub fn action_name(&self) -> &str {
        match self {
            Self::Name(s) => s.as_str(),
            Self::Object { name, .. } => name.as_str(),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SoloistIdentity {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub explicit: bool,
    #[serde(default)]
    pub artists: Vec<SoloistNamedRef>,
    #[serde(default)]
    pub album: Option<SoloistNamedRef>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SoloistPlaybackMeta {
    #[serde(default)]
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SoloistNamedRef {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub uri: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SoloistEntityRefDecorations {
    #[serde(default)]
    pub identity: Option<SoloistIdentity>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SoloistEntityRef {
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub decorations: Option<SoloistEntityRefDecorations>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SoloistWrappedEntity {
    #[serde(default)]
    pub entity: Option<SoloistEntityRef>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SoloistDecorations {
    #[serde(default)]
    pub identity: Option<SoloistIdentity>,
    #[serde(default)]
    pub playback: Option<SoloistPlaybackMeta>,
    #[serde(default)]
    pub creators: Vec<SoloistWrappedEntity>,
    #[serde(default)]
    pub parent: Option<SoloistWrappedEntity>,
    #[serde(default)]
    pub artists: Vec<SoloistNamedRef>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SoloistEntityItem {
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub entity_type: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub explicit: bool,
    #[serde(default)]
    pub artists: Vec<SoloistNamedRef>,
    #[serde(default)]
    pub decorations: Option<SoloistDecorations>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SoloistQueueEntry {
    #[serde(default)]
    pub uid: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default, alias = "entity")]
    pub item: Option<SoloistEntityItem>,
    #[serde(flatten)]
    pub flat: SoloistEntityItem,
}

impl SoloistQueueEntry {
    pub fn into_playable_item(self) -> Option<spinner_core::model::PlayableItem> {
        self.item
            .and_then(SoloistEntityItem::into_playable_item)
            .or_else(|| self.flat.into_playable_item())
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SoloistEvent {
    AuthState {
        #[serde(default)]
        logged_in: bool,
    },
    PlaybackState {
        #[serde(default)]
        status: String,
        #[serde(default)]
        item: Option<SoloistEntityItem>,
        #[serde(default)]
        position: Option<PositionField>,
        #[serde(default)]
        position_ms: Option<u64>,
        #[serde(default)]
        volume: Option<u8>,
        #[serde(default)]
        is_active: Option<bool>,
        #[serde(default)]
        options: Option<SoloistOptions>,
        #[serde(default)]
        available_actions: Option<Vec<SoloistActionEntry>>,
    },
    PlaybackChanged {
        status: String,
    },
    TrackChanged {
        item: Option<SoloistEntityItem>,
    },
    ContextChanged {
        #[serde(default)]
        uri: Option<String>,
    },
    QueueChanged {
        #[serde(default, alias = "upcoming_tracks", alias = "queue")]
        upcoming: Vec<SoloistQueueEntry>,
        #[serde(default, alias = "previous_tracks")]
        previous: Vec<SoloistQueueEntry>,
        #[serde(default)]
        items: Vec<SoloistEntityItem>,
    },
    PositionSync {
        #[serde(alias = "position")]
        position_ms: u64,
        #[serde(default)]
        timestamp_ms: Option<u64>,
        #[serde(default = "default_speed")]
        speed: f64,
    },
    VolumeChanged {
        volume: u8,
    },
    OptionsChanged {
        options: SoloistOptions,
    },
    DeviceChanged {
        is_active: bool,
        #[serde(default)]
        device_name: Option<String>,
    },
    PlayRequestRejected {
        #[serde(default)]
        reason: Option<String>,
    },
    ActivationRejected {
        #[serde(default)]
        reason: Option<String>,
    },
    CommandResult {
        #[serde(default)]
        command: Option<String>,
    },
    Error {
        message: String,
    },
    #[serde(other)]
    Unknown,
}
