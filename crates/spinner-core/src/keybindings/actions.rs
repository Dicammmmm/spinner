use serde::{Deserialize, Serialize};

use crate::keybindings::key_spec::{KeyCodeSpec, KeySpec};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BindableAction {
    TogglePlayPause,
    AddToQueue,
    Dequeue,
    ToggleShuffle,
    RepeatPlaylist,
    RepeatTrack,
    NextTrack,
    PrevTrack,
    SeekBack15,
    SeekForward15,
    VolumeUp,
    VolumeDown,
    CycleTheme,
    PrevRecordStyle,
    NextRecordStyle,
    ToggleAnimations,
    ItemInfo,
    Search,
    Login,
    OpenSpotify,
    OpenNowPlayingSpotify,
    Help,
    Quit,
}

impl BindableAction {
    pub const ALL: [Self; 23] = [
        Self::TogglePlayPause,
        Self::AddToQueue,
        Self::Dequeue,
        Self::ToggleShuffle,
        Self::RepeatPlaylist,
        Self::RepeatTrack,
        Self::NextTrack,
        Self::PrevTrack,
        Self::SeekBack15,
        Self::SeekForward15,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::CycleTheme,
        Self::PrevRecordStyle,
        Self::NextRecordStyle,
        Self::ToggleAnimations,
        Self::ItemInfo,
        Self::Search,
        Self::Login,
        Self::OpenSpotify,
        Self::OpenNowPlayingSpotify,
        Self::Help,
        Self::Quit,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::TogglePlayPause => "Play / Pause",
            Self::AddToQueue => "Add to Queue",
            Self::Dequeue => "Dequeue Selected",
            Self::ToggleShuffle => "Toggle Shuffle",
            Self::RepeatPlaylist => "Repeat Playlist",
            Self::RepeatTrack => "Repeat Track",
            Self::NextTrack => "Next Track",
            Self::PrevTrack => "Previous Track",
            Self::SeekBack15 => "Seek -15s",
            Self::SeekForward15 => "Seek +15s",
            Self::VolumeUp => "Volume Up",
            Self::VolumeDown => "Volume Down",
            Self::CycleTheme => "Cycle Theme",
            Self::PrevRecordStyle => "Prev Record Style",
            Self::NextRecordStyle => "Next Record Style",
            Self::ToggleAnimations => "Toggle Animations",
            Self::ItemInfo => "Item Info",
            Self::Search => "Search",
            Self::Login => "Spotify Login",
            Self::OpenSpotify => "Open in Spotify",
            Self::OpenNowPlayingSpotify => "Open Now Playing",
            Self::Help => "Toggle Help",
            Self::Quit => "Quit",
        }
    }

    pub fn config_key(self) -> &'static str {
        match self {
            Self::TogglePlayPause => "play_pause",
            Self::AddToQueue => "add_to_queue",
            Self::Dequeue => "dequeue",
            Self::ToggleShuffle => "shuffle",
            Self::RepeatPlaylist => "repeat_playlist",
            Self::RepeatTrack => "repeat_track",
            Self::NextTrack => "next_track",
            Self::PrevTrack => "prev_track",
            Self::SeekBack15 => "seek_back_15",
            Self::SeekForward15 => "seek_forward_15",
            Self::VolumeUp => "volume_up",
            Self::VolumeDown => "volume_down",
            Self::CycleTheme => "theme",
            Self::PrevRecordStyle => "prev_record_style",
            Self::NextRecordStyle => "next_record_style",
            Self::ToggleAnimations => "toggle_animations",
            Self::ItemInfo => "item_info",
            Self::Search => "search",
            Self::Login => "login",
            Self::OpenSpotify => "open_spotify",
            Self::OpenNowPlayingSpotify => "open_now_playing",
            Self::Help => "help",
            Self::Quit => "quit",
        }
    }

    pub fn default_key(self) -> KeySpec {
        match self {
            Self::TogglePlayPause => KeySpec::new(KeyCodeSpec::Space),
            Self::AddToQueue => KeySpec::char('q'),
            Self::Dequeue => KeySpec::char('Q'),
            Self::ToggleShuffle => KeySpec::char('s'),
            Self::RepeatPlaylist => KeySpec::char('r'),
            Self::RepeatTrack => KeySpec::char('R'),
            Self::NextTrack => KeySpec::char('n'),
            Self::PrevTrack => KeySpec::char('p'),
            Self::SeekBack15 => KeySpec::char(','),
            Self::SeekForward15 => KeySpec::char('.'),
            Self::VolumeUp => KeySpec::char('+'),
            Self::VolumeDown => KeySpec::char('-'),
            Self::CycleTheme => KeySpec::char('t'),
            Self::PrevRecordStyle => KeySpec::char('['),
            Self::NextRecordStyle => KeySpec::char(']'),
            Self::ToggleAnimations => KeySpec::char('a'),
            Self::ItemInfo => KeySpec::char('i'),
            Self::Search => KeySpec::char('/'),
            Self::Login => KeySpec::char('L'),
            Self::OpenSpotify => KeySpec::char('o'),
            Self::OpenNowPlayingSpotify => KeySpec::char('O'),
            Self::Help => KeySpec::char('?'),
            Self::Quit => KeySpec::ctrl_char('q'),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyBindings {
    pub play_pause: KeySpec,
    pub add_to_queue: KeySpec,
    pub dequeue: KeySpec,
    pub shuffle: KeySpec,
    pub repeat_playlist: KeySpec,
    pub repeat_track: KeySpec,
    pub next_track: KeySpec,
    pub prev_track: KeySpec,
    pub seek_back_15: KeySpec,
    pub seek_forward_15: KeySpec,
    pub volume_up: KeySpec,
    pub volume_down: KeySpec,
    pub theme: KeySpec,
    pub prev_record_style: KeySpec,
    pub next_record_style: KeySpec,
    pub toggle_animations: KeySpec,
    pub item_info: KeySpec,
    pub search: KeySpec,
    pub login: KeySpec,
    pub open_spotify: KeySpec,
    pub open_now_playing: KeySpec,
    pub help: KeySpec,
    pub quit: KeySpec,
}

impl Default for KeyBindings {
    fn default() -> Self {
        Self {
            play_pause: BindableAction::TogglePlayPause.default_key(),
            add_to_queue: BindableAction::AddToQueue.default_key(),
            dequeue: BindableAction::Dequeue.default_key(),
            shuffle: BindableAction::ToggleShuffle.default_key(),
            repeat_playlist: BindableAction::RepeatPlaylist.default_key(),
            repeat_track: BindableAction::RepeatTrack.default_key(),
            next_track: BindableAction::NextTrack.default_key(),
            prev_track: BindableAction::PrevTrack.default_key(),
            seek_back_15: BindableAction::SeekBack15.default_key(),
            seek_forward_15: BindableAction::SeekForward15.default_key(),
            volume_up: BindableAction::VolumeUp.default_key(),
            volume_down: BindableAction::VolumeDown.default_key(),
            theme: BindableAction::CycleTheme.default_key(),
            prev_record_style: BindableAction::PrevRecordStyle.default_key(),
            next_record_style: BindableAction::NextRecordStyle.default_key(),
            toggle_animations: BindableAction::ToggleAnimations.default_key(),
            item_info: BindableAction::ItemInfo.default_key(),
            search: BindableAction::Search.default_key(),
            login: BindableAction::Login.default_key(),
            open_spotify: BindableAction::OpenSpotify.default_key(),
            open_now_playing: BindableAction::OpenNowPlayingSpotify.default_key(),
            help: BindableAction::Help.default_key(),
            quit: BindableAction::Quit.default_key(),
        }
    }
}

impl KeyBindings {
    pub fn get(&self, action: BindableAction) -> KeySpec {
        match action {
            BindableAction::TogglePlayPause => self.play_pause,
            BindableAction::AddToQueue => self.add_to_queue,
            BindableAction::Dequeue => self.dequeue,
            BindableAction::ToggleShuffle => self.shuffle,
            BindableAction::RepeatPlaylist => self.repeat_playlist,
            BindableAction::RepeatTrack => self.repeat_track,
            BindableAction::NextTrack => self.next_track,
            BindableAction::PrevTrack => self.prev_track,
            BindableAction::SeekBack15 => self.seek_back_15,
            BindableAction::SeekForward15 => self.seek_forward_15,
            BindableAction::VolumeUp => self.volume_up,
            BindableAction::VolumeDown => self.volume_down,
            BindableAction::CycleTheme => self.theme,
            BindableAction::PrevRecordStyle => self.prev_record_style,
            BindableAction::NextRecordStyle => self.next_record_style,
            BindableAction::ToggleAnimations => self.toggle_animations,
            BindableAction::ItemInfo => self.item_info,
            BindableAction::Search => self.search,
            BindableAction::Login => self.login,
            BindableAction::OpenSpotify => self.open_spotify,
            BindableAction::OpenNowPlayingSpotify => self.open_now_playing,
            BindableAction::Help => self.help,
            BindableAction::Quit => self.quit,
        }
    }

    fn slot_mut(&mut self, action: BindableAction) -> &mut KeySpec {
        match action {
            BindableAction::TogglePlayPause => &mut self.play_pause,
            BindableAction::AddToQueue => &mut self.add_to_queue,
            BindableAction::Dequeue => &mut self.dequeue,
            BindableAction::ToggleShuffle => &mut self.shuffle,
            BindableAction::RepeatPlaylist => &mut self.repeat_playlist,
            BindableAction::RepeatTrack => &mut self.repeat_track,
            BindableAction::NextTrack => &mut self.next_track,
            BindableAction::PrevTrack => &mut self.prev_track,
            BindableAction::SeekBack15 => &mut self.seek_back_15,
            BindableAction::SeekForward15 => &mut self.seek_forward_15,
            BindableAction::VolumeUp => &mut self.volume_up,
            BindableAction::VolumeDown => &mut self.volume_down,
            BindableAction::CycleTheme => &mut self.theme,
            BindableAction::PrevRecordStyle => &mut self.prev_record_style,
            BindableAction::NextRecordStyle => &mut self.next_record_style,
            BindableAction::ToggleAnimations => &mut self.toggle_animations,
            BindableAction::ItemInfo => &mut self.item_info,
            BindableAction::Search => &mut self.search,
            BindableAction::Login => &mut self.login,
            BindableAction::OpenSpotify => &mut self.open_spotify,
            BindableAction::OpenNowPlayingSpotify => &mut self.open_now_playing,
            BindableAction::Help => &mut self.help,
            BindableAction::Quit => &mut self.quit,
        }
    }

    pub fn set(&mut self, action: BindableAction, key: KeySpec) -> Option<BindableAction> {
        let norm = key.normalized();
        let prev = self.get(action).normalized();
        if prev == norm {
            return None;
        }
        let conflict = BindableAction::ALL
            .into_iter()
            .find(|&other| other != action && self.get(other).normalized() == norm);
        *self.slot_mut(action) = norm;
        if let Some(other) = conflict {
            *self.slot_mut(other) = prev;
        }
        conflict
    }

    pub fn reset_one(&mut self, action: BindableAction) -> Option<BindableAction> {
        self.set(action, action.default_key())
    }

    pub fn reset_all(&mut self) {
        *self = Self::default();
    }

    pub fn lookup(&self, key: &KeySpec) -> Option<BindableAction> {
        let norm = key.normalized();
        BindableAction::ALL
            .into_iter()
            .find(|&action| self.get(action).normalized() == norm)
    }
}
