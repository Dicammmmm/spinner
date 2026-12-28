use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use spinner_core::keybindings::{BindableAction, KeyCodeSpec, KeySpec};
use spinner_core::reducer::Action;
use spinner_core::state::{ActiveView, AppState, AuthStatus, InputMode, ModalState};

use crate::app::mouse::translate_mouse_event;
use crate::ui::hitmap::HitMap;

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "crossterm KeyCode is a large external enum"
)]
pub(crate) fn key_spec_from_crossterm(key: KeyEvent) -> Option<KeySpec> {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);
    let shift = key.modifiers.contains(KeyModifiers::SHIFT);
    let code = match key.code {
        KeyCode::Char(' ') => KeyCodeSpec::Space,
        KeyCode::Char(c) => KeyCodeSpec::Char(c),
        KeyCode::Enter => KeyCodeSpec::Enter,
        KeyCode::Tab => KeyCodeSpec::Tab,
        KeyCode::BackTab => KeyCodeSpec::BackTab,
        KeyCode::Esc => KeyCodeSpec::Esc,
        KeyCode::Backspace => KeyCodeSpec::Backspace,
        KeyCode::Up => KeyCodeSpec::Up,
        KeyCode::Down => KeyCodeSpec::Down,
        KeyCode::Left => KeyCodeSpec::Left,
        KeyCode::Right => KeyCodeSpec::Right,
        KeyCode::PageUp => KeyCodeSpec::PageUp,
        KeyCode::PageDown => KeyCodeSpec::PageDown,
        KeyCode::F(n) if (1..=12).contains(&n) => KeyCodeSpec::F(n),
        _ => return None,
    };
    Some(
        KeySpec {
            code,
            ctrl,
            alt,
            shift,
        }
        .normalized(),
    )
}

fn action_for_bindable(action: BindableAction) -> Action {
    match action {
        BindableAction::TogglePlayPause => Action::TogglePlayPause,
        BindableAction::AddToQueue => Action::AddSelectedToQueue,
        BindableAction::Dequeue => Action::DequeueSelected,
        BindableAction::ToggleQueuePane => Action::ToggleQueuePane,
        BindableAction::ToggleShuffle => Action::ToggleShuffle,
        BindableAction::RepeatPlaylist => Action::ToggleRepeatContext,
        BindableAction::RepeatTrack => Action::ToggleRepeatTrack,
        BindableAction::ToggleLike => Action::ToggleLikeSelected,
        BindableAction::AddToPlaylist => Action::OpenAddToPlaylist,
        BindableAction::NextTrack => Action::NextTrack,
        BindableAction::PrevTrack => Action::PrevTrack,
        BindableAction::SeekBack15 => Action::SeekRelative(-15_000),
        BindableAction::SeekForward15 => Action::SeekRelative(15_000),
        BindableAction::VolumeUp => Action::AdjustVolume(5),
        BindableAction::VolumeDown => Action::AdjustVolume(-5),
        BindableAction::CycleTheme => Action::CycleTheme,
        BindableAction::PrevRecordStyle => Action::PrevRecordStyle,
        BindableAction::NextRecordStyle => Action::NextRecordStyle,
        BindableAction::ToggleAnimations => Action::ToggleAnimations,
        BindableAction::ItemInfo => Action::ToggleItemInfo,
        BindableAction::Search => Action::EnterSearch,
        BindableAction::Login => Action::StartLogin,
        BindableAction::OpenSpotify => Action::OpenSpotify,
        BindableAction::OpenNowPlayingSpotify => Action::OpenNowPlayingSpotify,
        BindableAction::Help => Action::ToggleHelp,
        BindableAction::Quit => Action::Quit,
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "crossterm Event is an external enum"
)]
pub(crate) fn translate_terminal_event(
    ev: Event,
    state: &AppState,
    hit: &HitMap,
) -> Option<Action> {
    match ev {
        Event::Key(key) if key.is_press() => translate_key_event(key, state),
        Event::Mouse(mouse) => translate_mouse_event(mouse, state, hit),
        Event::Resize(width, height) => Some(Action::Resize { width, height }),
        _ => None,
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "crossterm KeyCode is a large external enum"
)]
fn translate_key_event(key: KeyEvent, state: &AppState) -> Option<Action> {
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        return Some(Action::Quit);
    }
    if matches!(state.input_mode, InputMode::CaptureKey { .. }) {
        return match key.code {
            KeyCode::Esc => Some(Action::CancelRebind),
            KeyCode::Backspace => Some(Action::ResetSingleBinding),
            _ => key_spec_from_crossterm(key).map(Action::ApplyRebind),
        };
    }
    let spec = key_spec_from_crossterm(key);
    let bound = spec
        .as_ref()
        .and_then(|s| state.prefs.keybindings.lookup(s));
    if let Some(action) = translate_modal_key(key, &state.modal, bound) {
        return Some(action);
    }
    if state.modal != ModalState::None {
        return None;
    }
    if state.auth_status == AuthStatus::LoggingIn {
        return (key.code == KeyCode::Esc).then_some(Action::CancelLogin);
    }
    if state.input_mode == InputMode::Search {
        return translate_search_key(key);
    }
    if state.active_view == ActiveView::Settings
        && let Some(act) = translate_settings_key(key, state)
    {
        return Some(act);
    }
    translate_normal_key(key, bound)
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "crossterm KeyCode is a large external enum"
)]
fn translate_modal_key(
    key: KeyEvent,
    modal: &ModalState,
    bound: Option<BindableAction>,
) -> Option<Action> {
    match modal {
        ModalState::ItemInfo { .. } => match key.code {
            KeyCode::Esc => Some(Action::ToggleItemInfo),
            KeyCode::Up | KeyCode::Char('k') => Some(Action::ScrollModal(-1)),
            KeyCode::Down | KeyCode::Char('j') => Some(Action::ScrollModal(1)),
            _ if bound == Some(BindableAction::ItemInfo) => Some(Action::ToggleItemInfo),
            _ => None,
        },
        ModalState::Help { .. } => match key.code {
            KeyCode::Esc => Some(Action::ToggleHelp),
            KeyCode::Up | KeyCode::Char('k') => Some(Action::ScrollModal(-1)),
            KeyCode::Down | KeyCode::Char('j') => Some(Action::ScrollModal(1)),
            _ if bound == Some(BindableAction::Help) => Some(Action::ToggleHelp),
            _ => None,
        },
        ModalState::AddToPlaylist { .. } => match key.code {
            KeyCode::Esc => Some(Action::ClearBanner),
            KeyCode::Up => Some(Action::PlaylistModalMove(-1)),
            KeyCode::Down => Some(Action::PlaylistModalMove(1)),
            KeyCode::Enter => Some(Action::PlaylistModalConfirm),
            KeyCode::Backspace => Some(Action::PlaylistModalBackspace),
            KeyCode::Char(c)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && !key.modifiers.contains(KeyModifiers::ALT) =>
            {
                Some(Action::PlaylistModalChar(c))
            }
            _ => None,
        },
        ModalState::None => None,
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "crossterm KeyCode is a large external enum"
)]
fn translate_search_key(key: KeyEvent) -> Option<Action> {
    match key.code {
        KeyCode::Esc => Some(Action::ExitSearch),
        KeyCode::Enter => Some(Action::SearchSubmit),
        KeyCode::Backspace => Some(Action::SearchBackspace),
        KeyCode::Up => Some(Action::MoveUp),
        KeyCode::Down => Some(Action::MoveDown),
        KeyCode::Char(c)
            if !key.modifiers.contains(KeyModifiers::CONTROL)
                && !key.modifiers.contains(KeyModifiers::ALT) =>
        {
            Some(Action::SearchChar(c))
        }
        _ => None,
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "crossterm KeyCode is a large external enum"
)]
fn translate_settings_key(key: KeyEvent, state: &AppState) -> Option<Action> {
    match key.code {
        KeyCode::Tab => Some(Action::FocusNextPane),
        KeyCode::BackTab => Some(Action::FocusPrevPane),
        KeyCode::Up | KeyCode::Char('k') => Some(Action::MoveUp),
        KeyCode::Down | KeyCode::Char('j') => Some(Action::MoveDown),
        KeyCode::Left | KeyCode::Char('h') if state.focused_pane == 0 => {
            Some(Action::SettingAdjust(-1))
        }
        KeyCode::Right | KeyCode::Char('l') if state.focused_pane == 0 => {
            Some(Action::SettingAdjust(1))
        }
        KeyCode::Enter | KeyCode::Char(' ') if state.focused_pane == 0 => {
            Some(Action::SettingActivate)
        }
        KeyCode::Left | KeyCode::Char('h') if state.focused_pane == 1 => Some(Action::FocusLeft),
        KeyCode::Enter if state.focused_pane == 1 => BindableAction::ALL
            .get(state.pane_cursors[1].selected)
            .copied()
            .map(Action::StartRebind),
        KeyCode::Backspace if state.focused_pane == 1 => Some(Action::ResetSingleBinding),
        _ => None,
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "crossterm KeyCode is a large external enum"
)]
fn translate_normal_key(key: KeyEvent, bound: Option<BindableAction>) -> Option<Action> {
    let nav = match key.code {
        KeyCode::Char('h') | KeyCode::Left => Some(Action::FocusLeft),
        KeyCode::Char('l') | KeyCode::Right => Some(Action::FocusRight),
        KeyCode::Tab => Some(Action::FocusNextPane),
        KeyCode::BackTab => Some(Action::FocusPrevPane),
        KeyCode::Char('j') | KeyCode::Down => Some(Action::MoveDown),
        KeyCode::Char('k') | KeyCode::Up => Some(Action::MoveUp),
        KeyCode::PageDown => Some(Action::PageDown),
        KeyCode::PageUp => Some(Action::PageUp),
        KeyCode::Enter => Some(Action::PlaySelected),
        KeyCode::Char('1') => Some(Action::SwitchView(ActiveView::Liked)),
        KeyCode::Char('2') => Some(Action::SwitchView(ActiveView::Playlists)),
        KeyCode::Char('3') => Some(Action::SwitchView(ActiveView::Artists)),
        KeyCode::Char('4') => Some(Action::SwitchView(ActiveView::Podcasts)),
        KeyCode::Char('5') => Some(Action::SwitchView(ActiveView::Settings)),
        KeyCode::Esc => Some(Action::ClearBanner),
        _ => None,
    };
    if nav.is_some() {
        return nav;
    }
    if let Some(action) = bound {
        return Some(action_for_bindable(action));
    }
    match key.code {
        KeyCode::Char('=') => Some(Action::AdjustVolume(5)),
        KeyCode::Char('T') => Some(Action::PrevTheme),
        _ => None,
    }
}
