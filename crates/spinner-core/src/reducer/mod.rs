mod actions;
mod activate;
mod advance;
mod catalog;
mod catalog_req;
mod navigation;
mod paging;
mod playback;
mod search;
mod settings;

use crate::model::PlaybackStatus;
use crate::state::{AppState, AuthStatus, InputMode, ModalState, RecordStyle, SoloistStatus};

pub use actions::{Action, Effect, SearchDrillKind};
pub use navigation::pane_len;

pub(crate) struct ReducerCtx<'a> {
    pub state: &'a mut AppState,
    pub effects: &'a mut Vec<Effect>,
}

pub fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    let mut effects = Vec::new();
    let mut ctx = ReducerCtx {
        state,
        effects: &mut effects,
    };
    dispatch(&mut ctx, action);
    effects
}

#[expect(
    clippy::too_many_lines,
    reason = "exhaustive top-level Action dispatch table"
)]
fn dispatch(ctx: &mut ReducerCtx<'_>, action: Action) {
    match action {
        Action::Quit => handle_quit(ctx),
        Action::Tick { elapsed_ms } => handle_tick(ctx, elapsed_ms),
        Action::Resize { width, height } => {
            ctx.state.viewport_width = width;
            ctx.state.viewport_height = height;
        }
        Action::ClearBanner => handle_clear_banner(ctx.state),
        Action::ScrollModal(delta) => scroll_modal(ctx.state, delta),
        Action::OpenSpotify => ctx
            .effects
            .push(Effect::OpenUrl(ctx.state.open_spotify_url())),
        Action::OpenNowPlayingSpotify => ctx
            .effects
            .push(Effect::OpenUrl(ctx.state.now_playing_open_url())),
        Action::StartLogin => handle_start_login(ctx),
        Action::CancelLogin => handle_cancel_login(ctx),
        Action::SoloistStatusUpdated(status) => handle_soloist_status(ctx.state, status),
        Action::SwitchView(v) => navigation::switch_view(ctx, v),
        Action::FocusLeft => ctx.state.focused_pane = ctx.state.focused_pane.saturating_sub(1),
        Action::FocusRight => navigation::focus_right(ctx),
        Action::FocusNextPane => navigation::cycle_focus(ctx, 1),
        Action::FocusPrevPane => navigation::cycle_focus(ctx, -1),
        Action::FocusPane(p) => navigation::focus_pane(ctx, p),
        Action::MoveUp => navigation::move_selection(ctx, -1),
        Action::MoveDown => navigation::move_selection(ctx, 1),
        Action::PageUp => navigation::move_selection(ctx, -10),
        Action::PageDown => navigation::move_selection(ctx, 10),
        Action::PlaySelected => activate::activate_selected(ctx),
        Action::ClickPaneRow {
            pane_index,
            row_index,
            now_ms,
        } => navigation::handle_click_row(ctx, pane_index, (row_index, now_ms)),
        Action::ScrollPane { pane_index, delta } => {
            navigation::scroll_pane(ctx, pane_index, delta);
        }
        Action::EnterSearch => search::enter_search(ctx.state),
        Action::ExitSearch => ctx.state.input_mode = InputMode::Normal,
        Action::SearchChar(ch) => search::on_search_char(ctx.state, ch),
        Action::SearchBackspace => search::on_search_backspace(ctx.state),
        Action::SearchSubmit => search::on_search_submit(ctx),
        Action::SearchResultsLoaded { seq, results } => {
            search::on_search_results_loaded(ctx.state, seq, *results);
        }
        Action::SearchDrillLoaded {
            seq,
            title,
            context_uri,
            items,
        } => search::on_search_drill_loaded(ctx.state, seq, (title, context_uri, items)),
        Action::SearchDrillEditorialUnavailable { seq } => {
            search::on_search_drill_editorial_unavailable(ctx.state, seq);
        }
        Action::TogglePlayPause => playback::toggle_play_pause(ctx),
        Action::Play => playback::play_or_activate(ctx),
        Action::Pause => playback::pause_if_allowed(ctx),
        Action::Stop => playback::stop(ctx),
        Action::NextTrack => playback::skip_if_allowed(ctx, 1),
        Action::PrevTrack => playback::skip_if_allowed(ctx, -1),
        Action::SeekTo(pos_ms) => playback::seek_to(ctx, pos_ms),
        Action::SeekRelative(delta_ms) => playback::seek_relative(ctx, delta_ms),
        Action::SetVolume(vol) => playback::set_volume(ctx, vol.min(100)),
        Action::AdjustVolume(delta) => playback::adjust_volume(ctx, delta),
        Action::ToggleShuffle => playback::set_shuffle_if_allowed(ctx, !ctx.state.playback.shuffle),
        Action::SetShuffle(enabled) => playback::set_shuffle_if_allowed(ctx, enabled),
        Action::CycleRepeat => playback::cycle_repeat(ctx),
        Action::ToggleRepeatContext => playback::toggle_repeat_context(ctx),
        Action::ToggleRepeatTrack => playback::toggle_repeat_track(ctx),
        Action::SetRepeat(mode) => playback::set_repeat(ctx, mode),
        Action::AddSelectedToQueue => playback::add_selected_to_queue(ctx),
        Action::DequeueSelected => playback::dequeue_selected(ctx.state),
        Action::RefreshQueue => playback::refresh_queue(ctx),
        Action::PlaybackUpdated(incoming) => playback::apply_playback_updated(ctx, *incoming),
        Action::CycleTheme => settings::step_theme(ctx, true),
        Action::PrevTheme => settings::step_theme(ctx, false),
        Action::CycleRecordStyle | Action::NextRecordStyle => {
            settings::step_record_style(ctx, true);
        }
        Action::PrevRecordStyle => settings::step_record_style(ctx, false),
        Action::ToggleAnimations => settings::toggle_animations(ctx),
        Action::ToggleHelp => settings::toggle_help(ctx.state),
        Action::ToggleItemInfo => settings::toggle_item_info(ctx.state),
        Action::OrientationDetected(o) => ctx.state.detected_orientation = o,
        Action::SettingAdjust(delta) => settings::apply_setting_adjust(ctx, delta),
        Action::SettingActivate => settings::apply_setting_adjust(ctx, 1),
        Action::StartRebind(act) => settings::start_rebind(ctx.state, act),
        Action::ApplyRebind(key) => settings::apply_rebind(ctx, key),
        Action::CancelRebind => settings::cancel_rebind(ctx.state),
        Action::ResetSingleBinding => settings::reset_single_binding(ctx),
        Action::ResetAllSettings => settings::reset_all_settings(ctx),
        Action::AuthResolved(status) => catalog::on_auth_resolved(ctx, status),
        Action::LikedTracksLoaded { page, append } => catalog::on_liked_loaded(ctx, (page, append)),
        Action::PlaylistsLoaded { page, append } => {
            catalog::on_playlists_loaded(ctx, (page, append));
        }
        Action::PlaylistItemsLoaded {
            playlist_id,
            page,
            append,
        } => catalog::on_playlist_items_loaded(ctx, playlist_id, (page, append)),
        Action::PlaylistEditorialUnavailable { playlist_id } => {
            catalog::on_playlist_editorial_unavailable(ctx.state, playlist_id);
        }
        Action::FollowedArtistsLoaded { page, append } => {
            catalog::on_artists_loaded(ctx, (page, append));
        }
        Action::ArtistAlbumsLoaded {
            artist_id,
            page,
            append,
        } => catalog::on_artist_albums_loaded(ctx, artist_id, (page, append)),
        Action::AlbumTracksLoaded {
            album_id,
            page,
            append,
        } => catalog::on_album_tracks_loaded(ctx, album_id, (page, append)),
        Action::SavedShowsLoaded { page, append } => catalog::on_shows_loaded(ctx, (page, append)),
        Action::ShowEpisodesLoaded {
            show_id,
            page,
            append,
        } => catalog::on_show_episodes_loaded(ctx, show_id, (page, append)),
        Action::QueueLoaded(queue) => catalog::on_queue_loaded(ctx, queue),
        Action::QueuedItem(uri) => {
            ctx.state.status_line = Some(format!("Added to queue: {uri}"));
            ctx.effects.push(Effect::LoadQueue);
        }
        Action::ErrorOccurred(err) => catalog_req::on_error(ctx, err),
    }
}

fn handle_quit(ctx: &mut ReducerCtx<'_>) {
    ctx.state.should_quit = true;
    if ctx.state.auth_status == AuthStatus::LoggingIn {
        ctx.effects.push(Effect::CancelLogin);
    }
}

fn handle_tick(ctx: &mut ReducerCtx<'_>, elapsed_ms: u64) {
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
        playback::advance_playback_clock(ctx.state, elapsed_ms);
    }

    search::tick_debounces(ctx);
    if ctx.state.tick_count.is_multiple_of(8) {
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

fn handle_clear_banner(state: &mut AppState) {
    if matches!(state.input_mode, InputMode::CaptureKey { .. }) {
        state.input_mode = InputMode::Normal;
        state.status_line = Some("Rebind cancelled.".to_string());
    } else if state.modal != ModalState::None {
        state.modal = ModalState::None;
    } else {
        state.banner = None;
    }
}

fn scroll_modal(state: &mut AppState, delta: i16) {
    if let ModalState::ItemInfo { scroll } = &mut state.modal {
        let next = i32::from(*scroll).saturating_add(i32::from(delta));
        *scroll = u16::try_from(next.clamp(0, i32::from(u16::MAX))).unwrap_or(0);
    }
}

fn handle_start_login(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.auth_status != AuthStatus::LoggingIn {
        ctx.state.auth_status = AuthStatus::LoggingIn;
        ctx.state.banner = None;
        ctx.state.status_line =
            Some("Waiting for Spotify browser login (Esc to cancel)...".to_string());
        ctx.effects.push(Effect::StartLogin);
    }
}

fn handle_cancel_login(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.auth_status == AuthStatus::LoggingIn {
        ctx.state.auth_status = AuthStatus::LoggedOut;
        ctx.state.status_line = Some("Sign-in cancelled.".to_string());
        ctx.effects.push(Effect::CancelLogin);
    }
}

fn handle_soloist_status(state: &mut AppState, status: SoloistStatus) {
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
