use crate::model::{PlayRequest, PlayableItem, PlaybackState};
use crate::reducer::ReducerCtx;
use crate::reducer::playback::start_playing_item;
use crate::state::{ActiveView, AppState, PlayingContext, PlaylistDetail};

pub(crate) fn hydrate_sparse_item(state: &AppState, incoming: &mut PlaybackState) {
    let Some(item) = incoming.item.as_mut() else {
        return;
    };
    let uri = item.uri().to_string();
    if !(item.name().is_empty() || item.duration_ms() == 0) {
        return;
    }
    let Some(cached) = state.known_items_by_uri.get(&uri) else {
        return;
    };
    match (item, cached) {
        (PlayableItem::Track(dst), PlayableItem::Track(src)) => {
            if dst.name.is_empty() {
                dst.name = src.name.clone();
            }
            if dst.artists.is_empty() {
                dst.artists = src.artists.clone();
            }
            if dst.album.name.is_empty() {
                dst.album = src.album.clone();
            }
            if dst.duration_ms == 0 {
                dst.duration_ms = src.duration_ms;
            }
        }
        (PlayableItem::Episode(dst), PlayableItem::Episode(src)) => {
            if dst.name.is_empty() {
                dst.name = src.name.clone();
            }
            if dst.show_name.is_empty() {
                dst.show_name = src.show_name.clone();
            }
            if dst.duration_ms == 0 {
                dst.duration_ms = src.duration_ms;
            }
        }
        _ => {}
    }
}

pub(crate) fn advance_list(ctx: &mut ReducerCtx<'_>, delta: isize) {
    let Some(pctx) = ctx.state.playing_context.clone() else {
        return;
    };
    match pctx {
        PlayingContext::Liked { index } => advance_liked(ctx, index, delta),
        PlayingContext::Playlist {
            playlist_id,
            playlist_uri,
            index,
        } => advance_playlist(ctx, (playlist_id, playlist_uri), (index, delta)),
        PlayingContext::Album {
            album_id,
            album_uri,
            index,
        } => advance_album(ctx, (album_id, album_uri), (index, delta)),
        PlayingContext::Show { show_id, index } => advance_show(ctx, show_id, (index, delta)),
        PlayingContext::SearchTracks { index } => advance_search_tracks(ctx, index, delta),
        PlayingContext::SearchEpisodes { index } => advance_search_episodes(ctx, index, delta),
        PlayingContext::Queue { index } => advance_queue(ctx, index, delta),
    }
}

fn wrap_index(idx: usize, delta: isize, len: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let i = isize::try_from(idx).ok()?;
    let l = isize::try_from(len).ok()?;
    usize::try_from((i + delta).rem_euclid(l)).ok()
}

fn advance_liked(ctx: &mut ReducerCtx<'_>, index: usize, delta: isize) {
    let Some(next) = wrap_index(index, delta, ctx.state.liked_page.items.len()) else {
        return;
    };
    let track = ctx.state.liked_page.items[next].clone();
    if ctx.state.active_view == ActiveView::Liked {
        ctx.state.pane_cursors[0].selected = next;
    }
    let req = PlayRequest::Item {
        uri: track.uri.clone(),
        position_ms: None,
    };
    start_playing_item(
        ctx,
        PlayableItem::Track(track),
        (PlayingContext::Liked { index: next }, req),
    );
}

fn advance_playlist(ctx: &mut ReducerCtx<'_>, ids: (String, String), pos: (usize, isize)) {
    let (playlist_id, playlist_uri) = ids;
    let (index, delta) = pos;
    let items = match ctx.state.playlist_details.get(&playlist_id) {
        Some(PlaylistDetail::Loaded(p)) => p.items.clone(),
        Some(
            PlaylistDetail::Idle | PlaylistDetail::Loading | PlaylistDetail::EditorialUnavailable,
        )
        | None => return,
    };
    let Some(next) = wrap_index(index, delta, items.len()) else {
        return;
    };
    let item = items[next].clone();
    if ctx.state.active_view == ActiveView::Playlists
        && ctx.state.active_playlist_id.as_deref() == Some(playlist_id.as_str())
    {
        ctx.state.pane_cursors[1].selected = next;
    }
    let req = PlayRequest::Context {
        context_uri: playlist_uri.clone(),
        offset_uri: Some(item.uri().to_string()),
        position_ms: item.resume_position_ms(),
    };
    let pctx = PlayingContext::Playlist {
        playlist_id,
        playlist_uri,
        index: next,
    };
    start_playing_item(ctx, item, (pctx, req));
}

fn advance_album(ctx: &mut ReducerCtx<'_>, ids: (String, String), pos: (usize, isize)) {
    let (album_id, album_uri) = ids;
    let (index, delta) = pos;
    let Some(page) = ctx.state.album_tracks.get(&album_id) else {
        return;
    };
    let Some(next) = wrap_index(index, delta, page.items.len()) else {
        return;
    };
    let track = page.items[next].clone();
    if ctx.state.active_view == ActiveView::Artists
        && ctx.state.active_album_id.as_deref() == Some(album_id.as_str())
    {
        ctx.state.pane_cursors[2].selected = next;
    }
    let req = PlayRequest::Context {
        context_uri: album_uri.clone(),
        offset_uri: Some(track.uri.clone()),
        position_ms: None,
    };
    let pctx = PlayingContext::Album {
        album_id,
        album_uri,
        index: next,
    };
    start_playing_item(ctx, PlayableItem::Track(track), (pctx, req));
}

fn advance_show(ctx: &mut ReducerCtx<'_>, show_id: String, pos: (usize, isize)) {
    let (index, delta) = pos;
    let Some(page) = ctx.state.show_episodes.get(&show_id) else {
        return;
    };
    let Some(next) = wrap_index(index, delta, page.items.len()) else {
        return;
    };
    let ep = page.items[next].clone();
    if ctx.state.active_view == ActiveView::Podcasts
        && ctx.state.active_show_id.as_deref() == Some(show_id.as_str())
    {
        ctx.state.pane_cursors[1].selected = next;
    }
    let req = PlayRequest::Item {
        uri: ep.uri.clone(),
        position_ms: ep.resume_position_ms(),
    };
    let pctx = PlayingContext::Show {
        show_id,
        index: next,
    };
    start_playing_item(ctx, PlayableItem::Episode(ep), (pctx, req));
}

fn advance_search_tracks(ctx: &mut ReducerCtx<'_>, index: usize, delta: isize) {
    let Some(next) = wrap_index(index, delta, ctx.state.search_results.tracks.items.len()) else {
        return;
    };
    let track = ctx.state.search_results.tracks.items[next].clone();
    let req = PlayRequest::Item {
        uri: track.uri.clone(),
        position_ms: None,
    };
    start_playing_item(
        ctx,
        PlayableItem::Track(track),
        (PlayingContext::SearchTracks { index: next }, req),
    );
}

fn advance_search_episodes(ctx: &mut ReducerCtx<'_>, index: usize, delta: isize) {
    let Some(next) = wrap_index(index, delta, ctx.state.search_results.episodes.items.len()) else {
        return;
    };
    let ep = ctx.state.search_results.episodes.items[next].clone();
    let req = PlayRequest::Item {
        uri: ep.uri.clone(),
        position_ms: ep.resume_position_ms(),
    };
    start_playing_item(
        ctx,
        PlayableItem::Episode(ep),
        (PlayingContext::SearchEpisodes { index: next }, req),
    );
}

fn advance_queue(ctx: &mut ReducerCtx<'_>, index: usize, delta: isize) {
    let Some(next) = wrap_index(index, delta, ctx.state.queue_state.queue.len()) else {
        return;
    };
    let item = ctx.state.queue_state.queue[next].clone();
    let req = PlayRequest::Item {
        uri: item.uri().to_string(),
        position_ms: item.resume_position_ms(),
    };
    start_playing_item(ctx, item, (PlayingContext::Queue { index: next }, req));
}
