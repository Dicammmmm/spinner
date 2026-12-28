use crate::keybindings::BindableAction;
use crate::model::{PlayRequest, PlayableItem};
use crate::reducer::ReducerCtx;
use crate::reducer::activate_search::{activate_search_drill_item, activate_search_result};
use crate::reducer::playback::start_playing_item;
use crate::reducer::playback_controls::play_context_now;
use crate::reducer::settings::apply_setting_adjust;
use crate::reducer::view_load::ensure_focused_child_loaded;
use crate::state::{ActiveView, InputMode, PlayingContext};

pub(crate) const PLAY_URIS_WINDOW: usize = 80;

pub(crate) fn activate_selected(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.queue_pane_focused {
        let row = ctx.state.queue_cursor.selected;
        activate_queue_item(ctx, row);
        return;
    }
    let pane = ctx
        .state
        .focused_pane
        .min(ctx.state.pane_count().saturating_sub(1));
    let row = ctx.state.pane_cursors[pane].selected;
    match (ctx.state.active_view, pane) {
        (ActiveView::Liked, 0) => activate_liked(ctx, row),
        (ActiveView::Playlists, 0) => activate_playlist_direct(ctx, row),
        (ActiveView::Playlists, 1) => activate_playlist_item(ctx, row),
        (ActiveView::Artists, 0) => activate_artist_direct(ctx, row),
        (ActiveView::Artists, 1) => activate_album_direct(ctx, row),
        (ActiveView::Artists, 2) => activate_album_track(ctx, row),
        (ActiveView::Podcasts, 0) => {
            ctx.state.focused_pane = 1;
            ensure_focused_child_loaded(ctx);
        }
        (ActiveView::Podcasts, 1) => activate_show_episode(ctx, row),
        (ActiveView::Settings, 0) => apply_setting_adjust(ctx, 1),
        (ActiveView::Settings, 1) => start_rebind_selected(ctx, row),
        (ActiveView::Search, 0) => ctx.state.focused_pane = 1,
        (ActiveView::Search, 1) => activate_search_result(ctx, row),
        (ActiveView::Search, 2) => activate_search_drill_item(ctx, row),
        // Out-of-range pane indices have no activatable items.
        _ => {}
    }
}

fn activate_playlist_direct(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(playlist) = ctx.state.playlists_page.items.get(row).cloned() {
        let is_shuffle = ctx.state.playback.shuffle;
        play_context_now(
            ctx,
            (playlist.uri, playlist.name, "playlist"),
            Some(is_shuffle),
        );
    }
}

fn activate_artist_direct(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(artist) = ctx.state.artists_page.items.get(row).cloned() {
        let is_shuffle = ctx.state.playback.shuffle;
        play_context_now(ctx, (artist.uri, artist.name, "artist"), Some(is_shuffle));
    }
}

fn activate_album_direct(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(album) = ctx.state.active_artist_albums().get(row).cloned() {
        let is_shuffle = ctx.state.playback.shuffle;
        play_context_now(ctx, (album.uri, album.name, "album"), Some(is_shuffle));
    }
}

pub(crate) fn build_track_uris_request(uris: Vec<String>, selected_uri: String) -> PlayRequest {
    if uris.len() <= 1 {
        PlayRequest::Item {
            uri: selected_uri,
            position_ms: None,
        }
    } else {
        PlayRequest::Uris {
            uris,
            offset_uri: Some(selected_uri),
            position_ms: None,
            shuffle: None,
        }
    }
}

fn activate_liked(ctx: &mut ReducerCtx<'_>, row: usize) {
    let visible = ctx.state.visible_liked_tracks();
    let Some(track) = visible.get(row).copied().cloned() else {
        return;
    };
    let uris: Vec<String> = visible
        .iter()
        .skip(row)
        .take(PLAY_URIS_WINDOW)
        .map(|t| t.uri.clone())
        .collect();
    let req = build_track_uris_request(uris, track.uri.clone());
    start_playing_item(
        ctx,
        PlayableItem::Track(track),
        (PlayingContext::Liked { index: row }, req),
    );
}

fn activate_playlist_item(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(playlist) = ctx.state.active_playlist().cloned()
        && let Some(item) = ctx
            .state
            .visible_playlist_items()
            .get(row)
            .copied()
            .cloned()
    {
        let req = PlayRequest::Context {
            context_uri: playlist.uri.clone(),
            offset_uri: Some(item.uri().to_string()),
            position_ms: item.resume_position_ms(),
            shuffle: None,
        };
        let pctx = PlayingContext::Playlist {
            playlist_id: playlist.id,
            playlist_uri: playlist.uri.clone(),
            index: row,
        };
        ctx.state.playback.context_uri = Some(playlist.uri);
        start_playing_item(ctx, item, (pctx, req));
    }
}

fn activate_album_track(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(album) = ctx.state.active_album().cloned()
        && let Some(track) = ctx.state.visible_album_tracks().get(row).copied().cloned()
    {
        let req = PlayRequest::Context {
            context_uri: album.uri.clone(),
            offset_uri: Some(track.uri.clone()),
            position_ms: None,
            shuffle: None,
        };
        let pctx = PlayingContext::Album {
            album_id: album.id,
            album_uri: album.uri.clone(),
            index: row,
        };
        ctx.state.playback.context_uri = Some(album.uri);
        start_playing_item(ctx, PlayableItem::Track(track), (pctx, req));
    }
}

fn activate_show_episode(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(show_id) = ctx.state.active_show_id.clone()
        && let Some(episode) = ctx.state.active_show_episodes().get(row).cloned()
    {
        let req = PlayRequest::Item {
            uri: episode.uri.clone(),
            position_ms: episode.resume_position_ms(),
        };
        let pctx = PlayingContext::Show {
            show_id,
            index: row,
        };
        start_playing_item(ctx, PlayableItem::Episode(episode), (pctx, req));
    }
}

fn activate_queue_item(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(item) = ctx.state.queue_state.queue.get(row).cloned() {
        let req = PlayRequest::Item {
            uri: item.uri().to_string(),
            position_ms: item.resume_position_ms(),
        };
        start_playing_item(ctx, item, (PlayingContext::Queue { index: row }, req));
    }
}

fn start_rebind_selected(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(&action) = BindableAction::ALL.get(row) {
        ctx.state.input_mode = InputMode::CaptureKey { action };
        ctx.state.status_line = Some(format!(
            "Press a key for '{}' (Esc cancel, Backspace default)",
            action.label()
        ));
    }
}
