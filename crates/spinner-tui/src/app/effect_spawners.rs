use std::sync::Arc;

use spinner_core::model::{AlbumGroup, ApiError, PlayableItem};
use spinner_core::ports::{ArtistAlbumsQuery, Catalog, PageRequest, Player};
use spinner_core::reducer::{Action, SearchDrillKind};
use spinner_core::state::AuthStatus;
use tokio::sync::watch;

use crate::app::AppEvent;
use crate::app::effects::EffectContext;
use crate::soloist::player::SoloistPlayer;
use crate::spotify::client::WebApiClient;

pub(crate) fn spawn_playlist_items(
    ctx: &mut EffectContext<'_>,
    playlist_id: String,
    page: PageRequest,
) {
    let Some(c) = ctx.web_client.cloned() else {
        return;
    };
    let tx = ctx.event_tx.clone();
    ctx.tasks.spawn(async move {
        let act = match c.playlist_items(&playlist_id, page).await {
            Ok(loaded) => Action::PlaylistItemsLoaded {
                playlist_id,
                page: loaded,
                append: page.offset > 0,
            },
            Err(ApiError::EditorialPlaylistUnavailable) => {
                Action::PlaylistEditorialUnavailable { playlist_id }
            }
            Err(err) => Action::ErrorOccurred(err),
        };
        // Ignore if event loop exited during shutdown.
        let _ = tx.send(AppEvent::action(act)).await;
    });
}

pub(crate) fn spawn_search(ctx: &mut EffectContext<'_>, seq: u64, query: String) {
    if let Some(prev) = ctx.search_task.take() {
        prev.abort();
    }
    let Some(c) = ctx.web_client.cloned() else {
        return;
    };
    let tx = ctx.event_tx.clone();
    ctx.search_task = Some(tokio::spawn(async move {
        let act = match c.search(&query, 10).await {
            Ok(results) => Action::SearchResultsLoaded {
                seq,
                results: Box::new(results),
            },
            Err(err) => Action::ErrorOccurred(err),
        };
        // Ignore if event loop exited during shutdown.
        let _ = tx.send(AppEvent::action(act)).await;
    }));
}

pub(crate) fn spawn_search_drill(
    ctx: &mut EffectContext<'_>,
    meta: (u64, SearchDrillKind),
    target: (String, String, String),
) {
    if let Some(prev) = ctx.drill_task.take() {
        prev.abort();
    }
    let Some(c) = ctx.web_client.cloned() else {
        return;
    };
    let (seq, kind) = meta;
    let (id, uri, title) = target;
    let tx = ctx.event_tx.clone();
    ctx.drill_task = Some(tokio::spawn(async move {
        let act = match fetch_drill(&c, kind, (&id, &uri, &title)).await {
            Ok((context_uri, items)) => Action::SearchDrillLoaded {
                seq,
                title,
                context_uri,
                items,
            },
            Err(ApiError::EditorialPlaylistUnavailable) => {
                Action::SearchDrillEditorialUnavailable { seq }
            }
            Err(err) => Action::ErrorOccurred(err),
        };
        // Ignore if event loop exited during shutdown.
        let _ = tx.send(AppEvent::action(act)).await;
    }));
}

async fn fetch_drill(
    c: &WebApiClient,
    kind: SearchDrillKind,
    target: (&str, &str, &str),
) -> Result<(Option<String>, Vec<PlayableItem>), ApiError> {
    let (id, uri, title) = target;
    match kind {
        SearchDrillKind::Album => c.album_tracks(id, PageRequest::new(0, 50)).await.map(|p| {
            let items = p
                .items
                .into_iter()
                .map(|mut t| {
                    if t.album.name.is_empty() {
                        t.album.name = title.to_string();
                    }
                    PlayableItem::Track(t)
                })
                .collect();
            (Some(uri.to_string()), items)
        }),
        SearchDrillKind::Playlist => c
            .playlist_items(id, PageRequest::new(0, 100))
            .await
            .map(|p| (Some(uri.to_string()), p.items)),
        SearchDrillKind::Show => c.show_episodes(id, PageRequest::new(0, 50)).await.map(|p| {
            let items = p
                .items
                .into_iter()
                .map(|mut ep| {
                    if ep.show_name.is_empty() {
                        ep.show_name = title.to_string();
                    }
                    PlayableItem::Episode(ep)
                })
                .collect();
            (None, items)
        }),
        SearchDrillKind::Artist => fetch_artist_drill(c, id).await,
    }
}

async fn fetch_artist_drill(
    c: &WebApiClient,
    id: &str,
) -> Result<(Option<String>, Vec<PlayableItem>), ApiError> {
    let groups = [AlbumGroup::Album, AlbumGroup::Single];
    let q = ArtistAlbumsQuery {
        artist_id: id,
        groups: &groups,
        page: PageRequest::new(0, 10),
    };
    let albums = c.artist_albums(q).await?;
    let Some(first) = albums.items.first() else {
        return Ok((None, Vec::new()));
    };
    let tracks = c.album_tracks(&first.id, PageRequest::new(0, 50)).await?;
    let album_name = first.name.clone();
    let items = tracks
        .items
        .into_iter()
        .map(|mut t| {
            if t.album.name.is_empty() {
                t.album.name.clone_from(&album_name);
            }
            PlayableItem::Track(t)
        })
        .collect();
    Ok((Some(first.uri.clone()), items))
}

pub(crate) fn spawn_load_queue(ctx: &mut EffectContext<'_>) {
    let Some(p) = ctx.player.clone() else { return };
    let tx = ctx.event_tx.clone();
    ctx.tasks.spawn(async move {
        let act = match p.queue().await {
            Ok(q) => Action::QueueLoaded(q),
            Err(err) => Action::ErrorOccurred(err),
        };
        // Ignore if event loop exited during shutdown.
        let _ = tx.send(AppEvent::action(act)).await;
    });
}

pub(crate) fn spawn_login(ctx: &mut EffectContext<'_>) {
    let Some(auth_ref) = ctx.auth else {
        // Channel is live during event loop dispatch.
        let _ = ctx
            .event_tx
            .try_send(AppEvent::action(Action::ErrorOccurred(ApiError::Config(
                "SPINNER_CLIENT_ID is not set".to_string(),
            ))));
        return;
    };
    let (cancel_tx, cancel_rx) = watch::channel(false);
    ctx.login_cancel = Some(cancel_tx);
    let a = Arc::clone(auth_ref);
    let tx = ctx.event_tx.clone();
    ctx.tasks.spawn(async move {
        match a.login_interactive(Some(cancel_rx)).await {
            Ok(_) => {
                // Shutdown-safe send.
                let _ = tx
                    .send(AppEvent::action(Action::AuthResolved(
                        AuthStatus::Authenticated {
                            days_since_authorized: 0,
                        },
                    )))
                    .await;
            }
            Err(ApiError::AuthCancelled) => {
                // Shutdown-safe send.
                let _ = tx
                    .send(AppEvent::action(Action::AuthResolved(
                        AuthStatus::LoggedOut,
                    )))
                    .await;
            }
            Err(err) => {
                // Ignore if event loop exited during shutdown.
                let _ = tx
                    .send(AppEvent::action(Action::AuthResolved(
                        AuthStatus::LoggedOut,
                    )))
                    .await;
                // Ignore if event loop exited during shutdown.
                let _ = tx.send(AppEvent::action(Action::ErrorOccurred(err))).await;
            }
        }
    });
}

pub(crate) fn spawn_catalog<F, Fut>(ctx: &mut EffectContext<'_>, op: F)
where
    F: FnOnce(Arc<WebApiClient>) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Result<Action, ApiError>> + Send + 'static,
{
    let Some(c) = ctx.web_client.cloned() else {
        return;
    };
    let tx = ctx.event_tx.clone();
    ctx.tasks.spawn(async move {
        let act = op(c).await.unwrap_or_else(Action::ErrorOccurred);
        // Ignore if event loop exited during shutdown.
        let _ = tx.send(AppEvent::action(act)).await;
    });
}

pub(crate) fn spawn_player_op<F, Fut>(ctx: &mut EffectContext<'_>, op: F)
where
    F: FnOnce(Arc<SoloistPlayer>) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Result<Option<Action>, ApiError>> + Send + 'static,
{
    let tx = ctx.event_tx.clone();
    let Some(sp) = ctx.player.clone() else {
        let msg = ctx
            .last_soloist_err
            .clone()
            .unwrap_or_else(|| "Soloist is still starting...".to_string());
        // Best-effort error delivery when Soloist is not yet connected.
        let _ = tx.try_send(AppEvent::action(Action::ErrorOccurred(
            ApiError::PlayerUnavailable(msg),
        )));
        return;
    };
    ctx.tasks.spawn(async move {
        match op(sp).await {
            Ok(Some(action)) => {
                // Shutdown-safe send.
                let _ = tx.send(AppEvent::action(action)).await;
            }
            Ok(None) => {}
            Err(err) => {
                // Shutdown-safe send.
                let _ = tx.send(AppEvent::action(Action::ErrorOccurred(err))).await;
            }
        }
    });
}
