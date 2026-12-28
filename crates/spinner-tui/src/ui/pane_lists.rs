use ratatui::text::{Line, Span};
use spinner_core::state::PlaylistDetail;

use crate::ui::panes::{
    PaneViewCtx, RowSpec, empty_line, format_explicit_title, format_mm_ss, format_simple_row,
    status_marker,
};
use crate::ui::table::{TrackRowCells, TrackTableLayout};

pub(crate) fn build_liked<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let s = ctx.state;
    if s.liked_phase.is_loading() && s.liked_page.items.is_empty() {
        return empty_line("Loading Liked Songs...", ctx.p);
    }
    if s.liked_page.items.is_empty() {
        return empty_line("No Liked Songs found.", ctx.p);
    }
    let layout = TrackTableLayout::for_width(ctx.width, s.prefs.ascii_only);
    s.visible_liked_tracks()
        .into_iter()
        .enumerate()
        .skip(ctx.scroll)
        .take(ctx.vis)
        .map(|(i, t)| {
            let is_sel = i == ctx.sel;
            let marker = status_marker(
                (&t.uri, ctx.playing_uri),
                (s.playback.status, s.prefs.ascii_only),
            );
            let is_cur = ctx.playing_uri == Some(t.uri.as_str());
            layout.format_row(
                &TrackRowCells {
                    is_sel,
                    is_cur,
                    is_liked: s.liked_uris.contains(&t.uri),
                    marquee: ctx.row_marquee(is_sel, is_cur),
                    tick_count: s.tick_count,
                    ascii_only: s.prefs.ascii_only,
                    marker,
                    track: &format_explicit_title(&t.name, t.explicit),
                    album: &t.album.name,
                    artist: &t.artist_display(),
                    length: &format_mm_ss(t.duration_ms),
                },
                ctx.p,
            )
        })
        .collect()
}

pub(crate) fn build_playlists<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let s = ctx.state;
    if s.playlists_phase.is_loading() && s.playlists_page.items.is_empty() {
        return empty_line("Loading playlists...", ctx.p);
    }
    if s.playlists_page.items.is_empty() {
        return empty_line("No playlists found.", ctx.p);
    }
    s.playlists_page
        .items
        .iter()
        .enumerate()
        .skip(ctx.scroll)
        .take(ctx.vis)
        .map(|(i, pl)| {
            let is_sel = i == ctx.sel;
            let badge = pl.items_total.to_string();
            format_simple_row(&RowSpec {
                is_sel,
                is_cur: false,
                marker: " ",
                primary: &pl.name,
                secondary: "",
                right: &badge,
                width: ctx.width,
                tick_count: s.tick_count,
                marquee: ctx.row_marquee(is_sel, false),
                palette: ctx.p,
            })
        })
        .collect()
}

#[expect(clippy::too_many_lines, reason = "flat playlist detail state match")]
pub(crate) fn build_playlist_items<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let s = ctx.state;
    let Some(pid) = s.active_playlist_id.as_deref() else {
        return empty_line("Select a playlist.", ctx.p);
    };
    match s.playlist_details.get(&pid.to_string()) {
        None | Some(PlaylistDetail::Idle | PlaylistDetail::Loading) => {
            empty_line("Loading playlist items...", ctx.p)
        }
        Some(PlaylistDetail::EditorialUnavailable) => vec![
            Line::from(""),
            Line::from(Span::styled(
                "  Editorial playlist unavailable on Personal Web API tier.",
                ctx.p.warning,
            )),
            Line::from(Span::styled(
                "  Press [o] to open it directly on Spotify.",
                ctx.p.muted,
            )),
        ],
        Some(PlaylistDetail::Loaded(page)) if page.items.is_empty() => {
            empty_line("Playlist is empty.", ctx.p)
        }
        Some(PlaylistDetail::Loaded(_)) => {
            let layout = TrackTableLayout::for_width(ctx.width, s.prefs.ascii_only);
            s.visible_playlist_items()
                .into_iter()
                .enumerate()
                .skip(ctx.scroll)
                .take(ctx.vis)
                .map(|(i, item)| {
                    let is_sel = i == ctx.sel;
                    let marker = status_marker(
                        (item.uri(), ctx.playing_uri),
                        (s.playback.status, s.prefs.ascii_only),
                    );
                    let is_cur = ctx.playing_uri == Some(item.uri());
                    layout.format_row(
                        &TrackRowCells {
                            is_sel,
                            is_cur,
                            is_liked: s.liked_uris.contains(item.uri()),
                            marquee: ctx.row_marquee(is_sel, is_cur),
                            tick_count: s.tick_count,
                            ascii_only: s.prefs.ascii_only,
                            marker,
                            track: &format_explicit_title(item.name(), item.is_explicit()),
                            album: item.album_or_show_name(),
                            artist: &item.subtitle(),
                            length: &format_mm_ss(item.duration_ms()),
                        },
                        ctx.p,
                    )
                })
                .collect()
        }
    }
}

pub(crate) fn build_artists<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let s = ctx.state;
    if s.artists_phase.is_loading() && s.artists_page.items.is_empty() {
        return empty_line("Loading followed artists...", ctx.p);
    }
    if s.artists_page.items.is_empty() {
        return empty_line("No followed artists.", ctx.p);
    }
    s.artists_page
        .items
        .iter()
        .enumerate()
        .skip(ctx.scroll)
        .take(ctx.vis)
        .map(|(i, a)| {
            let is_sel = i == ctx.sel;
            format_simple_row(&RowSpec {
                is_sel,
                is_cur: false,
                marker: " ",
                primary: &a.name,
                secondary: "",
                right: "",
                width: ctx.width,
                tick_count: s.tick_count,
                marquee: ctx.row_marquee(is_sel, false),
                palette: ctx.p,
            })
        })
        .collect()
}

pub(crate) fn build_artist_albums<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let albums = ctx.state.active_artist_albums();
    if ctx.state.artist_albums_phase.is_loading() && albums.is_empty() {
        return empty_line("Loading releases...", ctx.p);
    }
    if albums.is_empty() {
        return empty_line("No releases loaded.", ctx.p);
    }
    albums
        .iter()
        .enumerate()
        .skip(ctx.scroll)
        .take(ctx.vis)
        .map(|(i, al)| {
            let is_sel = i == ctx.sel;
            let badge = format!(
                "[{}] {}",
                al.album_group.display_badge(al.total_tracks),
                al.year()
            );
            format_simple_row(&RowSpec {
                is_sel,
                is_cur: false,
                marker: " ",
                primary: &al.name,
                secondary: "",
                right: &badge,
                width: ctx.width,
                tick_count: ctx.state.tick_count,
                marquee: ctx.row_marquee(is_sel, false),
                palette: ctx.p,
            })
        })
        .collect()
}

pub(crate) fn build_album_tracks<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let tracks = ctx.state.visible_album_tracks();
    if ctx.state.album_tracks_phase.is_loading() && tracks.is_empty() {
        return empty_line("Loading tracks...", ctx.p);
    }
    if tracks.is_empty() {
        return empty_line("Select a release to view tracks.", ctx.p);
    }
    let layout = TrackTableLayout::for_width(ctx.width, ctx.state.prefs.ascii_only);
    tracks
        .into_iter()
        .enumerate()
        .skip(ctx.scroll)
        .take(ctx.vis)
        .map(|(i, t)| {
            let is_sel = i == ctx.sel;
            let marker = status_marker(
                (&t.uri, ctx.playing_uri),
                (ctx.state.playback.status, ctx.state.prefs.ascii_only),
            );
            let is_cur = ctx.playing_uri == Some(t.uri.as_str());
            layout.format_row(
                &TrackRowCells {
                    is_sel,
                    is_cur,
                    is_liked: ctx.state.liked_uris.contains(&t.uri),
                    marquee: ctx.row_marquee(is_sel, is_cur),
                    tick_count: ctx.state.tick_count,
                    ascii_only: ctx.state.prefs.ascii_only,
                    marker,
                    track: &format_explicit_title(&t.name, t.explicit),
                    album: &t.album.name,
                    artist: &t.artist_display(),
                    length: &format_mm_ss(t.duration_ms),
                },
                ctx.p,
            )
        })
        .collect()
}
