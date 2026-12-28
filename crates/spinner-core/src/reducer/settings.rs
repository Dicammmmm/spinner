use crate::keybindings::{BindableAction, KeySpec};
use crate::reducer::{Effect, ReducerCtx};
use crate::state::{
    ActiveView, AppState, DEFAULT_NARROW_THRESHOLD, InputMode, LayoutOrientationMode, ModalState,
    RecordStyle, SettingRow, ThemeKind,
};

const NARROW_THRESHOLD_STEP: i32 = 5;
const NARROW_THRESHOLD_MIN: i32 = 72;
const NARROW_THRESHOLD_MAX: i32 = 200;

pub(crate) fn toggle_animations(ctx: &mut ReducerCtx<'_>) {
    ctx.state.prefs.animations = !ctx.state.prefs.animations;
    if !ctx.state.prefs.animations {
        ctx.state.record_frame = 0;
    }
    let label = if ctx.state.prefs.animations {
        "On"
    } else {
        "Off"
    };
    ctx.state.status_line = Some(format!("Animations: {label}"));
    persist(ctx);
}

pub(crate) fn toggle_queue_pane(ctx: &mut ReducerCtx<'_>) {
    ctx.state.prefs.show_queue_pane = !ctx.state.prefs.show_queue_pane;
    if !ctx.state.prefs.show_queue_pane {
        ctx.state.queue_pane_focused = false;
    } else if ctx.state.queue_state.queue.is_empty() {
        ctx.effects.push(Effect::LoadQueue);
    } else {
        // Queue is already populated when re-showing the pane.
    }
    persist(ctx);
}

pub(crate) fn toggle_help(state: &mut AppState) {
    state.modal = if matches!(state.modal, ModalState::Help { .. }) {
        ModalState::None
    } else {
        ModalState::Help { scroll: 0 }
    };
}

pub(crate) fn toggle_item_info(ctx: &mut ReducerCtx<'_>) {
    if matches!(ctx.state.modal, ModalState::ItemInfo { .. }) {
        ctx.state.modal = ModalState::None;
        return;
    }
    ctx.state.modal = ModalState::ItemInfo { scroll: 0 };
    if let Some(album_id) = ctx.state.selected_track_album_id() {
        let needs_fetch = ctx
            .state
            .cached_album(&album_id)
            .is_none_or(|a| a.label.is_none() && a.copyrights.is_empty());
        if needs_fetch {
            ctx.effects.push(Effect::LoadAlbumDetail(album_id));
        }
    }
}

pub(crate) fn apply_setting_adjust(ctx: &mut ReducerCtx<'_>, delta: i8) {
    if ctx.state.active_view != ActiveView::Settings || ctx.state.focused_pane != 0 {
        return;
    }
    let Some(&row) = SettingRow::ALL.get(ctx.state.pane_cursors[0].selected) else {
        return;
    };
    if row == SettingRow::ResetDefaults {
        reset_all_settings(ctx);
        return;
    }
    apply_row_delta(ctx.state, row, delta);
    persist(ctx);
}

fn apply_row_delta(state: &mut AppState, row: SettingRow, delta: i8) {
    let is_forward = delta >= 0;
    match row {
        SettingRow::Theme if !state.prefs.no_color_locked => {
            state.prefs.theme = if is_forward {
                state.prefs.theme.next()
            } else {
                state.prefs.theme.prev()
            };
        }
        SettingRow::RecordStyle => step_record_style_in_place(state, is_forward),
        SettingRow::Animations => toggle_animations_in_place(state),
        SettingRow::Marquee => state.prefs.marquee = !state.prefs.marquee,
        SettingRow::QueuePane => {
            state.prefs.show_queue_pane = !state.prefs.show_queue_pane;
        }
        SettingRow::LayoutOrientation => {
            state.prefs.layout_orientation_mode = if is_forward {
                state.prefs.layout_orientation_mode.next()
            } else {
                state.prefs.layout_orientation_mode.prev()
            };
        }
        SettingRow::NarrowThreshold => adjust_narrow_threshold(state, delta),
        SettingRow::AsciiOnly => toggle_ascii_only(state),
        SettingRow::Mouse => {
            state.prefs.toggles.mouse = !state.prefs.toggles.mouse;
            state.status_line = Some("Mouse setting saved (applies on restart).".to_string());
        }
        SettingRow::MediaControls => {
            state.prefs.toggles.media_controls = !state.prefs.toggles.media_controls;
            state.status_line =
                Some("Media controls setting saved (applies on restart).".to_string());
        }
        SettingRow::SoloistMode => toggle_soloist_mode(state),
        SettingRow::Theme | SettingRow::ResetDefaults => {}
    }
}

fn adjust_narrow_threshold(state: &mut AppState, delta: i8) {
    let cur = i32::from(state.prefs.narrow_threshold);
    let next = (cur + i32::from(delta) * NARROW_THRESHOLD_STEP)
        .clamp(NARROW_THRESHOLD_MIN, NARROW_THRESHOLD_MAX);
    state.prefs.narrow_threshold = u16::try_from(next).unwrap_or(DEFAULT_NARROW_THRESHOLD);
}

fn toggle_animations_in_place(state: &mut AppState) {
    state.prefs.animations = !state.prefs.animations;
    if !state.prefs.animations {
        state.record_frame = 0;
    }
}

fn toggle_ascii_only(state: &mut AppState) {
    state.prefs.ascii_only = !state.prefs.ascii_only;
    if state.prefs.ascii_only && state.prefs.record_style != RecordStyle::Hidden {
        state.prefs.record_style = RecordStyle::Ascii;
    }
}

fn toggle_soloist_mode(state: &mut AppState) {
    state.prefs.soloist_mode = if state.prefs.soloist_mode.eq_ignore_ascii_case("attach") {
        "managed".to_string()
    } else {
        "attach".to_string()
    };
    state.status_line = Some("Soloist mode saved (applies on restart).".to_string());
}

pub(crate) fn step_theme(ctx: &mut ReducerCtx<'_>, is_forward: bool) {
    if !ctx.state.prefs.no_color_locked {
        ctx.state.prefs.theme = if is_forward {
            ctx.state.prefs.theme.next()
        } else {
            ctx.state.prefs.theme.prev()
        };
        persist(ctx);
    }
}

pub(crate) fn step_record_style(ctx: &mut ReducerCtx<'_>, is_forward: bool) {
    step_record_style_in_place(ctx.state, is_forward);
    ctx.state.status_line = Some(format!(
        "Record style: {}",
        ctx.state.prefs.record_style.label()
    ));
    persist(ctx);
}

fn step_record_style_in_place(state: &mut AppState, is_forward: bool) {
    let mut next = if is_forward {
        state.prefs.record_style.next()
    } else {
        state.prefs.record_style.prev()
    };
    if state.prefs.ascii_only && !matches!(next, RecordStyle::Ascii | RecordStyle::Hidden) {
        next = if state.prefs.record_style == RecordStyle::Ascii {
            RecordStyle::Hidden
        } else {
            RecordStyle::Ascii
        };
    }
    state.prefs.record_style = next;
    state.record_frame = 0;
}

pub(crate) fn start_rebind(state: &mut AppState, action: BindableAction) {
    state.input_mode = InputMode::CaptureKey { action };
    state.status_line = Some(format!(
        "Press a key for '{}' (Esc cancel, Backspace default)",
        action.label()
    ));
}

pub(crate) fn apply_rebind(ctx: &mut ReducerCtx<'_>, key: KeySpec) {
    let InputMode::CaptureKey { action } = ctx.state.input_mode else {
        return;
    };
    let conflict = ctx.state.prefs.keybindings.set(action, key);
    ctx.state.input_mode = InputMode::Normal;
    ctx.state.status_line = Some(match conflict {
        Some(other) => format!(
            "Bound '{}' to {} (swapped with '{}')",
            action.label(),
            key.display(),
            other.label()
        ),
        None => format!("Bound '{}' to {}", action.label(), key.display()),
    });
    persist(ctx);
}

pub(crate) fn cancel_rebind(state: &mut AppState) {
    if matches!(state.input_mode, InputMode::CaptureKey { .. }) {
        state.input_mode = InputMode::Normal;
        state.status_line = Some("Rebind cancelled.".to_string());
    }
}

pub(crate) fn reset_single_binding(ctx: &mut ReducerCtx<'_>) {
    let target = match ctx.state.input_mode {
        InputMode::CaptureKey { action } => Some(action),
        InputMode::Normal | InputMode::Search
            if ctx.state.active_view == ActiveView::Settings && ctx.state.focused_pane == 1 =>
        {
            BindableAction::ALL
                .get(ctx.state.pane_cursors[1].selected)
                .copied()
        }
        InputMode::Normal | InputMode::Search => None,
    };
    let Some(action) = target else {
        return;
    };
    let conflict = ctx.state.prefs.keybindings.reset_one(action);
    ctx.state.input_mode = InputMode::Normal;
    ctx.state.status_line = Some(match conflict {
        Some(other) => format!(
            "Reset '{}' to {} (swapped with '{}')",
            action.label(),
            action.default_key().display(),
            other.label()
        ),
        None => format!(
            "Reset '{}' to {}",
            action.label(),
            action.default_key().display()
        ),
    });
    persist(ctx);
}

pub(crate) fn reset_all_settings(ctx: &mut ReducerCtx<'_>) {
    if !ctx.state.prefs.no_color_locked {
        ctx.state.prefs.theme = ThemeKind::Default;
    }
    ctx.state.prefs.ascii_only = false;
    ctx.state.prefs.record_style = RecordStyle::Turntable;
    ctx.state.prefs.animations = ctx.state.prefs.toggles.os_default_animated;
    ctx.state.prefs.marquee = true;
    ctx.state.prefs.show_queue_pane = true;
    ctx.state.record_frame = 0;
    ctx.state.prefs.layout_orientation_mode = LayoutOrientationMode::Auto;
    ctx.state.prefs.narrow_threshold = DEFAULT_NARROW_THRESHOLD;
    ctx.state.prefs.toggles.mouse = true;
    ctx.state.prefs.toggles.media_controls = true;
    ctx.state.prefs.soloist_mode = "managed".to_string();
    ctx.state.prefs.keybindings.reset_all();
    ctx.state.status_line = Some("Reset all settings and keybindings to defaults.".to_string());
    persist(ctx);
}

fn persist(ctx: &mut ReducerCtx<'_>) {
    ctx.effects.push(Effect::PersistSettings(Box::new(
        ctx.state.persisted_settings(),
    )));
}
