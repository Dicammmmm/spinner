use crate::model::{
    Album, Artist, CursorPage, Episode, Page, PlayableItem, PlaylistSummary, QueueState, Show,
    Track,
};
use crate::reducer::advance::hydrate_playable_item;
use crate::reducer::catalog_req::{
    PAGE_LIMIT_DEFAULT, request_album_tracks, request_artist_albums, request_playlist_items,
    request_show_episodes,
};
use crate::reducer::{Effect, ReducerCtx};
use crate::state::{
    ActiveView, AppState, AuthStatus, BoundedMap, LoadPhase, MAX_LOADED_ITEMS, PlaylistDetail,
};

fn extend_bounded<T>(dst: &mut Vec<T>, incoming: Vec<T>) {
    let remaining = MAX_LOADED_ITEMS.saturating_sub(dst.len());
    dst.extend(incoming.into_iter().take(remaining));
}

fn upsert_bounded_page<T>(
    map: &mut BoundedMap<String, Page<T>>,
    key: String,
    payload: (Page<T>, bool),
) {
    let (mut page, is_append) = payload;
    if is_append && let Some(entry) = map.get_mut(&key) {
        extend_bounded(&mut entry.items, page.items);
        entry.total = page.total;
    } else {
        page.items.truncate(MAX_LOADED_ITEMS);
        map.insert(key, page);
    }
}

pub(crate) fn on_playlist_editorial_unavailable(state: &mut AppState, playlist_id: String) {
    state.playlist_items_phase = LoadPhase::Loaded;
    state
        .playlist_details
        .insert(playlist_id, PlaylistDetail::EditorialUnavailable);
}

pub(crate) fn on_auth_resolved(ctx: &mut ReducerCtx<'_>, status: AuthStatus) {
    let is_authed = matches!(status, AuthStatus::Authenticated { .. });
    let is_cleared = matches!(status, AuthStatus::LoggedOut | AuthStatus::Expired);
    ctx.state.auth_status = status;
    if is_cleared {
        ctx.state.clear_user_session_data();
        ctx.effects.push(Effect::ClearClientCaches);
    } else if is_authed {
        ctx.state.status_line = None;
        ctx.effects.push(Effect::LoadCurrentUser);
        ctx.effects.push(Effect::LoadConnectDevices);
        if ctx.state.liked_phase == LoadPhase::Idle {
            ctx.state.liked_phase = LoadPhase::Loading;
            ctx.effects.push(Effect::LoadLikedTracks {
                offset: 0,
                limit: PAGE_LIMIT_DEFAULT,
            });
        }
        if ctx.state.prefs.show_queue_pane && ctx.state.queue_phase == LoadPhase::Idle {
            ctx.state.queue_phase = LoadPhase::Loading;
            ctx.effects.push(Effect::LoadQueue);
        }
    } else {
        // Checking / LoggingIn transitions need no catalog side effects.
    }
}

pub(crate) fn on_liked_loaded(ctx: &mut ReducerCtx<'_>, payload: (Page<Track>, bool)) {
    let (mut page, is_append) = payload;
    ctx.state.liked_phase = LoadPhase::Loaded;
    ctx.state.register_tracks(&page.items);
    for track in &page.items {
        if !track.uri.is_empty() {
            ctx.state.liked_uris.insert(track.uri.clone());
        }
    }
    if is_append {
        extend_bounded(&mut ctx.state.liked_page.items, page.items);
        ctx.state.liked_page.total = page.total;
    } else {
        page.items.truncate(MAX_LOADED_ITEMS);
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
    let (mut page, is_append) = payload;
    ctx.state.playlists_phase = LoadPhase::Loaded;
    if is_append {
        extend_bounded(&mut ctx.state.playlists_page.items, page.items);
        ctx.state.playlists_page.total = page.total;
    } else {
        page.items.truncate(MAX_LOADED_ITEMS);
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
    let (mut page, is_append) = payload;
    ctx.state.playlist_items_phase = LoadPhase::Loaded;
    ctx.state.register_items(&page.items);
    if is_append
        && let Some(PlaylistDetail::Loaded(existing)) =
            ctx.state.playlist_details.get_mut(&playlist_id)
    {
        extend_bounded(&mut existing.items, page.items);
        existing.total = page.total;
    } else {
        page.items.truncate(MAX_LOADED_ITEMS);
        ctx.state
            .playlist_details
            .insert(playlist_id, PlaylistDetail::Loaded(page));
    }
}

pub(crate) fn on_artists_loaded(ctx: &mut ReducerCtx<'_>, payload: (CursorPage<Artist>, bool)) {
    let (mut page, is_append) = payload;
    ctx.state.artists_phase = LoadPhase::Loaded;
    if is_append {
        extend_bounded(&mut ctx.state.artists_page.items, page.items);
        ctx.state.artists_page.next_after = page.next_after;
        if page.total.is_some() {
            ctx.state.artists_page.total = page.total;
        }
    } else {
        page.items.truncate(MAX_LOADED_ITEMS);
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
    let (page, is_append) = payload;
    ctx.state.artist_albums_phase = LoadPhase::Loaded;
    for album in &page.items {
        if !album.id.is_empty() {
            ctx.state
                .album_details
                .insert(album.id.clone(), album.clone());
        }
    }
    let first_album_id = page.items.first().map(|a| a.id.clone());
    upsert_bounded_page(
        &mut ctx.state.artist_albums,
        artist_id.clone(),
        (page, is_append),
    );
    if !is_append
        && ctx.state.active_artist_id.as_deref() == Some(artist_id.as_str())
        && ctx.state.active_album_id.is_none()
        && let Some(album_id) = first_album_id
    {
        ctx.state.active_album_id = Some(album_id.clone());
        request_album_tracks(ctx, &album_id, 0);
    }
}

pub(crate) fn on_album_tracks_loaded(
    ctx: &mut ReducerCtx<'_>,
    album_id: String,
    payload: (Page<Track>, bool),
) {
    let (mut page, is_append) = payload;
    ctx.state.album_tracks_phase = LoadPhase::Loaded;
    if let Some(parent_name) = ctx.state.cached_album(&album_id).map(|a| a.name.clone()) {
        let parent_uri = format!("spotify:album:{album_id}");
        for track in &mut page.items {
            if track.album.name.is_empty() {
                track.album.name.clone_from(&parent_name);
            }
            if track.album.id.is_empty() {
                track.album.id.clone_from(&album_id);
            }
            if track.album.uri.is_empty() {
                track.album.uri.clone_from(&parent_uri);
            }
        }
    }
    ctx.state.register_tracks(&page.items);
    upsert_bounded_page(&mut ctx.state.album_tracks, album_id, (page, is_append));
}

pub(crate) fn on_shows_loaded(ctx: &mut ReducerCtx<'_>, payload: (Page<Show>, bool)) {
    let (mut page, is_append) = payload;
    ctx.state.shows_phase = LoadPhase::Loaded;
    if is_append {
        extend_bounded(&mut ctx.state.shows_page.items, page.items);
        ctx.state.shows_page.total = page.total;
    } else {
        page.items.truncate(MAX_LOADED_ITEMS);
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
    let (mut page, is_append) = payload;
    ctx.state.show_episodes_phase = LoadPhase::Loaded;
    if let Some(show_name) = ctx
        .state
        .shows_page
        .items
        .iter()
        .find(|s| s.id == show_id)
        .map(|s| s.name.clone())
    {
        for episode in &mut page.items {
            if episode.show_name.is_empty() {
                episode.show_name.clone_from(&show_name);
            }
            if episode.show_id.is_empty() {
                episode.show_id.clone_from(&show_id);
            }
        }
    }
    ctx.state.register_episodes(&page.items);
    upsert_bounded_page(&mut ctx.state.show_episodes, show_id, (page, is_append));
}

pub(crate) fn on_queue_loaded(ctx: &mut ReducerCtx<'_>, mut queue: QueueState) {
    ctx.state.queue_phase = LoadPhase::Loaded;
    queue.queue.truncate(MAX_LOADED_ITEMS);
    for item in &mut queue.queue {
        hydrate_playable_item(&ctx.state.known_items_by_uri, item);
    }
    if let Some(cur) = &queue.currently_playing {
        ctx.state.register_items(std::slice::from_ref(cur));
    }
    ctx.state.register_items(&queue.queue);
    if !ctx.state.dequeued_uris.is_empty() {
        queue
            .queue
            .retain(|item| !ctx.state.dequeued_uris.contains(item.uri()));
    }
    ctx.state.queue_state = queue;
    ctx.state
        .queue_cursor
        .clamp(ctx.state.queue_state.queue.len());
}
