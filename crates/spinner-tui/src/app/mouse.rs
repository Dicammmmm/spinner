use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Position;
use spinner_core::model::PlayableItem;
use spinner_core::reducer::Action;
use spinner_core::state::{ActiveView, AppState, ModalState};

use crate::ui::hitmap::HitMap;

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "crossterm MouseEventKind is an external enum"
)]
pub(crate) fn translate_mouse_event(
    mouse: MouseEvent,
    state: &AppState,
    hit: &HitMap,
) -> Option<Action> {
    let pos = Position::new(mouse.column, mouse.row);
    if state.modal != ModalState::None {
        return translate_modal_mouse(mouse.kind, (pos, &state.modal), hit);
    }
    match mouse.kind {
        MouseEventKind::Down(MouseButton::Left) => translate_left_click(pos, state, hit),
        MouseEventKind::ScrollDown => translate_scroll(pos, 1, hit),
        MouseEventKind::ScrollUp => translate_scroll(pos, -1, hit),
        _ => None,
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "crossterm MouseEventKind is an external enum"
)]
fn translate_modal_mouse(
    kind: MouseEventKind,
    target: (Position, &ModalState),
    hit: &HitMap,
) -> Option<Action> {
    let (pos, modal) = target;
    match kind {
        MouseEventKind::Down(MouseButton::Left) => {
            if !hit.modal.contains(pos) {
                Some(Action::ClearBanner)
            } else if matches!(modal, ModalState::AddToPlaylist { .. }) {
                hit.playlist_modal_row_at(pos.x, pos.y)
                    .map(Action::PlaylistModalSelectRow)
            } else {
                None
            }
        }
        MouseEventKind::ScrollDown => match modal {
            ModalState::ItemInfo { .. } | ModalState::Help { .. } => Some(Action::ScrollModal(1)),
            ModalState::AddToPlaylist { .. } => Some(Action::PlaylistModalMove(1)),
            ModalState::None => None,
        },
        MouseEventKind::ScrollUp => match modal {
            ModalState::ItemInfo { .. } | ModalState::Help { .. } => Some(Action::ScrollModal(-1)),
            ModalState::AddToPlaylist { .. } => Some(Action::PlaylistModalMove(-1)),
            ModalState::None => None,
        },
        _ => None,
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line hitmap priority dispatch for left clicks"
)]
fn translate_left_click(pos: Position, state: &AppState, hit: &HitMap) -> Option<Action> {
    if let Some(act) = hit.header_action_at(pos.x, pos.y) {
        return Some(Action::PlayContextNow {
            context_uri: act.context_uri.clone(),
            name: act.name.clone(),
            kind: act.kind,
            shuffle: Some(act.shuffle),
        });
    }
    if hit.search_bar.contains(pos) {
        return Some(Action::EnterSearch);
    }
    if let Some(act) = hit_tab_or_button(pos, hit) {
        return Some(act);
    }
    if let Some(dur) = state.playback.item.as_ref().map(PlayableItem::duration_ms)
        && let Some(seek_ms) = hit.seek_ms_at((pos.x, pos.y), dur)
    {
        return Some(Action::SeekTo(seek_ms));
    }
    if let Some(vol) = hit.volume_at(pos.x, pos.y) {
        return Some(Action::SetVolume(vol));
    }
    if let Some((pane_index, column)) = hit.column_header_at(pos.x, pos.y) {
        return Some(Action::ClickColumnHeader { pane_index, column });
    }
    if let Some(row_index) = hit.queue_row_at(pos.x, pos.y) {
        return Some(Action::ClickQueueRow {
            row_index,
            now_ms: state.now_ms,
        });
    }
    if hit.queue_pane.is_some_and(|q| q.outer.contains(pos)) {
        return Some(Action::FocusQueuePane);
    }
    let scrolls = [
        state.pane_cursors[0].scroll,
        state.pane_cursors[1].scroll,
        state.pane_cursors[2].scroll,
    ];
    if let Some((pane_index, row_index)) = hit.pane_row_at((pos.x, pos.y), &scrolls) {
        return Some(Action::ClickPaneRow {
            pane_index,
            row_index,
            now_ms: state.now_ms,
        });
    }
    hit.pane_at(pos.x, pos.y)
        .map(|pane| Action::FocusPane(pane.pane_index))
}

fn hit_tab_or_button(pos: Position, hit: &HitMap) -> Option<Action> {
    let tab_views = [
        ActiveView::Liked,
        ActiveView::Playlists,
        ActiveView::Artists,
        ActiveView::Podcasts,
        ActiveView::Settings,
    ];
    for (rect, view) in hit.tabs.iter().zip(tab_views) {
        if rect.contains(pos) {
            return Some(Action::SwitchView(view));
        }
    }
    let buttons = [
        (hit.btn_shuffle, Action::ToggleShuffle),
        (hit.btn_prev, Action::PrevTrack),
        (hit.btn_seek_back_15, Action::SeekRelative(-15_000)),
        (hit.btn_play_pause, Action::TogglePlayPause),
        (hit.btn_seek_fwd_15, Action::SeekRelative(15_000)),
        (hit.btn_next, Action::NextTrack),
        (hit.btn_repeat, Action::CycleRepeat),
        (hit.btn_like, Action::ToggleLikeNowPlaying),
        (hit.btn_help, Action::ToggleHelp),
        (hit.open_spotify, Action::OpenNowPlayingSpotify),
    ];
    buttons
        .into_iter()
        .find_map(|(rect, act)| rect.contains(pos).then_some(act))
}

fn translate_scroll(pos: Position, delta: isize, hit: &HitMap) -> Option<Action> {
    if hit.volume_bar.contains(pos) {
        let step = if delta > 0 { -5 } else { 5 };
        Some(Action::AdjustVolume(step))
    } else if hit.queue_pane.is_some_and(|q| q.outer.contains(pos)) {
        Some(Action::ScrollQueuePane(delta))
    } else if let Some(pane) = hit.pane_at(pos.x, pos.y) {
        Some(Action::ScrollPane {
            pane_index: pane.pane_index,
            delta,
        })
    } else if delta > 0 {
        Some(Action::MoveDown)
    } else {
        Some(Action::MoveUp)
    }
}
