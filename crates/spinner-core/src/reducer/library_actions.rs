use crate::model::{Album, Device, PlayableItem, Track, UserProfile};
use crate::reducer::catalog_req::{PAGE_LIMIT_DEFAULT, PLAYLIST_PAGE_LIMIT};
use crate::reducer::{Effect, ReducerCtx};
use crate::state::{ActiveView, LoadPhase, ModalState};

pub(crate) fn toggle_like_selected(ctx: &mut ReducerCtx<'_>) {
    let Some((uri, name)) = ctx.state.selected_track_for_action() else {
        ctx.state.status_line = Some("No track selected or playing to like.".to_string());
        return;
    };
    toggle_like_uri(ctx, uri, name);
}

pub(crate) fn toggle_like_now_playing(ctx: &mut ReducerCtx<'_>) {
    let Some(PlayableItem::Track(t)) = ctx.state.playback.item.as_ref() else {
        ctx.state.status_line = Some("No track currently playing to like.".to_string());
        return;
    };
    toggle_like_uri(ctx, t.uri.clone(), t.name.clone());
}

fn find_track_by_uri(ctx: &ReducerCtx<'_>, uri: &str) -> Option<Track> {
    if let Some(PlayableItem::Track(t)) = ctx.state.playback.item.as_ref()
        && t.uri == uri
    {
        return Some(t.clone());
    }
    let key = uri.to_string();
    if let Some(PlayableItem::Track(t)) = ctx.state.known_items_by_uri.get(&key) {
        return Some(t.clone());
    }
    None
}

fn toggle_like_uri(ctx: &mut ReducerCtx<'_>, uri: String, name: String) {
    let next_liked = !ctx.state.liked_uris.contains(&uri);
    if next_liked {
        ctx.state.liked_uris.insert(uri.clone());
        if !ctx.state.liked_page.items.iter().any(|t| t.uri == uri)
            && let Some(track) = find_track_by_uri(ctx, &uri)
        {
            ctx.state.liked_page.items.insert(0, track);
            ctx.state.liked_page.total = ctx.state.liked_page.total.saturating_add(1);
        }
        ctx.state.status_line = Some(format!("Saving to Liked Songs: {name}"));
    } else {
        ctx.state.liked_uris.remove(&uri);
        let before = ctx.state.liked_page.items.len();
        ctx.state.liked_page.items.retain(|t| t.uri != uri);
        if ctx.state.liked_page.items.len() < before {
            ctx.state.liked_page.total = ctx.state.liked_page.total.saturating_sub(1);
            if ctx.state.active_view == ActiveView::Liked {
                ctx.state.pane_cursors[0].clamp(ctx.state.liked_page.items.len());
            }
        }
        ctx.state.status_line = Some(format!("Removing from Liked Songs: {name}"));
    }
    ctx.effects.push(Effect::SetTrackLiked {
        uri,
        liked: next_liked,
    });
}

pub(crate) fn on_like_toggled(ctx: &mut ReducerCtx<'_>, uri: String, liked: bool) {
    let name = ctx
        .state
        .known_items_by_uri
        .get(&uri)
        .map(|i| i.name().to_string())
        .or_else(|| {
            ctx.state
                .playback
                .item
                .as_ref()
                .filter(|i| i.uri() == uri)
                .map(|i| i.name().to_string())
        })
        .unwrap_or_else(|| "track".to_string());
    if liked {
        ctx.state.liked_uris.insert(uri);
        ctx.state.status_line = Some(format!("Liked: {name}"));
    } else {
        ctx.state.liked_uris.remove(&uri);
        ctx.state.status_line = Some(format!("Removed from Liked: {name}"));
    }
    if ctx.state.liked_phase.is_loaded() {
        ctx.effects.push(Effect::LoadLikedTracks {
            offset: 0,
            limit: PAGE_LIMIT_DEFAULT,
        });
    }
}

pub(crate) fn on_library_contains_loaded(ctx: &mut ReducerCtx<'_>, entries: Vec<(String, bool)>) {
    for (uri, liked) in entries {
        if liked {
            ctx.state.liked_uris.insert(uri);
        } else {
            ctx.state.liked_uris.remove(&uri);
        }
    }
}

pub(crate) fn open_add_to_playlist(ctx: &mut ReducerCtx<'_>) {
    let Some((target_uri, target_name)) = ctx.state.selected_track_for_action() else {
        ctx.state.status_line = Some("No track selected or playing to add.".to_string());
        return;
    };
    if ctx.state.playlists_phase == LoadPhase::Idle {
        ctx.state.playlists_phase = LoadPhase::Loading;
        ctx.effects.push(Effect::LoadPlaylists {
            offset: 0,
            limit: PAGE_LIMIT_DEFAULT,
        });
    }
    ctx.state.modal = ModalState::AddToPlaylist {
        target_uri,
        target_name,
        filter: String::new(),
        selected: 0,
        scroll: 0,
    };
}

pub(crate) fn on_playlist_modal_char(ctx: &mut ReducerCtx<'_>, ch: char) {
    if let ModalState::AddToPlaylist {
        filter,
        selected,
        scroll,
        ..
    } = &mut ctx.state.modal
    {
        filter.push(ch);
        *selected = 0;
        *scroll = 0;
    }
}

pub(crate) fn on_playlist_modal_backspace(ctx: &mut ReducerCtx<'_>) {
    if let ModalState::AddToPlaylist {
        filter,
        selected,
        scroll,
        ..
    } = &mut ctx.state.modal
    {
        filter.pop();
        *selected = 0;
        *scroll = 0;
    }
}

pub(crate) fn on_playlist_modal_move(ctx: &mut ReducerCtx<'_>, delta: isize) {
    let len = match &ctx.state.modal {
        ModalState::AddToPlaylist { filter, .. } => ctx.state.editable_playlists(filter).len(),
        ModalState::None | ModalState::Help { .. } | ModalState::ItemInfo { .. } => return,
    };
    if len == 0 {
        return;
    }
    if let ModalState::AddToPlaylist { selected, .. } = &mut ctx.state.modal {
        let cur = isize::try_from(*selected).unwrap_or(0);
        let max = isize::try_from(len.saturating_sub(1)).unwrap_or(0);
        *selected = usize::try_from(cur.saturating_add(delta).clamp(0, max)).unwrap_or(0);
    }
}

pub(crate) fn on_playlist_modal_select_row(ctx: &mut ReducerCtx<'_>, row: usize) {
    let len = match &ctx.state.modal {
        ModalState::AddToPlaylist { filter, .. } => ctx.state.editable_playlists(filter).len(),
        ModalState::None | ModalState::Help { .. } | ModalState::ItemInfo { .. } => return,
    };
    if row >= len {
        return;
    }
    if let ModalState::AddToPlaylist { selected, .. } = &mut ctx.state.modal {
        *selected = row;
    }
    on_playlist_modal_confirm(ctx);
}

pub(crate) fn on_playlist_modal_confirm(ctx: &mut ReducerCtx<'_>) {
    let (target_uri, target_name, filter, selected) = match &ctx.state.modal {
        ModalState::AddToPlaylist {
            target_uri,
            target_name,
            filter,
            selected,
            ..
        } => (
            target_uri.clone(),
            target_name.clone(),
            filter.clone(),
            *selected,
        ),
        ModalState::None | ModalState::Help { .. } | ModalState::ItemInfo { .. } => return,
    };
    let Some(pl) = ctx.state.editable_playlists(&filter).get(selected).copied() else {
        return;
    };
    let playlist_id = pl.id.clone();
    let playlist_name = pl.name.clone();
    ctx.state.modal = ModalState::None;
    ctx.state.status_line = Some(format!("Adding '{target_name}' to '{playlist_name}'..."));
    ctx.effects.push(Effect::AddItemToPlaylist {
        playlist_id,
        playlist_name,
        track_uri: target_uri,
        track_name: target_name,
    });
}

pub(crate) fn on_playlist_item_added(ctx: &mut ReducerCtx<'_>, info: (String, String, String)) {
    let (playlist_id, playlist_name, track_name) = info;
    ctx.state.status_line = Some(format!("Added '{track_name}' to {playlist_name}"));
    if ctx.state.playlist_details.contains_key(&playlist_id) {
        ctx.effects.push(Effect::LoadPlaylistItems {
            playlist_id,
            offset: 0,
            limit: PLAYLIST_PAGE_LIMIT,
        });
    }
}

pub(crate) fn on_user_profile_loaded(ctx: &mut ReducerCtx<'_>, profile: UserProfile) {
    ctx.state.current_user = Some(profile);
}

pub(crate) fn on_connect_devices_loaded(ctx: &mut ReducerCtx<'_>, devices: Vec<Device>) {
    ctx.state.active_connect_device = devices.into_iter().find(|d| d.is_active).map(|d| d.name);
}

pub(crate) fn on_album_detail_loaded(ctx: &mut ReducerCtx<'_>, album: Album) {
    let album_id = album.id.clone();
    let album_name = album.name.clone();
    ctx.state.album_details.insert(album_id.clone(), album);
    if let Some(page) = ctx.state.album_tracks.get_mut(&album_id) {
        for track in &mut page.items {
            if track.album.name.is_empty() {
                track.album.name.clone_from(&album_name);
            }
        }
    }
}
