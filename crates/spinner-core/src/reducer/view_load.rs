use crate::reducer::catalog_req::{
    PAGE_LIMIT_DEFAULT, request_album_tracks, request_artist_albums, request_playlist_items,
    request_show_episodes,
};
use crate::reducer::search;
use crate::reducer::{Effect, ReducerCtx};
use crate::state::{ActiveView, AuthStatus, LoadPhase};

pub(crate) fn ensure_view_loaded(ctx: &mut ReducerCtx<'_>, view: ActiveView) {
    if !matches!(ctx.state.auth_status, AuthStatus::Authenticated { .. }) {
        return;
    }
    match view {
        ActiveView::Liked => maybe_load_liked(ctx),
        ActiveView::Playlists => maybe_load_playlists(ctx),
        ActiveView::Artists => maybe_load_artists(ctx),
        ActiveView::Podcasts => maybe_load_shows(ctx),
        ActiveView::Settings | ActiveView::Search => {}
    }
}

fn maybe_load_liked(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.liked_phase == LoadPhase::Idle {
        ctx.state.liked_phase = LoadPhase::Loading;
        ctx.effects.push(Effect::LoadLikedTracks {
            offset: 0,
            limit: PAGE_LIMIT_DEFAULT,
        });
    }
}

fn maybe_load_playlists(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.playlists_phase == LoadPhase::Idle {
        ctx.state.playlists_phase = LoadPhase::Loading;
        ctx.effects.push(Effect::LoadPlaylists {
            offset: 0,
            limit: PAGE_LIMIT_DEFAULT,
        });
    }
}

fn maybe_load_artists(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.artists_phase == LoadPhase::Idle {
        ctx.state.artists_phase = LoadPhase::Loading;
        ctx.effects.push(Effect::LoadFollowedArtists {
            after: None,
            limit: PAGE_LIMIT_DEFAULT,
        });
    }
}

fn maybe_load_shows(ctx: &mut ReducerCtx<'_>) {
    if ctx.state.shows_phase == LoadPhase::Idle {
        ctx.state.shows_phase = LoadPhase::Loading;
        ctx.effects.push(Effect::LoadSavedShows {
            offset: 0,
            limit: PAGE_LIMIT_DEFAULT,
        });
    }
}

pub(crate) fn ensure_focused_child_loaded(ctx: &mut ReducerCtx<'_>) {
    match (ctx.state.active_view, ctx.state.focused_pane) {
        (ActiveView::Playlists, 1) => {
            if let Some(id) = ctx.state.active_playlist_id.clone()
                && !ctx.state.playlist_details.contains_key(&id)
            {
                request_playlist_items(ctx, &id, 0);
            }
        }
        (ActiveView::Artists, 1) => {
            if let Some(id) = ctx.state.active_artist_id.clone()
                && !ctx.state.artist_albums.contains_key(&id)
            {
                request_artist_albums(ctx, &id, 0);
            }
        }
        (ActiveView::Artists, 2) => {
            if let Some(id) = ctx.state.active_album_id.clone()
                && !ctx.state.album_tracks.contains_key(&id)
            {
                request_album_tracks(ctx, &id, 0);
            }
        }
        (ActiveView::Podcasts, 1) => {
            if let Some(id) = ctx.state.active_show_id.clone()
                && !ctx.state.show_episodes.contains_key(&id)
            {
                request_show_episodes(ctx, &id, 0);
            }
        }
        (ActiveView::Search, 2) => search::trigger_search_drill_now(ctx),
        // Other view/pane combinations do not have a lazy child collection.
        _ => {}
    }
}
