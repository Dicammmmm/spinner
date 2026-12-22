use crate::keybindings::BindableAction;
use crate::model::{Page, PlayableItem, QuotaBucket};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ActiveView {
    #[default]
    Liked,
    Playlists,
    Artists,
    Podcasts,
    Queue,
    Settings,
    Search,
}

impl ActiveView {
    pub fn tab_index(self) -> Option<usize> {
        match self {
            Self::Liked => Some(0),
            Self::Playlists => Some(1),
            Self::Artists => Some(2),
            Self::Podcasts => Some(3),
            Self::Queue => Some(4),
            Self::Settings => Some(5),
            Self::Search => None,
        }
    }

    pub fn pane_count(self) -> usize {
        match self {
            Self::Liked | Self::Queue => 1,
            Self::Playlists | Self::Podcasts | Self::Settings => 2,
            Self::Artists | Self::Search => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Liked => "Liked",
            Self::Playlists => "Playlists",
            Self::Artists => "Artists",
            Self::Podcasts => "Podcasts",
            Self::Queue => "Queue",
            Self::Settings => "Settings",
            Self::Search => "Search",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SearchBucket {
    #[default]
    TopMatch,
    Tracks,
    Artists,
    Albums,
    Playlists,
    Shows,
    Episodes,
}

impl SearchBucket {
    pub const ALL: [Self; 7] = [
        Self::TopMatch,
        Self::Tracks,
        Self::Artists,
        Self::Albums,
        Self::Playlists,
        Self::Shows,
        Self::Episodes,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::TopMatch => "Top Match",
            Self::Tracks => "Tracks",
            Self::Artists => "Artists",
            Self::Albums => "Albums",
            Self::Playlists => "Playlists",
            Self::Shows => "Shows",
            Self::Episodes => "Episodes",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum InputMode {
    #[default]
    Normal,
    Search,
    CaptureKey {
        action: BindableAction,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ModalState {
    #[default]
    None,
    Help,
    ItemInfo {
        scroll: u16,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LoadPhase {
    #[default]
    Idle,
    Loading,
    Loaded,
    LoadingMore,
}

impl LoadPhase {
    pub fn is_loaded(self) -> bool {
        matches!(self, Self::Loaded | Self::LoadingMore)
    }

    pub fn is_loading(self) -> bool {
        matches!(self, Self::Loading)
    }

    pub fn is_loading_more(self) -> bool {
        matches!(self, Self::LoadingMore)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PaneCursor {
    pub selected: usize,
    pub scroll: usize,
}

impl PaneCursor {
    pub fn reset(&mut self) {
        self.selected = 0;
        self.scroll = 0;
    }

    pub fn clamp(&mut self, len: usize) {
        if len == 0 {
            self.selected = 0;
            self.scroll = 0;
        } else if self.selected >= len {
            self.selected = len - 1;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistDetail {
    Idle,
    Loading,
    Loaded(Page<PlayableItem>),
    EditorialUnavailable,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum AuthStatus {
    #[default]
    Checking,
    LoggedOut,
    LoggingIn,
    Authenticated {
        days_since_authorized: i64,
    },
    Expired,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum SoloistStatus {
    #[default]
    Starting,
    Connected {
        device_name: String,
    },
    NotPaired,
    Expired(String),
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Banner {
    pub message: String,
    pub bucket: Option<QuotaBucket>,
    pub remaining_secs: Option<u64>,
    pub is_error: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayingContext {
    Liked {
        index: usize,
    },
    Playlist {
        playlist_id: String,
        playlist_uri: String,
        index: usize,
    },
    Album {
        album_id: String,
        album_uri: String,
        index: usize,
    },
    Show {
        show_id: String,
        index: usize,
    },
    SearchTracks {
        index: usize,
    },
    SearchEpisodes {
        index: usize,
    },
    Queue {
        index: usize,
    },
}

#[derive(Debug, Clone)]
pub enum SearchDrillState {
    Empty,
    Loading,
    EditorialUnavailable,
    Tracks {
        context_uri: Option<String>,
        title: String,
        items: Vec<PlayableItem>,
    },
}
