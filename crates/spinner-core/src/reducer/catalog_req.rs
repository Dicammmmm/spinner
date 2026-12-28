use crate::model::{ApiError, QuotaBucket};
use crate::reducer::{Effect, ReducerCtx};
use crate::state::{AuthStatus, Banner, LoadPhase, PlaylistDetail};

pub(crate) const PAGE_LIMIT_DEFAULT: u32 = 50;
pub(crate) const PLAYLIST_PAGE_LIMIT: u32 = 100;
pub(crate) const ARTIST_ALBUMS_PAGE_LIMIT: u32 = 10;

pub fn request_playlist_items(ctx: &mut ReducerCtx<'_>, playlist_id: &str, offset: u32) {
    if offset == 0 {
        ctx.state
            .playlist_details
            .insert(playlist_id.to_string(), PlaylistDetail::Loading);
        ctx.state.playlist_items_phase = LoadPhase::Loading;
    } else {
        ctx.state.playlist_items_phase = LoadPhase::LoadingMore;
    }
    ctx.effects.push(Effect::LoadPlaylistItems {
        playlist_id: playlist_id.to_string(),
        offset,
        limit: PLAYLIST_PAGE_LIMIT,
    });
}

pub fn request_artist_albums(ctx: &mut ReducerCtx<'_>, artist_id: &str, offset: u32) {
    ctx.state.artist_albums_phase = if offset == 0 {
        LoadPhase::Loading
    } else {
        LoadPhase::LoadingMore
    };
    ctx.effects.push(Effect::LoadArtistAlbums {
        artist_id: artist_id.to_string(),
        offset,
        limit: ARTIST_ALBUMS_PAGE_LIMIT,
    });
}

pub fn request_album_tracks(ctx: &mut ReducerCtx<'_>, album_id: &str, offset: u32) {
    ctx.state.album_tracks_phase = if offset == 0 {
        LoadPhase::Loading
    } else {
        LoadPhase::LoadingMore
    };
    ctx.effects.push(Effect::LoadAlbumTracks {
        album_id: album_id.to_string(),
        offset,
        limit: PAGE_LIMIT_DEFAULT,
    });
}

pub fn request_show_episodes(ctx: &mut ReducerCtx<'_>, show_id: &str, offset: u32) {
    ctx.state.show_episodes_phase = if offset == 0 {
        LoadPhase::Loading
    } else {
        LoadPhase::LoadingMore
    };
    ctx.effects.push(Effect::LoadShowEpisodes {
        show_id: show_id.to_string(),
        offset,
        limit: PAGE_LIMIT_DEFAULT,
    });
}

fn reset_loading_phases(ctx: &mut ReducerCtx<'_>) {
    let settle = |phase: &mut LoadPhase| {
        if *phase == LoadPhase::Loading {
            *phase = LoadPhase::Idle;
        } else if *phase == LoadPhase::LoadingMore {
            *phase = LoadPhase::Loaded;
        } else {
            // Idle and Loaded phases remain unchanged on error.
        }
    };
    settle(&mut ctx.state.liked_phase);
    settle(&mut ctx.state.playlists_phase);
    settle(&mut ctx.state.playlist_items_phase);
    settle(&mut ctx.state.artists_phase);
    settle(&mut ctx.state.artist_albums_phase);
    settle(&mut ctx.state.album_tracks_phase);
    settle(&mut ctx.state.shows_phase);
    settle(&mut ctx.state.show_episodes_phase);
    settle(&mut ctx.state.queue_phase);
    settle(&mut ctx.state.search_phase);
}

pub fn on_error(ctx: &mut ReducerCtx<'_>, err: ApiError) {
    reset_loading_phases(ctx);
    if err == ApiError::InvalidGrant {
        ctx.state.auth_status = AuthStatus::Expired;
        ctx.state.clear_user_session_data();
        ctx.effects.push(Effect::ClearClientCaches);
    }
    let (bucket, remaining_secs) = quota_fields(&err);
    if let (Some(b), Some(secs)) = (bucket, remaining_secs) {
        ctx.state.bucket_cooldowns.insert(b, secs);
        if b == QuotaBucket::Search {
            ctx.state.search_cooldown_secs = Some(secs);
            ctx.state.search_cooldown_msg = Some(err.to_string());
            return;
        }
    }
    ctx.state.banner = Some(Banner {
        message: err.to_string(),
        bucket,
        remaining_secs,
        is_error: true,
    });
}

fn quota_fields(err: &ApiError) -> (Option<QuotaBucket>, Option<u64>) {
    match err {
        ApiError::RateLimited {
            bucket,
            retry_after_secs,
        }
        | ApiError::QuotaExceeded {
            bucket,
            retry_after_secs,
        } => (Some(*bucket), Some(*retry_after_secs)),
        ApiError::InvalidGrant
        | ApiError::AuthCancelled
        | ApiError::AuthDenied(_)
        | ApiError::Unauthorized
        | ApiError::PremiumRequired
        | ApiError::InsufficientScope(_)
        | ApiError::Forbidden(_)
        | ApiError::EditorialPlaylistUnavailable
        | ApiError::NotFound
        | ApiError::SoloistNotPaired
        | ApiError::SoloistExpired { .. }
        | ApiError::SoloistCrash { .. }
        | ApiError::PlayerUnavailable(_)
        | ApiError::Config(_)
        | ApiError::Network(_)
        | ApiError::Decode(_)
        | ApiError::TokenStore(_) => (None, None),
    }
}
