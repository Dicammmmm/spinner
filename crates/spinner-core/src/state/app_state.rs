use std::collections::HashMap;

use crate::model::{
    Album, Artist, CursorPage, Episode, Page, PlayableItem, PlaybackState, PlaylistSummary,
    QueueState, QuotaBucket, SearchResults, Show, Track, UserProfile,
};
use crate::state::cache::{BoundedMap, BoundedSet};
use crate::state::display_opts::DetectedOrientation;
use crate::state::prefs::UiPreferences;
use crate::state::sort::{SortScope, TableSort};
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
pub const MAX_LOADED_ITEMS: usize = 5_000;

pub(crate) const QUEUE_PANE_MIN_WIDTH_COLS: u16 = 96;
pub(crate) const QUEUE_PANE_MIN_HEIGHT_ROWS: u16 = 26;
pub(crate) const COLLECTION_CACHE_CAP: usize = 64;
pub(crate) const KNOWN_ITEMS_CAP: usize = 2_000;
pub(crate) const DEQUEUED_URIS_CAP: usize = 256;
pub(crate) const LIKED_URIS_CAP: usize = 20_000;

#[derive(Debug, Clone)]
pub struct AppState {
    pub should_quit: bool,
    pub auth_status: AuthStatus,
    pub soloist_status: SoloistStatus,
    pub current_user: Option<UserProfile>,
    pub active_connect_device: Option<String>,
    pub active_view: ActiveView,
    pub input_mode: InputMode,
    pub modal: ModalState,
    pub prefs: UiPreferences,
    pub record_frame: usize,
    pub tick_count: u64,
    pub detected_orientation: DetectedOrientation,
    pub dequeued_uris: BoundedSet<String>,
    pub viewport_width: u16,
    pub viewport_height: u16,
    pub focused_pane: usize,
    pub pane_cursors: [PaneCursor; 3],
    pub queue_pane_focused: bool,
    pub queue_cursor: PaneCursor,
    pub liked_uris: BoundedSet<String>,
    pub album_details: BoundedMap<String, Album>,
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
    pub table_sorts: BoundedMap<SortScope, TableSort>,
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
