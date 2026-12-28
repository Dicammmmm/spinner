mod actions;
mod activate;
mod activate_search;
mod advance;
mod catalog;
mod catalog_req;
mod library_actions;
mod lifecycle;
mod navigation;
mod paging;
mod playback;
mod playback_controls;
mod playback_sync;
mod search;
mod settings;
mod view_load;

use crate::state::{AppState, InputMode};

pub use actions::{Action, Effect, SearchDrillKind};
pub use navigation::pane_len;

const PAGE_JUMP_ROWS: isize = 10;
const MAX_VOLUME_PERCENT: u8 = 100;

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
        Action::Quit => lifecycle::handle_quit(ctx),
        Action::Tick { elapsed_ms } => lifecycle::handle_tick(ctx, elapsed_ms),
        Action::Resize { width, height } => {
            ctx.state.viewport_width = width;
            ctx.state.viewport_height = height;
        }
        Action::ClearBanner => lifecycle::handle_clear_banner(ctx.state),
        Action::ScrollModal(delta) => lifecycle::scroll_modal(ctx.state, delta),
        Action::OpenSpotify => ctx
            .effects
            .push(Effect::OpenUrl(ctx.state.open_spotify_url())),
        Action::OpenNowPlayingSpotify => ctx
            .effects
            .push(Effect::OpenUrl(ctx.state.now_playing_open_url())),
        Action::StartLogin => lifecycle::handle_start_login(ctx),
        Action::CancelLogin => lifecycle::handle_cancel_login(ctx),
        Action::SoloistStatusUpdated(status) => lifecycle::handle_soloist_status(ctx.state, status),
        Action::SwitchView(v) => navigation::switch_view(ctx, v),
        Action::FocusLeft => navigation::focus_left(ctx),
        Action::FocusRight => navigation::focus_right(ctx),
        Action::FocusNextPane => navigation::cycle_focus(ctx, 1),
        Action::FocusPrevPane => navigation::cycle_focus(ctx, -1),
        Action::FocusPane(p) => navigation::focus_pane(ctx, p),
        Action::FocusQueuePane => navigation::focus_queue_pane(ctx),
        Action::MoveUp => navigation::move_selection(ctx, -1),
        Action::MoveDown => navigation::move_selection(ctx, 1),
        Action::PageUp => navigation::move_selection(ctx, -PAGE_JUMP_ROWS),
        Action::PageDown => navigation::move_selection(ctx, PAGE_JUMP_ROWS),
        Action::PlaySelected => activate::activate_selected(ctx),
        Action::PlayContextNow {
            context_uri,
            name,
            kind,
            shuffle,
        } => playback_controls::play_context_now(ctx, (context_uri, name, kind), shuffle),
        Action::ClickPaneRow {
            pane_index,
            row_index,
            now_ms,
        } => navigation::handle_click_row(ctx, pane_index, (row_index, now_ms)),
        Action::ClickQueueRow { row_index, now_ms } => {
            navigation::handle_click_queue_row(ctx, row_index, now_ms);
        }
        Action::ScrollPane { pane_index, delta } => {
            navigation::scroll_pane(ctx, pane_index, delta);
        }
        Action::ScrollQueuePane(delta) => navigation::scroll_queue_pane(ctx, delta),
        Action::ClickColumnHeader { pane_index, column } => {
            navigation::toggle_column_sort(ctx.state, pane_index, column);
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
        Action::SetVolume(vol) => playback::set_volume(ctx, vol.min(MAX_VOLUME_PERCENT)),
        Action::AdjustVolume(delta) => playback::adjust_volume(ctx, delta),
        Action::ToggleShuffle => playback_controls::toggle_shuffle_context_aware(ctx),
        Action::SetShuffle(enabled) => playback_controls::set_shuffle_if_allowed(ctx, enabled),
        Action::CycleRepeat => playback_controls::cycle_repeat(ctx),
        Action::ToggleRepeatContext => playback_controls::toggle_repeat_context(ctx),
        Action::ToggleRepeatTrack => playback_controls::toggle_repeat_track(ctx),
        Action::SetRepeat(mode) => playback::set_repeat(ctx, mode),
        Action::AddSelectedToQueue => playback::add_selected_to_queue(ctx),
        Action::DequeueSelected => playback::dequeue_selected(ctx.state),
        Action::ToggleQueuePane => settings::toggle_queue_pane(ctx),
        Action::RefreshQueue => playback::refresh_queue(ctx),
        Action::ToggleLikeSelected => library_actions::toggle_like_selected(ctx),
        Action::ToggleLikeNowPlaying => library_actions::toggle_like_now_playing(ctx),
        Action::LikeToggled { uri, liked } => library_actions::on_like_toggled(ctx, uri, liked),
        Action::LibraryContainsLoaded(entries) => {
            library_actions::on_library_contains_loaded(ctx, entries);
        }
        Action::OpenAddToPlaylist => library_actions::open_add_to_playlist(ctx),
        Action::PlaylistModalChar(ch) => library_actions::on_playlist_modal_char(ctx, ch),
        Action::PlaylistModalBackspace => library_actions::on_playlist_modal_backspace(ctx),
        Action::PlaylistModalMove(delta) => library_actions::on_playlist_modal_move(ctx, delta),
        Action::PlaylistModalSelectRow(row) => {
            library_actions::on_playlist_modal_select_row(ctx, row);
        }
        Action::PlaylistModalConfirm => library_actions::on_playlist_modal_confirm(ctx),
        Action::PlaylistItemAdded {
            playlist_id,
            playlist_name,
            track_name,
        } => {
            library_actions::on_playlist_item_added(ctx, (playlist_id, playlist_name, track_name));
        }
        Action::UserProfileLoaded(profile) => library_actions::on_user_profile_loaded(ctx, profile),
        Action::ConnectDevicesLoaded(devs) => library_actions::on_connect_devices_loaded(ctx, devs),
        Action::AlbumDetailLoaded(album) => library_actions::on_album_detail_loaded(ctx, album),
        Action::PlaybackUpdated(incoming) => playback::apply_playback_updated(ctx, *incoming),
        Action::PlaybackPatched { patch, now_unix_ms } => {
            playback::apply_playback_patched(ctx, *patch, now_unix_ms)
        }
        Action::CycleTheme => settings::step_theme(ctx, true),
        Action::PrevTheme => settings::step_theme(ctx, false),
        Action::CycleRecordStyle | Action::NextRecordStyle => {
            settings::step_record_style(ctx, true);
        }
        Action::PrevRecordStyle => settings::step_record_style(ctx, false),
        Action::ToggleAnimations => settings::toggle_animations(ctx),
        Action::ToggleHelp => settings::toggle_help(ctx.state),
        Action::ToggleItemInfo => settings::toggle_item_info(ctx),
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
            let label = ctx
                .state
                .known_items_by_uri
                .get(&uri)
                .map(|i| i.name().to_string())
                .unwrap_or(uri);
            ctx.state.status_line = Some(format!("Queued: {label}"));
        }
        Action::ErrorOccurred(err) => catalog_req::on_error(ctx, err),
    }
}
