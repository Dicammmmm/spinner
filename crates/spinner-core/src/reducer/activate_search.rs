use crate::model::{BestMatch, PlayRequest, PlayableItem};
use crate::reducer::ReducerCtx;
use crate::reducer::activate::{PLAY_URIS_WINDOW, build_track_uris_request};
use crate::reducer::playback::start_playing_item;
use crate::reducer::playback_controls::play_context_now;
use crate::reducer::search;
use crate::state::{PlayingContext, SearchBucket, SearchDrillState};

#[expect(
    clippy::too_many_lines,
    reason = "flat exhaustive SearchBucket activation match"
)]
pub(crate) fn activate_search_result(ctx: &mut ReducerCtx<'_>, row: usize) {
    match ctx.state.search_bucket {
        SearchBucket::TopMatch => activate_top_match(ctx),
        SearchBucket::Tracks => {
            let visible = ctx.state.visible_search_tracks();
            if let Some(track) = visible.get(row).copied().cloned() {
                let uris: Vec<String> = visible
                    .iter()
                    .skip(row)
                    .take(PLAY_URIS_WINDOW)
                    .map(|tr| tr.uri.clone())
                    .collect();
                let req = build_track_uris_request(uris, track.uri.clone());
                start_playing_item(
                    ctx,
                    PlayableItem::Track(track),
                    (PlayingContext::SearchTracks { index: row }, req),
                );
            }
        }
        SearchBucket::Episodes => {
            if let Some(episode) = ctx.state.search_results.episodes.items.get(row).cloned() {
                let req = PlayRequest::Item {
                    uri: episode.uri.clone(),
                    position_ms: episode.resume_position_ms(),
                };
                start_playing_item(
                    ctx,
                    PlayableItem::Episode(episode),
                    (PlayingContext::SearchEpisodes { index: row }, req),
                );
            }
        }
        SearchBucket::Artists => {
            if let Some(artist) = ctx.state.search_results.artists.items.get(row).cloned() {
                let is_shuffle = ctx.state.playback.shuffle;
                play_context_now(ctx, (artist.uri, artist.name, "artist"), Some(is_shuffle));
            }
        }
        SearchBucket::Albums => {
            if let Some(album) = ctx.state.search_results.albums.items.get(row).cloned() {
                let is_shuffle = ctx.state.playback.shuffle;
                play_context_now(ctx, (album.uri, album.name, "album"), Some(is_shuffle));
            }
        }
        SearchBucket::Playlists => {
            if let Some(playlist) = ctx.state.search_results.playlists.items.get(row).cloned() {
                let is_shuffle = ctx.state.playback.shuffle;
                play_context_now(
                    ctx,
                    (playlist.uri, playlist.name, "playlist"),
                    Some(is_shuffle),
                );
            }
        }
        SearchBucket::Shows => {
            ctx.state.focused_pane = 2;
            search::trigger_search_drill_now(ctx);
        }
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "flat exhaustive BestMatch activation match"
)]
fn activate_top_match(ctx: &mut ReducerCtx<'_>) {
    enum TopAction {
        PlayTrack(crate::model::Track),
        PlayEpisode(crate::model::Episode),
        PlayContext(String, String, &'static str),
        DrillShow,
    }
    let action = match ctx.state.search_results.best_match.as_ref() {
        Some(BestMatch::Track(track)) => TopAction::PlayTrack(track.clone()),
        Some(BestMatch::Episode(episode)) => TopAction::PlayEpisode(episode.clone()),
        Some(BestMatch::Artist(artist)) => {
            TopAction::PlayContext(artist.uri.clone(), artist.name.clone(), "artist")
        }
        Some(BestMatch::Album(album)) => {
            TopAction::PlayContext(album.uri.clone(), album.name.clone(), "album")
        }
        Some(BestMatch::Playlist(playlist)) => {
            TopAction::PlayContext(playlist.uri.clone(), playlist.name.clone(), "playlist")
        }
        Some(BestMatch::Show(_)) => TopAction::DrillShow,
        None => return,
    };
    match action {
        TopAction::PlayTrack(track) => {
            let req = PlayRequest::Item {
                uri: track.uri.clone(),
                position_ms: None,
            };
            start_playing_item(
                ctx,
                PlayableItem::Track(track),
                (PlayingContext::SearchTracks { index: 0 }, req),
            );
        }
        TopAction::PlayEpisode(episode) => {
            let req = PlayRequest::Item {
                uri: episode.uri.clone(),
                position_ms: episode.resume_position_ms(),
            };
            start_playing_item(
                ctx,
                PlayableItem::Episode(episode),
                (PlayingContext::SearchEpisodes { index: 0 }, req),
            );
        }
        TopAction::PlayContext(uri, name, kind) => {
            let is_shuffle = ctx.state.playback.shuffle;
            play_context_now(ctx, (uri, name, kind), Some(is_shuffle));
        }
        TopAction::DrillShow => {
            ctx.state.focused_pane = 2;
            search::trigger_search_drill_now(ctx);
        }
    }
}

pub(crate) fn activate_search_drill_item(ctx: &mut ReducerCtx<'_>, row: usize) {
    if let SearchDrillState::Tracks { context_uri, .. } = &ctx.state.search_drill {
        let context_uri = context_uri.clone();
        if let Some(item) = ctx
            .state
            .visible_search_drill_items()
            .get(row)
            .copied()
            .cloned()
        {
            let uri = item.uri().to_string();
            let pos = item.resume_position_ms();
            let req = match context_uri {
                Some(ctx_uri) => {
                    ctx.state.playback.context_uri = Some(ctx_uri.clone());
                    PlayRequest::Context {
                        context_uri: ctx_uri,
                        offset_uri: Some(uri),
                        position_ms: pos,
                        shuffle: None,
                    }
                }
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
}
