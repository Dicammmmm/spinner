use crate::keybindings::BindableAction;
use crate::model::{BestMatch, PlayRequest, PlayableItem};
use crate::reducer::ReducerCtx;
use crate::reducer::navigation::ensure_focused_child_loaded;
use crate::reducer::playback::start_playing_item;
use crate::reducer::search;
use crate::reducer::settings::apply_setting_adjust;
use crate::state::{ActiveView, InputMode, PlayingContext, SearchBucket, SearchDrillState};

pub(crate) fn activate_selected(ctx: &mut ReducerCtx<'_>) {
    let pane = ctx
        .state
        .focused_pane
        .min(ctx.state.pane_count().saturating_sub(1));
    let row = ctx.state.pane_cursors[pane].selected;
    match (ctx.state.active_view, pane) {
        (ActiveView::Liked, 0) => activate_liked(ctx, row),
        (ActiveView::Playlists, 0) | (ActiveView::Podcasts, 0) => {
            ctx.state.focused_pane = 1;
            ensure_focused_child_loaded(ctx);
        }
        (ActiveView::Playlists, 1) => activate_playlist_item(ctx, row),
        (ActiveView::Artists, 0) => {
            ctx.state.focused_pane = 1;
            ensure_focused_child_loaded(ctx);
        }
        (ActiveView::Artists, 1) => {
            ctx.state.focused_pane = 2;
            ensure_focused_child_loaded(ctx);
        }
        (ActiveView::Artists, 2) => activate_album_track(ctx, row),
        (ActiveView::Podcasts, 1) => activate_show_episode(ctx, row),
        (ActiveView::Queue, 0) => activate_queue_item(ctx, row),
        (ActiveView::Settings, 0) => apply_setting_adjust(ctx, 1),
        (ActiveView::Settings, 1) => start_rebind_selected(ctx, row),
        (ActiveView::Search, 0) => ctx.state.focused_pane = 1,
        (ActiveView::Search, 1) => activate_search_result(ctx, row),
        (ActiveView::Search, 2) => activate_search_drill_item(ctx, row),
        _ => {}
    }
}

fn activate_liked(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(track) = ctx.state.liked_page.items.get(row).cloned() {
        let req = PlayRequest::Item {
            uri: track.uri.clone(),
            position_ms: None,
        };
        start_playing_item(
            ctx,
            PlayableItem::Track(track),
            (PlayingContext::Liked { index: row }, req),
        );
    }
}

fn activate_playlist_item(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(playlist) = ctx.state.active_playlist().cloned()
        && let Some(item) = ctx.state.active_playlist_items().get(row).cloned()
    {
        let req = PlayRequest::Context {
            context_uri: playlist.uri.clone(),
            offset_uri: Some(item.uri().to_string()),
            position_ms: item.resume_position_ms(),
        };
        let pctx = PlayingContext::Playlist {
            playlist_id: playlist.id,
            playlist_uri: playlist.uri,
            index: row,
        };
        start_playing_item(ctx, item, (pctx, req));
    }
}

fn activate_album_track(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(album) = ctx.state.active_album().cloned()
        && let Some(track) = ctx.state.active_album_tracks().get(row).cloned()
    {
        let req = PlayRequest::Context {
            context_uri: album.uri.clone(),
            offset_uri: Some(track.uri.clone()),
            position_ms: None,
        };
        let pctx = PlayingContext::Album {
            album_id: album.id,
            album_uri: album.uri,
            index: row,
        };
        start_playing_item(ctx, PlayableItem::Track(track), (pctx, req));
    }
}

fn activate_show_episode(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let Some(show_id) = ctx.state.active_show_id.clone()
        && let Some(ep) = ctx.state.active_show_episodes().get(row).cloned()
    {
        let req = PlayRequest::Item {
            uri: ep.uri.clone(),
            position_ms: ep.resume_position_ms(),
        };
        let pctx = PlayingContext::Show {
            show_id,
            index: row,
        };
        start_playing_item(ctx, PlayableItem::Episode(ep), (pctx, req));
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

fn activate_search_result(ctx: &mut ReducerCtx<'_>, row: usize) {
    match ctx.state.search_bucket {
        SearchBucket::TopMatch => activate_top_match(ctx),
        SearchBucket::Tracks => {
            if let Some(t) = ctx.state.search_results.tracks.items.get(row).cloned() {
                let req = PlayRequest::Item {
                    uri: t.uri.clone(),
                    position_ms: None,
                };
                start_playing_item(
                    ctx,
                    PlayableItem::Track(t),
                    (PlayingContext::SearchTracks { index: row }, req),
                );
            }
        }
        SearchBucket::Episodes => {
            if let Some(ep) = ctx.state.search_results.episodes.items.get(row).cloned() {
                let req = PlayRequest::Item {
                    uri: ep.uri.clone(),
                    position_ms: ep.resume_position_ms(),
                };
                start_playing_item(
                    ctx,
                    PlayableItem::Episode(ep),
                    (PlayingContext::SearchEpisodes { index: row }, req),
                );
            }
        }
        SearchBucket::Artists
        | SearchBucket::Albums
        | SearchBucket::Playlists
        | SearchBucket::Shows => {
            ctx.state.focused_pane = 2;
            search::trigger_search_drill_now(ctx);
        }
    }
}

fn activate_top_match(ctx: &mut ReducerCtx<'_>) {
    match ctx.state.search_results.best_match.clone() {
        Some(BestMatch::Track(t)) => {
            let req = PlayRequest::Item {
                uri: t.uri.clone(),
                position_ms: None,
            };
            start_playing_item(
                ctx,
                PlayableItem::Track(t),
                (PlayingContext::SearchTracks { index: 0 }, req),
            );
        }
        Some(BestMatch::Episode(ep)) => {
            let req = PlayRequest::Item {
                uri: ep.uri.clone(),
                position_ms: ep.resume_position_ms(),
            };
            start_playing_item(
                ctx,
                PlayableItem::Episode(ep),
                (PlayingContext::SearchEpisodes { index: 0 }, req),
            );
        }
        Some(
            BestMatch::Artist(_)
            | BestMatch::Album(_)
            | BestMatch::Playlist(_)
            | BestMatch::Show(_),
        ) => {
            ctx.state.focused_pane = 2;
            search::trigger_search_drill_now(ctx);
        }
        None => {}
    }
}

fn activate_search_drill_item(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let SearchDrillState::Tracks {
        context_uri, items, ..
    } = &ctx.state.search_drill
        && let Some(item) = items.get(row).cloned()
    {
        let uri = item.uri().to_string();
        let pos = item.resume_position_ms();
        let req = match context_uri.clone() {
            Some(c) => PlayRequest::Context {
                context_uri: c,
                offset_uri: Some(uri),
                position_ms: pos,
            },
            None => PlayRequest::Item {
                uri,
                position_ms: pos,
            },
        };
        start_playing_item(
            ctx,
            item,
            (PlayingContext::SearchTracks { index: row }, req),
        );
    }
}
