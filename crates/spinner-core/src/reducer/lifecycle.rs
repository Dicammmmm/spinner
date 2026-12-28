use crate::model::PlaybackStatus;
use crate::reducer::playback;
use crate::reducer::search;
use crate::reducer::{Effect, ReducerCtx};
use crate::state::{AppState, AuthStatus, InputMode, ModalState, RecordStyle, SoloistStatus};

const COOLDOWN_TICK_DIVISOR: u64 = 8;

pub(crate) fn handle_quit(ctx: &mut ReducerCtx<'_>) {
    ctx.state.should_quit = true;
    if ctx.state.auth_status == AuthStatus::LoggingIn {
        ctx.effects.push(Effect::CancelLogin);
    }
}

pub(crate) fn handle_tick(ctx: &mut ReducerCtx<'_>, elapsed_ms: u64) {
    ctx.state.tick_count = ctx.state.tick_count.wrapping_add(1);
    ctx.state.now_ms = ctx.state.now_ms.saturating_add(elapsed_ms);

    if ctx.state.playback.status == PlaybackStatus::Playing {
        if ctx.state.prefs.animations
            && ctx.state.prefs.record_style != RecordStyle::Hidden
            && ctx
                .state
                .tick_count
                .is_multiple_of(ctx.state.prefs.record_style.ticks_per_frame())
        {
            ctx.state.record_frame = ctx.state.record_frame.wrapping_add(1);
        }
        playback::update_near_end_flag(ctx.state);
    }

    search::tick_debounces(ctx);
    if ctx.state.tick_count.is_multiple_of(COOLDOWN_TICK_DIVISOR) {
        tick_cooldowns(ctx.state);
    }
}

fn tick_cooldowns(state: &mut AppState) {
    if let Some(secs) = state.search_cooldown_secs.as_mut() {
        if *secs <= 1 {
            state.search_cooldown_secs = None;
            state.search_cooldown_msg = None;
        } else {
            *secs -= 1;
        }
    }
    state.bucket_cooldowns.retain(|_, secs| {
        if *secs <= 1 {
            false
        } else {
            *secs -= 1;
            true
        }
    });
    if let Some(banner) = state.banner.as_mut()
        && let Some(secs) = banner.remaining_secs.as_mut()
    {
        if *secs <= 1 {
            banner.remaining_secs = None;
        } else {
            *secs = secs.saturating_sub(1);
        }
    }
}

pub(crate) fn handle_clear_banner(state: &mut AppState) {
    if matches!(state.input_mode, InputMode::CaptureKey { .. }) {
        state.input_mode = InputMode::Normal;
        state.status_line = Some("Rebind cancelled.".to_string());
    } else if state.modal != ModalState::None {
        state.modal = ModalState::None;
    } else {
        state.banner = None;
    }
}

pub(crate) fn scroll_modal(state: &mut AppState, delta: i16) {
    let scroll = match &mut state.modal {
        ModalState::ItemInfo { scroll } | ModalState::Help { scroll } => scroll,
        ModalState::AddToPlaylist { .. } | ModalState::None => return,
    };
    let next = i32::from(*scroll).saturating_add(i32::from(delta));
    *scroll = u16::try_from(next.clamp(0, i32::from(u16::MAX))).unwrap_or(0);
}

pub(crate) fn handle_start_login(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.auth_status != AuthStatus::LoggingIn {
        ctx.state.auth_status = AuthStatus::LoggingIn;
        ctx.state.banner = None;
        ctx.state.status_line =
            Some("Waiting for Spotify browser login (Esc to cancel)...".to_string());
        ctx.effects.push(Effect::StartLogin);
    }
}

pub(crate) fn handle_cancel_login(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.auth_status == AuthStatus::LoggingIn {
        ctx.state.auth_status = AuthStatus::LoggedOut;
        ctx.state.status_line = Some("Sign-in cancelled.".to_string());
        ctx.effects.push(Effect::CancelLogin);
    }
}

pub(crate) fn handle_soloist_status(state: &mut AppState, status: SoloistStatus) {
    if matches!(status, SoloistStatus::Connected { .. })
        && let Some(banner) = &state.banner
        && banner.is_error
        && banner
            .message
            .to_ascii_lowercase()
            .contains("command requires authentication")
    {
        state.banner = None;
    }
    state.soloist_status = status;
}
