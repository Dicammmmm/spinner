use std::sync::Arc;

use spinner_core::model::{AlbumGroup, PlayRequest};
use spinner_core::ports::{ArtistAlbumsQuery, Catalog, PageRequest, Player};
use spinner_core::reducer::{Action, Effect};
use tokio::sync::{mpsc, watch};
use tokio::task::{JoinHandle, JoinSet};

use crate::app::AppEvent;
use crate::app::effect_spawners::{
    spawn_catalog, spawn_load_queue, spawn_login, spawn_player_op, spawn_playlist_items,
    spawn_search, spawn_search_drill,
};
use crate::soloist::player::SoloistPlayer;
use crate::spotify::auth::SpotifyAuth;
use crate::spotify::client::WebApiClient;
use crate::store::config::AppConfig;

pub(crate) struct EffectContext<'a> {
    pub web_client: Option<&'a Arc<WebApiClient>>,
    pub player: Option<Arc<SoloistPlayer>>,
    pub last_soloist_err: Option<String>,
    pub auth: Option<&'a Arc<SpotifyAuth>>,
    pub live_config: &'a mut AppConfig,
    pub event_tx: &'a mpsc::Sender<AppEvent>,
    pub login_cancel: Option<watch::Sender<bool>>,
    pub search_task: Option<JoinHandle<()>>,
    pub drill_task: Option<JoinHandle<()>>,
    pub tasks: &'a mut JoinSet<()>,
}

pub(crate) fn dispatch_effects(effects: Vec<Effect>, ctx: &mut EffectContext<'_>) {
    for effect in effects {
        dispatch_one(effect, ctx);
    }
}

fn dispatch_one(effect: Effect, ctx: &mut EffectContext<'_>) {
    if let Some(rest) = try_dispatch_catalog_lists(effect, ctx)
        && let Some(rest) = try_dispatch_catalog_detail(rest, ctx)
        && let Some(rest) = try_dispatch_player(rest, ctx)
    {
        dispatch_system(rest, ctx);
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "delegates remaining Effect variants to next stage"
)]
fn try_dispatch_catalog_lists(effect: Effect, ctx: &mut EffectContext<'_>) -> Option<Effect> {
    match effect {
        Effect::LoadLikedTracks { offset, limit } => spawn_catalog(ctx, move |c| async move {
            let page = c.liked_tracks(PageRequest::new(offset, limit)).await?;
            Ok(Action::LikedTracksLoaded {
                page,
                append: offset > 0,
            })
        }),
        Effect::LoadPlaylists { offset, limit } => spawn_catalog(ctx, move |c| async move {
            let page = c.user_playlists(PageRequest::new(offset, limit)).await?;
            Ok(Action::PlaylistsLoaded {
                page,
                append: offset > 0,
            })
        }),
        Effect::LoadFollowedArtists { after, limit } => {
            let append = after.is_some();
            spawn_catalog(ctx, move |c| async move {
                let page = c.followed_artists(after.as_deref(), limit).await?;
                Ok(Action::FollowedArtistsLoaded { page, append })
            });
        }
        Effect::LoadSavedShows { offset, limit } => spawn_catalog(ctx, move |c| async move {
            let page = c.saved_shows(PageRequest::new(offset, limit)).await?;
            Ok(Action::SavedShowsLoaded {
                page,
                append: offset > 0,
            })
        }),
        Effect::LoadQueue => spawn_load_queue(ctx),
        other => return Some(other),
    }
    None
}

#[expect(
    clippy::too_many_lines,
    reason = "flat exhaustive catalog detail dispatch"
)]
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "delegates remaining Effect variants to next stage"
)]
fn try_dispatch_catalog_detail(effect: Effect, ctx: &mut EffectContext<'_>) -> Option<Effect> {
    match effect {
        Effect::LoadPlaylistItems {
            playlist_id,
            offset,
            limit,
        } => {
            spawn_playlist_items(ctx, playlist_id, PageRequest::new(offset, limit));
        }
        Effect::LoadArtistAlbums {
            artist_id,
            offset,
            limit,
        } => {
            spawn_artist_albums(ctx, artist_id, PageRequest::new(offset, limit));
        }
        Effect::LoadAlbumTracks {
            album_id,
            offset,
            limit,
        } => spawn_catalog(ctx, move |c| async move {
            let page = c
                .album_tracks(&album_id, PageRequest::new(offset, limit))
                .await?;
            Ok(Action::AlbumTracksLoaded {
                album_id,
                page,
                append: offset > 0,
            })
        }),
        Effect::LoadShowEpisodes {
            show_id,
            offset,
            limit,
        } => spawn_catalog(ctx, move |c| async move {
            let page = c
                .show_episodes(&show_id, PageRequest::new(offset, limit))
                .await?;
            Ok(Action::ShowEpisodesLoaded {
                show_id,
                page,
                append: offset > 0,
            })
        }),
        Effect::RunSearch { seq, query } => spawn_search(ctx, seq, query),
        Effect::LoadSearchDrill {
            seq,
            kind,
            id,
            uri,
            title,
        } => {
            spawn_search_drill(ctx, (seq, kind), (id, uri, title));
        }
        other => return Some(other),
    }
    None
}

fn spawn_artist_albums(ctx: &mut EffectContext<'_>, artist_id: String, page: PageRequest) {
    spawn_catalog(ctx, move |c| async move {
        let groups = [
            AlbumGroup::Album,
            AlbumGroup::Single,
            AlbumGroup::Compilation,
            AlbumGroup::AppearsOn,
        ];
        let q = ArtistAlbumsQuery {
            artist_id: &artist_id,
            groups: &groups,
            page,
        };
        let loaded = c.artist_albums(q).await?;
        Ok(Action::ArtistAlbumsLoaded {
            artist_id,
            page: loaded,
            append: page.offset > 0,
        })
    });
}

#[expect(
    clippy::too_many_lines,
    reason = "flat exhaustive player effect dispatch table"
)]
fn try_dispatch_player(effect: Effect, ctx: &mut EffectContext<'_>) -> Option<Effect> {
    match effect {
        Effect::AddToQueue(uri) => spawn_player_op(ctx, move |sp| async move {
            sp.add_to_queue(&uri).await?;
            Ok(Some(Action::QueuedItem(uri)))
        }),
        Effect::Play(req) => spawn_player_op(ctx, move |sp| async move {
            sp.play(req).await?;
            Ok(None)
        }),
        Effect::Pause => spawn_player_op(ctx, |sp| async move {
            sp.pause().await?;
            Ok(None)
        }),
        Effect::Resume => spawn_player_op(ctx, |sp| async move {
            sp.play(PlayRequest::Resume).await?;
            Ok(None)
        }),
        Effect::Seek(ms) => spawn_player_op(ctx, move |sp| async move {
            sp.seek(ms).await?;
            Ok(None)
        }),
        Effect::SetVolume(vol) => spawn_player_op(ctx, move |sp| async move {
            sp.set_volume(vol).await?;
            Ok(None)
        }),
        Effect::SetShuffle(on) => spawn_player_op(ctx, move |sp| async move {
            sp.set_shuffle(on).await?;
            Ok(None)
        }),
        Effect::SetRepeat(mode) => spawn_player_op(ctx, move |sp| async move {
            sp.set_repeat(mode).await?;
            Ok(None)
        }),
        Effect::SkipNext => spawn_player_op(ctx, |sp| async move {
            sp.next_track().await?;
            Ok(None)
        }),
        other @ (Effect::LoadLikedTracks { .. }
        | Effect::LoadPlaylists { .. }
        | Effect::LoadPlaylistItems { .. }
        | Effect::LoadFollowedArtists { .. }
        | Effect::LoadArtistAlbums { .. }
        | Effect::LoadAlbumTracks { .. }
        | Effect::LoadSavedShows { .. }
        | Effect::LoadShowEpisodes { .. }
        | Effect::RunSearch { .. }
        | Effect::LoadSearchDrill { .. }
        | Effect::LoadQueue
        | Effect::PersistSettings(_)
        | Effect::OpenUrl(_)
        | Effect::StartLogin
        | Effect::CancelLogin
        | Effect::ClearClientCaches) => return Some(other),
    }
    None
}

fn dispatch_system(effect: Effect, ctx: &mut EffectContext<'_>) {
    match effect {
        Effect::PersistSettings(settings) => {
            ctx.live_config.apply_persisted_settings(&settings);
            if let Err(err) = ctx.live_config.save_default() {
                tracing::warn!("failed to persist settings to config.toml: {err}");
            }
        }
        Effect::OpenUrl(url) => crate::spotify::auth::open_browser_url(&url),
        Effect::StartLogin => spawn_login(ctx),
        Effect::CancelLogin => {
            if let Some(tx) = ctx.login_cancel.take() {
                // Login task may already have completed.
                let _ = tx.send(true);
            }
        }
        Effect::ClearClientCaches => {
            if let Some(c) = ctx.web_client {
                c.clear_caches();
            }
        }
        Effect::LoadLikedTracks { .. }
        | Effect::LoadPlaylists { .. }
        | Effect::LoadPlaylistItems { .. }
        | Effect::LoadFollowedArtists { .. }
        | Effect::LoadArtistAlbums { .. }
        | Effect::LoadAlbumTracks { .. }
        | Effect::LoadSavedShows { .. }
        | Effect::LoadShowEpisodes { .. }
        | Effect::RunSearch { .. }
        | Effect::LoadSearchDrill { .. }
        | Effect::LoadQueue
        | Effect::AddToQueue(_)
        | Effect::Play(_)
        | Effect::Pause
        | Effect::Resume
        | Effect::Seek(_)
        | Effect::SetVolume(_)
        | Effect::SetShuffle(_)
        | Effect::SetRepeat(_)
        | Effect::SkipNext => {}
    }
}
