use crate::model::{
    Album, Artist, CursorPage, Episode, Page, PlayableItem, PlaylistSummary, QueueState, Show,
    Track,
};
use crate::reducer::catalog_req::{
    request_album_tracks, request_artist_albums, request_playlist_items, request_show_episodes,
};
use crate::reducer::{Effect, ReducerCtx};
use crate::state::{ActiveView, AppState, AuthStatus, LoadPhase, PlaylistDetail};

pub(crate) fn on_playlist_editorial_unavailable(state: &mut AppState, playlist_id: String) {
    state.playlist_items_phase = LoadPhase::Loaded;
    state
        .playlist_details
        .insert(playlist_id, PlaylistDetail::EditorialUnavailable);
}

pub(crate) fn on_auth_resolved(ctx: &mut ReducerCtx<'_>, status: AuthStatus) {
    let authed = matches!(status, AuthStatus::Authenticated { .. });
    let cleared = matches!(status, AuthStatus::LoggedOut | AuthStatus::Expired);
    ctx.state.auth_status = status;
    if cleared {
        ctx.state.clear_user_session_data();
        ctx.effects.push(Effect::ClearClientCaches);
    } else if authed {
        ctx.state.status_line = None;
        if ctx.state.liked_phase == LoadPhase::Idle {
            ctx.state.liked_phase = LoadPhase::Loading;
            ctx.effects.push(Effect::LoadLikedTracks {
                offset: 0,
                limit: 50,
            });
        }
    }
}

pub(crate) fn on_liked_loaded(ctx: &mut ReducerCtx<'_>, payload: (Page<Track>, bool)) {
    let (page, append) = payload;
    ctx.state.liked_phase = LoadPhase::Loaded;
    ctx.state.register_tracks(&page.items);
    if append {
        ctx.state.liked_page.items.extend(page.items);
        ctx.state.liked_page.total = page.total;
    } else {
        ctx.state.liked_page = page;
        if ctx.state.active_view == ActiveView::Liked {
            ctx.state.pane_cursors[0].clamp(ctx.state.liked_page.items.len());
        }
    }
}

pub(crate) fn on_playlists_loaded(
    ctx: &mut ReducerCtx<'_>,
    payload: (Page<PlaylistSummary>, bool),
) {
    let (page, append) = payload;
    ctx.state.playlists_phase = LoadPhase::Loaded;
    if append {
        ctx.state.playlists_page.items.extend(page.items);
        ctx.state.playlists_page.total = page.total;
    } else {
        ctx.state.playlists_page = page;
        if let Some(first) = ctx.state.playlists_page.items.first().cloned()
            && ctx.state.active_playlist_id.is_none()
        {
            ctx.state.active_playlist_id = Some(first.id.clone());
            request_playlist_items(ctx, &first.id, 0);
        }
    }
}

pub(crate) fn on_playlist_items_loaded(
    ctx: &mut ReducerCtx<'_>,
    playlist_id: String,
    payload: (Page<PlayableItem>, bool),
) {
    let (page, append) = payload;
    ctx.state.playlist_items_phase = LoadPhase::Loaded;
    ctx.state.register_items(&page.items);
    if append
        && let Some(PlaylistDetail::Loaded(existing)) =
            ctx.state.playlist_details.get_mut(&playlist_id)
    {
        existing.items.extend(page.items);
        existing.total = page.total;
    } else {
        ctx.state
            .playlist_details
            .insert(playlist_id, PlaylistDetail::Loaded(page));
    }
}

pub(crate) fn on_artists_loaded(ctx: &mut ReducerCtx<'_>, payload: (CursorPage<Artist>, bool)) {
    let (page, append) = payload;
    ctx.state.artists_phase = LoadPhase::Loaded;
    if append {
        ctx.state.artists_page.items.extend(page.items);
        ctx.state.artists_page.next_after = page.next_after;
        if page.total.is_some() {
            ctx.state.artists_page.total = page.total;
        }
    } else {
        ctx.state.artists_page = page;
        if let Some(first) = ctx.state.artists_page.items.first().cloned()
            && ctx.state.active_artist_id.is_none()
        {
            ctx.state.active_artist_id = Some(first.id.clone());
            request_artist_albums(ctx, &first.id, 0);
        }
    }
}

pub(crate) fn on_artist_albums_loaded(
    ctx: &mut ReducerCtx<'_>,
    artist_id: String,
    payload: (Page<Album>, bool),
) {
    let (page, append) = payload;
    ctx.state.artist_albums_phase = LoadPhase::Loaded;
    let first_album_id = page.items.first().map(|a| a.id.clone());
    if append {
        if let Some(entry) = ctx.state.artist_albums.get_mut(&artist_id) {
            entry.items.extend(page.items);
            entry.total = page.total;
        } else {
            ctx.state.artist_albums.insert(artist_id, page);
        }
    } else {
        ctx.state.artist_albums.insert(artist_id.clone(), page);
        if ctx.state.active_artist_id.as_deref() == Some(artist_id.as_str())
            && ctx.state.active_album_id.is_none()
            && let Some(al_id) = first_album_id
        {
            ctx.state.active_album_id = Some(al_id.clone());
            request_album_tracks(ctx, &al_id, 0);
        }
    }
}

pub(crate) fn on_album_tracks_loaded(
    ctx: &mut ReducerCtx<'_>,
    album_id: String,
    payload: (Page<Track>, bool),
) {
    let (page, append) = payload;
    ctx.state.album_tracks_phase = LoadPhase::Loaded;
    ctx.state.register_tracks(&page.items);
    if append && let Some(entry) = ctx.state.album_tracks.get_mut(&album_id) {
        entry.items.extend(page.items);
        entry.total = page.total;
    } else {
        ctx.state.album_tracks.insert(album_id, page);
    }
}

pub(crate) fn on_shows_loaded(ctx: &mut ReducerCtx<'_>, payload: (Page<Show>, bool)) {
    let (page, append) = payload;
    ctx.state.shows_phase = LoadPhase::Loaded;
    if append {
        ctx.state.shows_page.items.extend(page.items);
        ctx.state.shows_page.total = page.total;
    } else {
        ctx.state.shows_page = page;
        if let Some(first) = ctx.state.shows_page.items.first().cloned()
            && ctx.state.active_show_id.is_none()
        {
            ctx.state.active_show_id = Some(first.id.clone());
            request_show_episodes(ctx, &first.id, 0);
        }
    }
}

pub(crate) fn on_show_episodes_loaded(
    ctx: &mut ReducerCtx<'_>,
    show_id: String,
    payload: (Page<Episode>, bool),
) {
    let (mut page, append) = payload;
    ctx.state.show_episodes_phase = LoadPhase::Loaded;
    if let Some(show_name) = ctx
        .state
        .shows_page
        .items
        .iter()
        .find(|s| s.id == show_id)
        .map(|s| s.name.clone())
    {
        for ep in &mut page.items {
            if ep.show_name.is_empty() {
                ep.show_name = show_name.clone();
            }
            if ep.show_id.is_empty() {
                ep.show_id = show_id.clone();
            }
        }
    }
    ctx.state.register_episodes(&page.items);
    if append && let Some(entry) = ctx.state.show_episodes.get_mut(&show_id) {
        entry.items.extend(page.items);
        entry.total = page.total;
    } else {
        ctx.state.show_episodes.insert(show_id, page);
    }
}

pub(crate) fn on_queue_loaded(ctx: &mut ReducerCtx<'_>, mut queue: QueueState) {
    ctx.state.queue_phase = LoadPhase::Loaded;
    if let Some(cur) = &queue.currently_playing {
        ctx.state.register_items(std::slice::from_ref(cur));
    }
    ctx.state.register_items(&queue.queue);
    if !ctx.state.dequeued_uris.is_empty() {
        queue
            .queue
            .retain(|item| !ctx.state.dequeued_uris.iter().any(|u| u == item.uri()));
    }
    ctx.state.queue_state = queue;
    if ctx.state.active_view == ActiveView::Queue {
        ctx.state.pane_cursors[0].clamp(ctx.state.queue_state.queue.len());
    }
}
