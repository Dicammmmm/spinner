use std::sync::Arc;

use spinner_core::model::PlayRequest;
use spinner_core::ports::Player;
use spinner_core::reducer::{Action, Effect};
use tokio::sync::{mpsc, watch};
use tokio::task::{JoinHandle, JoinSet};

use crate::app::AppEvent;
use crate::app::effect_spawners::{spawn_login, spawn_player_op};
use crate::app::effects_catalog::{try_dispatch_catalog_detail, try_dispatch_catalog_lists};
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
        Effect::SkipPrev => spawn_player_op(ctx, |sp| async move {
            sp.prev_track().await?;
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
        | Effect::LoadCurrentUser
        | Effect::LoadConnectDevices
        | Effect::LoadAlbumDetail(_)
        | Effect::SetTrackLiked { .. }
        | Effect::CheckLibraryContains(_)
        | Effect::AddItemToPlaylist { .. }
        | Effect::PersistSettings(_)
        | Effect::OpenUrl(_)
        | Effect::StartLogin
        | Effect::CancelLogin
        | Effect::ClearClientCaches) => return Some(other),
    }
    None
}

#[expect(
    clippy::too_many_lines,
    reason = "flat exhaustive system effect dispatch table"
)]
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
        | Effect::LoadCurrentUser
        | Effect::LoadConnectDevices
        | Effect::LoadAlbumDetail(_)
        | Effect::SetTrackLiked { .. }
        | Effect::CheckLibraryContains(_)
        | Effect::AddItemToPlaylist { .. }
        | Effect::AddToQueue(_)
        | Effect::Play(_)
        | Effect::Pause
        | Effect::Resume
        | Effect::Seek(_)
        | Effect::SetVolume(_)
        | Effect::SetShuffle(_)
        | Effect::SetRepeat(_)
        | Effect::SkipNext
        | Effect::SkipPrev => {}
    }
}
