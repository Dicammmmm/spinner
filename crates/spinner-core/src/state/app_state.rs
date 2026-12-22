use std::collections::HashMap;
use std::ops::RangeInclusive;

use crate::model::{
    Album, Artist, CursorPage, Episode, Page, PlayableItem, PlaybackState, PlaybackStatus,
    PlaylistSummary, QueueState, QuotaBucket, SearchResults, Show, Track,
};
use crate::state::cache::BoundedMap;
use crate::state::display_opts::{DetectedOrientation, LayoutOrientationMode};
use crate::state::prefs::{PersistedSettings, UiPreferences};
use crate::state::themes::ThemeKind;
use crate::state::views::{
    ActiveView, AuthStatus, Banner, InputMode, LoadPhase, ModalState, PaneCursor, PlayingContext,
    PlaylistDetail, SearchBucket, SearchDrillState, SoloistStatus,
};

pub const SEARCH_DEBOUNCE_MS: u64 = 380;
pub const DOUBLE_CLICK_MS: u64 = 400;
pub const PAGINATION_LOOKAHEAD: usize = 10;
pub const SINGLE_PANE_THRESHOLD: u16 = 72;
pub const VERTICAL_SINGLE_PANE_HEIGHT: u16 = 16;
pub const VERTICAL_THREE_PANE_HEIGHT: u16 = 26;

const COLLECTION_CACHE_CAP: usize = 64;
const KNOWN_ITEMS_CAP: usize = 2000;

#[derive(Debug, Clone)]
pub struct AppState {
    pub should_quit: bool,
    pub auth_status: AuthStatus,
    pub soloist_status: SoloistStatus,
    pub active_view: ActiveView,
    pub input_mode: InputMode,
    pub modal: ModalState,
    pub prefs: UiPreferences,
    pub record_frame: usize,
    pub tick_count: u64,
    pub detected_orientation: DetectedOrientation,
    pub dequeued_uris: Vec<String>,
    pub viewport_width: u16,
    pub viewport_height: u16,
    pub focused_pane: usize,
    pub pane_cursors: [PaneCursor; 3],
    pub liked_page: Page<Track>,
    pub liked_phase: LoadPhase,
    pub playlists_page: Page<PlaylistSummary>,
    pub playlists_phase: LoadPhase,
    pub active_playlist_id: Option<String>,
    pub playlist_details: BoundedMap<String, PlaylistDetail>,
    pub playlist_items_phase: LoadPhase,
    pub artists_page: CursorPage<Artist>,
    pub artists_phase: LoadPhase,
    pub active_artist_id: Option<String>,
    pub artist_albums: BoundedMap<String, Page<Album>>,
    pub artist_albums_phase: LoadPhase,
    pub active_album_id: Option<String>,
    pub album_tracks: BoundedMap<String, Page<Track>>,
    pub album_tracks_phase: LoadPhase,
    pub shows_page: Page<Show>,
    pub shows_phase: LoadPhase,
    pub active_show_id: Option<String>,
    pub show_episodes: BoundedMap<String, Page<Episode>>,
    pub show_episodes_phase: LoadPhase,
    pub queue_state: QueueState,
    pub queue_phase: LoadPhase,
    pub search_query: String,
    pub search_seq: u64,
    pub search_debounce_ticks_left: Option<u8>,
    pub search_drill_seq: u64,
    pub drill_debounce_ticks_left: Option<u8>,
    pub search_results: SearchResults,
    pub search_phase: LoadPhase,
    pub search_bucket: SearchBucket,
    pub search_drill: SearchDrillState,
    pub search_cooldown_secs: Option<u64>,
    pub search_cooldown_msg: Option<String>,
    pub known_items_by_uri: BoundedMap<String, PlayableItem>,
    pub last_click: Option<(usize, usize, u64)>,
    pub playback: PlaybackState,
    pub playing_context: Option<PlayingContext>,
    pub last_track_progress_near_end: bool,
    pub pending_seek: Option<(u64, u64)>,
    pub bucket_cooldowns: HashMap<QuotaBucket, u64>,
    pub banner: Option<Banner>,
    pub status_line: Option<String>,
    pub refresh_warning: Option<String>,
    pub soloist_warning: Option<String>,
    pub now_ms: u64,
}

impl Default for AppState {
    #[expect(
        clippy::too_many_lines,
        reason = "explicit default initialization of flat AppState fields"
    )]
    fn default() -> Self {
        Self {
            should_quit: false,
            auth_status: AuthStatus::Checking,
            soloist_status: SoloistStatus::Starting,
            active_view: ActiveView::Liked,
            input_mode: InputMode::Normal,
            modal: ModalState::None,
            prefs: UiPreferences::default(),
            record_frame: 0,
            tick_count: 0,
            detected_orientation: DetectedOrientation::Horizontal,
            dequeued_uris: Vec::new(),
            viewport_width: 120,
            viewport_height: 36,
            focused_pane: 0,
            pane_cursors: [PaneCursor::default(); 3],
            liked_page: Page::default(),
            liked_phase: LoadPhase::Idle,
            playlists_page: Page::default(),
            playlists_phase: LoadPhase::Idle,
            active_playlist_id: None,
            playlist_details: BoundedMap::new(COLLECTION_CACHE_CAP),
            playlist_items_phase: LoadPhase::Idle,
            artists_page: CursorPage::default(),
            artists_phase: LoadPhase::Idle,
            active_artist_id: None,
            artist_albums: BoundedMap::new(COLLECTION_CACHE_CAP),
            artist_albums_phase: LoadPhase::Idle,
            active_album_id: None,
            album_tracks: BoundedMap::new(COLLECTION_CACHE_CAP),
            album_tracks_phase: LoadPhase::Idle,
            shows_page: Page::default(),
            shows_phase: LoadPhase::Idle,
            active_show_id: None,
            show_episodes: BoundedMap::new(COLLECTION_CACHE_CAP),
            show_episodes_phase: LoadPhase::Idle,
            queue_state: QueueState::default(),
            queue_phase: LoadPhase::Idle,
            search_query: String::new(),
            search_seq: 0,
            search_debounce_ticks_left: None,
            search_drill_seq: 0,
            drill_debounce_ticks_left: None,
            search_results: SearchResults::default(),
            search_phase: LoadPhase::Idle,
            search_bucket: SearchBucket::TopMatch,
            search_drill: SearchDrillState::Empty,
            search_cooldown_secs: None,
            search_cooldown_msg: None,
            known_items_by_uri: BoundedMap::new(KNOWN_ITEMS_CAP),
            last_click: None,
            playback: PlaybackState::default(),
            playing_context: None,
            last_track_progress_near_end: false,
            pending_seek: None,
            bucket_cooldowns: HashMap::new(),
            banner: None,
            status_line: None,
            refresh_warning: None,
            soloist_warning: None,
            now_ms: 0,
        }
    }
}

impl AppState {
    pub fn pane_count(&self) -> usize {
        self.active_view.pane_count()
    }

    pub fn effective_orientation(&self) -> DetectedOrientation {
        match self.prefs.layout_orientation_mode {
            LayoutOrientationMode::Auto => self.detected_orientation,
            LayoutOrientationMode::Horizontal => DetectedOrientation::Horizontal,
            LayoutOrientationMode::Vertical => DetectedOrientation::Vertical,
        }
    }

    pub fn persisted_settings(&self) -> PersistedSettings {
        PersistedSettings {
            theme: self.prefs.theme,
            record_style: self.prefs.record_style,
            animations: self.prefs.animations,
            layout_orientation: self.prefs.layout_orientation_mode,
            narrow_threshold: self.prefs.narrow_threshold,
            ascii_only: self.prefs.ascii_only,
            soloist_mode: self.prefs.soloist_mode.clone(),
            keybindings: self.prefs.keybindings.clone(),
            toggles: self.prefs.toggles.clone(),
        }
    }

    pub fn clear_user_session_data(&mut self) {
        self.liked_page = Page::default();
        self.liked_phase = LoadPhase::Idle;
        self.playlists_page = Page::default();
        self.playlists_phase = LoadPhase::Idle;
        self.active_playlist_id = None;
        self.playlist_details.clear();
        self.playlist_items_phase = LoadPhase::Idle;
        self.artists_page = CursorPage::default();
        self.artists_phase = LoadPhase::Idle;
        self.active_artist_id = None;
        self.artist_albums.clear();
        self.artist_albums_phase = LoadPhase::Idle;
        self.active_album_id = None;
        self.album_tracks.clear();
        self.album_tracks_phase = LoadPhase::Idle;
        self.shows_page = Page::default();
        self.shows_phase = LoadPhase::Idle;
        self.active_show_id = None;
        self.show_episodes.clear();
        self.show_episodes_phase = LoadPhase::Idle;
        self.queue_state = QueueState::default();
        self.queue_phase = LoadPhase::Idle;
        self.search_query.clear();
        self.search_debounce_ticks_left = None;
        self.drill_debounce_ticks_left = None;
        self.search_results = SearchResults::default();
        self.search_phase = LoadPhase::Idle;
        self.search_drill = SearchDrillState::Empty;
        self.known_items_by_uri.clear();
        self.dequeued_uris.clear();
        self.playing_context = None;
        self.pending_seek = None;
        self.playback.item = None;
        self.pane_cursors = [PaneCursor::default(); 3];
    }

    pub fn visible_pane_range(&self) -> RangeInclusive<usize> {
        let total = self.pane_count();
        if total <= 1 {
            return 0..=0;
        }
        let focused = self.focused_pane.min(total - 1);
        let (dim, single_t, three_t) = match self.effective_orientation() {
            DetectedOrientation::Horizontal => (
                self.viewport_width,
                SINGLE_PANE_THRESHOLD,
                self.prefs.narrow_threshold,
            ),
            DetectedOrientation::Vertical => (
                self.viewport_height,
                VERTICAL_SINGLE_PANE_HEIGHT,
                VERTICAL_THREE_PANE_HEIGHT,
            ),
        };
        if dim < single_t {
            focused..=focused
        } else if total == 2 {
            0..=1
        } else if dim < three_t {
            if focused <= 1 { 0..=1 } else { 1..=2 }
        } else {
            0..=2
        }
    }

    pub fn is_playing(&self) -> bool {
        self.playback.status == PlaybackStatus::Playing
    }

    pub fn effective_theme(&self) -> ThemeKind {
        if self.prefs.no_color_locked {
            ThemeKind::Mono
        } else {
            self.prefs.theme
        }
    }
}
