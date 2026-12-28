use spinner_core::model::AlbumGroup;
use spinner_core::ports::{ArtistAlbumsQuery, Catalog, PageRequest};
use spinner_core::reducer::{Action, Effect};

use crate::app::effect_spawners::{
    spawn_catalog, spawn_load_queue, spawn_playlist_items, spawn_search, spawn_search_drill,
};
use crate::app::effects::EffectContext;

#[expect(
    clippy::too_many_lines,
    reason = "flat exhaustive catalog and library effect dispatch"
)]
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "delegates remaining Effect variants to next stage"
)]
pub(crate) fn try_dispatch_catalog_lists(
    effect: Effect,
    ctx: &mut EffectContext<'_>,
) -> Option<Effect> {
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
        Effect::LoadCurrentUser => spawn_catalog(ctx, |c| async move {
            let profile = c.current_user().await?;
            Ok(Action::UserProfileLoaded(profile))
        }),
        Effect::LoadConnectDevices => spawn_catalog(ctx, |c| async move {
            let devices = c.connect_devices().await?;
            Ok(Action::ConnectDevicesLoaded(devices))
        }),
        Effect::LoadAlbumDetail(album_id) => spawn_catalog(ctx, move |c| async move {
            let album = c.album_detail(&album_id).await?;
            Ok(Action::AlbumDetailLoaded(album))
        }),
        Effect::SetTrackLiked { uri, liked } => spawn_catalog(ctx, move |c| async move {
            if liked {
                c.save_to_library(std::slice::from_ref(&uri)).await?;
            } else {
                c.remove_from_library(std::slice::from_ref(&uri)).await?;
            }
            Ok(Action::LikeToggled { uri, liked })
        }),
        Effect::CheckLibraryContains(uris) => spawn_catalog(ctx, move |c| async move {
            let flags = c.check_library_contains(&uris).await?;
            let entries = uris.into_iter().zip(flags).collect();
            Ok(Action::LibraryContainsLoaded(entries))
        }),
        Effect::AddItemToPlaylist {
            playlist_id,
            playlist_name,
            track_uri,
            track_name,
        } => spawn_catalog(ctx, move |c| async move {
            c.add_items_to_playlist(&playlist_id, std::slice::from_ref(&track_uri))
                .await?;
            Ok(Action::PlaylistItemAdded {
                playlist_id,
                playlist_name,
                track_name,
            })
        }),
        // Non-list effects are forwarded to the next dispatch stage.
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
pub(crate) fn try_dispatch_catalog_detail(
    effect: Effect,
    ctx: &mut EffectContext<'_>,
) -> Option<Effect> {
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
        // Non-detail effects are forwarded to the player/system dispatch stages.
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
