use crate::reducer::Effect;
use crate::reducer::ReducerCtx;
use crate::reducer::catalog_req::{
    PAGE_LIMIT_DEFAULT, request_album_tracks, request_artist_albums, request_playlist_items,
    request_show_episodes,
};
use crate::reducer::search;
use crate::state::{
    ActiveView, LoadPhase, MAX_LOADED_ITEMS, PAGINATION_LOOKAHEAD, PlaylistDetail, SearchBucket,
};

const ALBUM_PAGINATION_LOOKAHEAD: usize = 3;

fn should_load_next_page(
    state_flags: (LoadPhase, bool),
    row_and_len: (usize, usize),
    lookahead: usize,
) -> bool {
    let (phase, has_more) = state_flags;
    let (row, len) = row_and_len;
    phase == LoadPhase::Loaded && has_more && len < MAX_LOADED_ITEMS && row + lookahead >= len
}

pub(crate) fn on_pane_selection_changed(ctx: &mut ReducerCtx<'_>, pane: usize) {
    let row = ctx.state.pane_cursors[pane].selected;
    match (ctx.state.active_view, pane) {
        (ActiveView::Liked, 0) => {
            let page = &ctx.state.liked_page;
            if should_load_next_page(
                (ctx.state.liked_phase, page.has_more()),
                (row, page.items.len()),
                PAGINATION_LOOKAHEAD,
            ) {
                ctx.state.liked_phase = LoadPhase::LoadingMore;
                ctx.effects.push(Effect::LoadLikedTracks {
                    offset: ctx.state.liked_page.next_offset(),
                    limit: PAGE_LIMIT_DEFAULT,
                });
            }
        }
        (ActiveView::Playlists, 0) => on_playlist_row(ctx, row),
        (ActiveView::Playlists, 1) => maybe_page_playlist_items(ctx, row),
        (ActiveView::Artists, 0) => on_artist_row(ctx, row),
        (ActiveView::Artists, 1) => on_album_row(ctx, row),
        (ActiveView::Artists, 2) => maybe_page_album_tracks(ctx, row),
        (ActiveView::Podcasts, 0) => on_show_row(ctx, row),
        (ActiveView::Podcasts, 1) => maybe_page_show_episodes(ctx, row),
        (ActiveView::Search, 0) => on_search_bucket_row(ctx, row),
        (ActiveView::Search, 1) => search::update_search_preview(ctx.state),
        // Other view/pane selections do not trigger lazy pagination or previews.
        _ => {}
    }
}

fn on_playlist_row(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(playlist) = ctx.state.playlists_page.items.get(row).cloned()
        && ctx.state.active_playlist_id.as_deref() != Some(playlist.id.as_str())
    {
        ctx.state.active_playlist_id = Some(playlist.id.clone());
        ctx.state.pane_cursors[1].reset();
        if !ctx.state.playlist_details.contains_key(&playlist.id) {
            request_playlist_items(ctx, &playlist.id, 0);
        }
    }
    let page = &ctx.state.playlists_page;
    if should_load_next_page(
        (ctx.state.playlists_phase, page.has_more()),
        (row, page.items.len()),
        PAGINATION_LOOKAHEAD,
    ) {
        ctx.state.playlists_phase = LoadPhase::LoadingMore;
        ctx.effects.push(Effect::LoadPlaylists {
            offset: ctx.state.playlists_page.next_offset(),
            limit: PAGE_LIMIT_DEFAULT,
        });
    }
}

fn maybe_page_playlist_items(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(pid) = ctx.state.active_playlist_id.clone()
        && let Some(PlaylistDetail::Loaded(page)) = ctx.state.playlist_details.get(&pid)
        && ctx.state.playlist_items_phase != LoadPhase::LoadingMore
        && page.has_more()
        && page.items.len() < MAX_LOADED_ITEMS
        && row + PAGINATION_LOOKAHEAD >= page.items.len()
    {
        let next = page.next_offset();
        request_playlist_items(ctx, &pid, next);
    }
}

fn on_artist_row(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(artist) = ctx.state.artists_page.items.get(row).cloned()
        && ctx.state.active_artist_id.as_deref() != Some(artist.id.as_str())
    {
        ctx.state.active_artist_id = Some(artist.id.clone());
        ctx.state.active_album_id = None;
        ctx.state.pane_cursors[1].reset();
        ctx.state.pane_cursors[2].reset();
        if !ctx.state.artist_albums.contains_key(&artist.id) {
            request_artist_albums(ctx, &artist.id, 0);
        } else if let Some(first_album) = ctx
            .state
            .artist_albums
            .get(&artist.id)
            .and_then(|p| p.items.first())
            .cloned()
        {
            ctx.state.active_album_id = Some(first_album.id.clone());
            if !ctx.state.album_tracks.contains_key(&first_album.id) {
                request_album_tracks(ctx, &first_album.id, 0);
            }
        } else {
            // Artist album cache is loaded and empty.
        }
    }
    let page = &ctx.state.artists_page;
    if should_load_next_page(
        (ctx.state.artists_phase, page.has_more()),
        (row, page.items.len()),
        PAGINATION_LOOKAHEAD,
    ) {
        ctx.state.artists_phase = LoadPhase::LoadingMore;
        ctx.effects.push(Effect::LoadFollowedArtists {
            after: ctx.state.artists_page.next_after.clone(),
            limit: PAGE_LIMIT_DEFAULT,
        });
    }
}

fn on_album_row(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(album) = ctx.state.active_artist_albums().get(row).cloned()
        && ctx.state.active_album_id.as_deref() != Some(album.id.as_str())
    {
        ctx.state.active_album_id = Some(album.id.clone());
        ctx.state.pane_cursors[2].reset();
        if !ctx.state.album_tracks.contains_key(&album.id) {
            request_album_tracks(ctx, &album.id, 0);
        }
    }
    if let Some(artist_id) = ctx.state.active_artist_id.clone()
        && let Some(page) = ctx.state.artist_albums.get(&artist_id)
        && should_load_next_page(
            (ctx.state.artist_albums_phase, page.has_more()),
            (row, page.items.len()),
            ALBUM_PAGINATION_LOOKAHEAD,
        )
    {
        let next = page.next_offset();
        request_artist_albums(ctx, &artist_id, next);
    }
}

fn maybe_page_album_tracks(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(album_id) = ctx.state.active_album_id.clone()
        && let Some(page) = ctx.state.album_tracks.get(&album_id)
        && should_load_next_page(
            (ctx.state.album_tracks_phase, page.has_more()),
            (row, page.items.len()),
            PAGINATION_LOOKAHEAD,
        )
    {
        let next = page.next_offset();
        request_album_tracks(ctx, &album_id, next);
    }
}

fn on_show_row(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(show) = ctx.state.shows_page.items.get(row).cloned()
        && ctx.state.active_show_id.as_deref() != Some(show.id.as_str())
    {
        ctx.state.active_show_id = Some(show.id.clone());
        ctx.state.pane_cursors[1].reset();
        if !ctx.state.show_episodes.contains_key(&show.id) {
            request_show_episodes(ctx, &show.id, 0);
        }
    }
    let page = &ctx.state.shows_page;
    if should_load_next_page(
        (ctx.state.shows_phase, page.has_more()),
        (row, page.items.len()),
        PAGINATION_LOOKAHEAD,
    ) {
        ctx.state.shows_phase = LoadPhase::LoadingMore;
        ctx.effects.push(Effect::LoadSavedShows {
            offset: ctx.state.shows_page.next_offset(),
            limit: PAGE_LIMIT_DEFAULT,
        });
    }
}

fn maybe_page_show_episodes(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(show_id) = ctx.state.active_show_id.clone()
        && let Some(page) = ctx.state.show_episodes.get(&show_id)
        && should_load_next_page(
            (ctx.state.show_episodes_phase, page.has_more()),
            (row, page.items.len()),
            PAGINATION_LOOKAHEAD,
        )
    {
        let next = page.next_offset();
        request_show_episodes(ctx, &show_id, next);
    }
}

fn on_search_bucket_row(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(&bucket) = SearchBucket::ALL.get(row)
        && ctx.state.search_bucket != bucket
    {
        ctx.state.search_bucket = bucket;
        ctx.state.pane_cursors[1].reset();
        ctx.state.pane_cursors[2].reset();
        search::update_search_preview(ctx.state);
    }
}
