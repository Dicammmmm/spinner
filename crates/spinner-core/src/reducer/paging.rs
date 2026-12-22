use crate::reducer::Effect;
use crate::reducer::ReducerCtx;
use crate::reducer::catalog_req::{
    request_album_tracks, request_artist_albums, request_playlist_items, request_show_episodes,
};
use crate::reducer::search;
use crate::state::{
    ActiveView, LoadPhase, PAGINATION_LOOKAHEAD, PlaylistDetail, SearchBucket, SearchDrillState,
};

pub(crate) fn on_pane_selection_changed(ctx: &mut ReducerCtx<'_>, pane: usize) {
    let row = ctx.state.pane_cursors[pane].selected;
    match (ctx.state.active_view, pane) {
        (ActiveView::Liked, 0) if ctx.state.liked_phase == LoadPhase::Loaded => {
            if ctx.state.liked_page.has_more()
                && row + PAGINATION_LOOKAHEAD >= ctx.state.liked_page.items.len()
            {
                ctx.state.liked_phase = LoadPhase::LoadingMore;
                ctx.effects.push(Effect::LoadLikedTracks {
                    offset: ctx.state.liked_page.next_offset(),
                    limit: 50,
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
        (ActiveView::Search, 1) => search::schedule_search_drill(ctx.state),
        _ => {}
    }
}

fn on_playlist_row(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(p) = ctx.state.playlists_page.items.get(row).cloned()
        && ctx.state.active_playlist_id.as_deref() != Some(p.id.as_str())
    {
        ctx.state.active_playlist_id = Some(p.id.clone());
        ctx.state.pane_cursors[1].reset();
        if !ctx.state.playlist_details.contains_key(&p.id) {
            request_playlist_items(ctx, &p.id, 0);
        }
    }
    if ctx.state.playlists_phase == LoadPhase::Loaded
        && ctx.state.playlists_page.has_more()
        && row + PAGINATION_LOOKAHEAD >= ctx.state.playlists_page.items.len()
    {
        ctx.state.playlists_phase = LoadPhase::LoadingMore;
        ctx.effects.push(Effect::LoadPlaylists {
            offset: ctx.state.playlists_page.next_offset(),
            limit: 50,
        });
    }
}

fn maybe_page_playlist_items(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(pid) = ctx.state.active_playlist_id.clone()
        && let Some(PlaylistDetail::Loaded(page)) = ctx.state.playlist_details.get(&pid)
        && ctx.state.playlist_items_phase != LoadPhase::LoadingMore
        && page.has_more()
        && row + PAGINATION_LOOKAHEAD >= page.items.len()
    {
        let next = page.next_offset();
        request_playlist_items(ctx, &pid, next);
    }
}

fn on_artist_row(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(a) = ctx.state.artists_page.items.get(row).cloned()
        && ctx.state.active_artist_id.as_deref() != Some(a.id.as_str())
    {
        ctx.state.active_artist_id = Some(a.id.clone());
        ctx.state.active_album_id = None;
        ctx.state.pane_cursors[1].reset();
        ctx.state.pane_cursors[2].reset();
        if !ctx.state.artist_albums.contains_key(&a.id) {
            request_artist_albums(ctx, &a.id, 0);
        } else if let Some(first_al) = ctx
            .state
            .artist_albums
            .get(&a.id)
            .and_then(|p| p.items.first())
            .cloned()
        {
            ctx.state.active_album_id = Some(first_al.id.clone());
            if !ctx.state.album_tracks.contains_key(&first_al.id) {
                request_album_tracks(ctx, &first_al.id, 0);
            }
        }
    }
    if ctx.state.artists_phase == LoadPhase::Loaded
        && ctx.state.artists_page.has_more()
        && row + PAGINATION_LOOKAHEAD >= ctx.state.artists_page.items.len()
    {
        ctx.state.artists_phase = LoadPhase::LoadingMore;
        ctx.effects.push(Effect::LoadFollowedArtists {
            after: ctx.state.artists_page.next_after.clone(),
            limit: 50,
        });
    }
}

fn on_album_row(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(al) = ctx.state.active_artist_albums().get(row).cloned()
        && ctx.state.active_album_id.as_deref() != Some(al.id.as_str())
    {
        ctx.state.active_album_id = Some(al.id.clone());
        ctx.state.pane_cursors[2].reset();
        if !ctx.state.album_tracks.contains_key(&al.id) {
            request_album_tracks(ctx, &al.id, 0);
        }
    }
    if let Some(artist_id) = ctx.state.active_artist_id.clone()
        && let Some(page) = ctx.state.artist_albums.get(&artist_id)
        && ctx.state.artist_albums_phase == LoadPhase::Loaded
        && page.has_more()
        && row + 3 >= page.items.len()
    {
        let next = page.next_offset();
        request_artist_albums(ctx, &artist_id, next);
    }
}

fn maybe_page_album_tracks(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(album_id) = ctx.state.active_album_id.clone()
        && let Some(page) = ctx.state.album_tracks.get(&album_id)
        && ctx.state.album_tracks_phase == LoadPhase::Loaded
        && page.has_more()
        && row + PAGINATION_LOOKAHEAD >= page.items.len()
    {
        let next = page.next_offset();
        request_album_tracks(ctx, &album_id, next);
    }
}

fn on_show_row(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(s) = ctx.state.shows_page.items.get(row).cloned()
        && ctx.state.active_show_id.as_deref() != Some(s.id.as_str())
    {
        ctx.state.active_show_id = Some(s.id.clone());
        ctx.state.pane_cursors[1].reset();
        if !ctx.state.show_episodes.contains_key(&s.id) {
            request_show_episodes(ctx, &s.id, 0);
        }
    }
    if ctx.state.shows_phase == LoadPhase::Loaded
        && ctx.state.shows_page.has_more()
        && row + PAGINATION_LOOKAHEAD >= ctx.state.shows_page.items.len()
    {
        ctx.state.shows_phase = LoadPhase::LoadingMore;
        ctx.effects.push(Effect::LoadSavedShows {
            offset: ctx.state.shows_page.next_offset(),
            limit: 50,
        });
    }
}

fn maybe_page_show_episodes(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(show_id) = ctx.state.active_show_id.clone()
        && let Some(page) = ctx.state.show_episodes.get(&show_id)
        && ctx.state.show_episodes_phase == LoadPhase::Loaded
        && page.has_more()
        && row + PAGINATION_LOOKAHEAD >= page.items.len()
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
        ctx.state.search_drill = SearchDrillState::Empty;
        ctx.state.drill_debounce_ticks_left = None;
    }
}
