use std::collections::HashMap;
use std::ops::RangeInclusive;

use crate::model::{
    CursorPage, Page, PlaybackState, PlaybackStatus, PlaylistSummary, QueueState, SearchResults,
};
use crate::state::app_state::{
    AppState, COLLECTION_CACHE_CAP, DEQUEUED_URIS_CAP, KNOWN_ITEMS_CAP, LIKED_URIS_CAP,
    QUEUE_PANE_MIN_HEIGHT_ROWS, QUEUE_PANE_MIN_WIDTH_COLS, SINGLE_PANE_THRESHOLD,
    VERTICAL_SINGLE_PANE_HEIGHT, VERTICAL_THREE_PANE_HEIGHT,
};
use crate::state::cache::{BoundedMap, BoundedSet};
use crate::state::display_opts::{DetectedOrientation, LayoutOrientationMode};
use crate::state::prefs::{PersistedSettings, UiPreferences};
use crate::state::themes::ThemeKind;
use crate::state::views::{
    ActiveView, AuthStatus, InputMode, LoadPhase, ModalState, PaneCursor, SearchBucket,
    SearchDrillState, SoloistStatus,
};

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
            current_user: None,
            active_connect_device: None,
            active_view: ActiveView::Liked,
            input_mode: InputMode::Normal,
            modal: ModalState::None,
            prefs: UiPreferences::default(),
            record_frame: 0,
            tick_count: 0,
            detected_orientation: DetectedOrientation::Horizontal,
            dequeued_uris: BoundedSet::new(DEQUEUED_URIS_CAP),
            viewport_width: 120,
            viewport_height: 36,
            focused_pane: 0,
            pane_cursors: [PaneCursor::default(); 3],
            queue_pane_focused: false,
            queue_cursor: PaneCursor::default(),
            liked_uris: BoundedSet::new(LIKED_URIS_CAP),
            album_details: BoundedMap::new(COLLECTION_CACHE_CAP),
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
            table_sorts: BoundedMap::new(COLLECTION_CACHE_CAP),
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

    pub fn is_queue_pane_visible(&self) -> bool {
        if !self.prefs.show_queue_pane || self.active_view == ActiveView::Settings {
            return false;
        }
        match self.effective_orientation() {
            DetectedOrientation::Horizontal => self.viewport_width >= QUEUE_PANE_MIN_WIDTH_COLS,
            DetectedOrientation::Vertical => self.viewport_height >= QUEUE_PANE_MIN_HEIGHT_ROWS,
        }
    }

    pub fn active_device_label(&self) -> Option<String> {
        if self.playback.is_active && !self.playback.device_name.is_empty() {
            return Some(self.playback.device_name.clone());
        }
        if let Some(dev) = self
            .active_connect_device
            .as_deref()
            .filter(|d| !d.is_empty())
        {
            return Some(dev.to_string());
        }
        if let SoloistStatus::Connected { ref device_name } = self.soloist_status
            && !device_name.is_empty()
        {
            return Some(format!("{device_name} (standby)"));
        }
        None
    }

    pub fn editable_playlists(&self, filter: &str) -> Vec<&PlaylistSummary> {
        let needle = filter.trim().to_ascii_lowercase();
        let user_id = self.current_user.as_ref().map(|u| u.id.as_str());
        let user_name = self
            .current_user
            .as_ref()
            .and_then(|u| u.display_name.as_deref());
        let owned: Vec<&PlaylistSummary> = self
            .playlists_page
            .items
            .iter()
            .filter(|p| {
                p.collaborative
                    || user_id.is_none_or(|id| {
                        p.owner_name.eq_ignore_ascii_case(id)
                            || user_name.is_some_and(|n| p.owner_name.eq_ignore_ascii_case(n))
                    })
            })
            .collect();
        let pool = if owned.is_empty() {
            self.playlists_page.items.iter().collect()
        } else {
            owned
        };
        if needle.is_empty() {
            pool
        } else {
            pool.into_iter()
                .filter(|p| p.name.to_ascii_lowercase().contains(&needle))
                .collect()
        }
    }

    pub fn persisted_settings(&self) -> PersistedSettings {
        PersistedSettings {
            theme: self.prefs.theme,
            record_style: self.prefs.record_style,
            animations: self.prefs.animations,
            marquee: self.prefs.marquee,
            show_queue_pane: self.prefs.show_queue_pane,
            layout_orientation: self.prefs.layout_orientation_mode,
            narrow_threshold: self.prefs.narrow_threshold,
            ascii_only: self.prefs.ascii_only,
            soloist_mode: self.prefs.soloist_mode.clone(),
            keybindings: self.prefs.keybindings.clone(),
            toggles: self.prefs.toggles.clone(),
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "explicit flat reset of all user session fields"
    )]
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
        self.table_sorts.clear();
        self.playing_context = None;
        self.pending_seek = None;
        self.playback.item = None;
        self.pane_cursors = [PaneCursor::default(); 3];
        self.queue_pane_focused = false;
        self.queue_cursor = PaneCursor::default();
        self.current_user = None;
        self.active_connect_device = None;
        self.liked_uris.clear();
        self.album_details.clear();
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
