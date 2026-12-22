use ratatui::text::{Line, Span};
use spinner_core::model::BestMatch;
use spinner_core::state::{SearchBucket, SearchDrillState};

use crate::ui::panes::{
    PaneViewCtx, RowSpec, empty_line, format_explicit_title, format_mm_ss, format_simple_row,
    format_two_col_row, status_marker,
};

pub(crate) fn build_search_bucket_lines<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    match ctx.state.search_bucket {
        SearchBucket::TopMatch => build_top_match(ctx),
        SearchBucket::Tracks => build_tracks(ctx),
        SearchBucket::Artists => build_artists(ctx),
        SearchBucket::Albums => build_albums(ctx),
        SearchBucket::Playlists => build_playlists(ctx),
        SearchBucket::Shows => build_shows(ctx),
        SearchBucket::Episodes => build_episodes(ctx),
    }
}

pub(crate) fn build_search_drill_lines<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let s = ctx.state;
    match &s.search_drill {
        SearchDrillState::Empty => empty_line("Select an artist, album, playlist, or show.", ctx.p),
        SearchDrillState::Loading => empty_line("Loading preview...", ctx.p),
        SearchDrillState::EditorialUnavailable => vec![Line::from(Span::styled(
            "  Editorial playlist unavailable on Personal tier.",
            ctx.p.warning,
        ))],
        SearchDrillState::Tracks { items, .. } if items.is_empty() => {
            empty_line("No items.", ctx.p)
        }
        SearchDrillState::Tracks { items, .. } => items
            .iter()
            .enumerate()
            .skip(ctx.scroll)
            .take(ctx.vis)
            .map(|(i, item)| {
                let marker = status_marker(
                    (item.uri(), ctx.playing_uri),
                    (s.playback.status, s.prefs.ascii_only),
                );
                format_simple_row(&RowSpec {
                    is_sel: i == ctx.sel,
                    is_cur: ctx.playing_uri == Some(item.uri()),
                    marker,
                    primary: &format_explicit_title(item.name(), item.is_explicit()),
                    secondary: "",
                    right: &format_mm_ss(item.duration_ms()),
                    width: ctx.width,
                    palette: ctx.p,
                })
            })
            .collect(),
    }
}

fn build_top_match<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let Some(bm) = &ctx.state.search_results.best_match else {
        return empty_line("No Top Match yet. Press / to search.", ctx.p);
    };
    let is_exp = match bm {
        BestMatch::Track(t) => t.explicit,
        BestMatch::Episode(e) => e.explicit,
        BestMatch::Artist(_)
        | BestMatch::Album(_)
        | BestMatch::Playlist(_)
        | BestMatch::Show(_) => false,
    };
    vec![format_simple_row(&RowSpec {
        is_sel: ctx.sel == 0,
        is_cur: false,
        marker: " ",
        primary: &format_explicit_title(bm.name(), is_exp),
        secondary: "",
        right: bm.kind_label(),
        width: ctx.width,
        palette: ctx.p,
    })]
}

fn build_tracks<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let items = &ctx.state.search_results.tracks.items;
    if items.is_empty() {
        return empty_line("No track results.", ctx.p);
    }
    items
        .iter()
        .enumerate()
        .skip(ctx.scroll)
        .take(ctx.vis)
        .map(|(i, t)| {
            let marker = status_marker(
                (&t.uri, ctx.playing_uri),
                (ctx.state.playback.status, ctx.state.prefs.ascii_only),
            );
            format_two_col_row(&RowSpec {
                is_sel: i == ctx.sel,
                is_cur: ctx.playing_uri == Some(t.uri.as_str()),
                marker,
                primary: &format_explicit_title(&t.name, t.explicit),
                secondary: &t.artist_display(),
                right: &format_mm_ss(t.duration_ms),
                width: ctx.width,
                palette: ctx.p,
            })
        })
        .collect()
}

fn build_artists<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let items = &ctx.state.search_results.artists.items;
    if items.is_empty() {
        return empty_line("No artist results.", ctx.p);
    }
    items
        .iter()
        .enumerate()
        .skip(ctx.scroll)
        .take(ctx.vis)
        .map(|(i, a)| {
            format_simple_row(&RowSpec {
                is_sel: i == ctx.sel,
                is_cur: false,
                marker: " ",
                primary: &a.name,
                secondary: "",
                right: "Artist",
                width: ctx.width,
                palette: ctx.p,
            })
        })
        .collect()
}

fn build_albums<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let items = &ctx.state.search_results.albums.items;
    if items.is_empty() {
        return empty_line("No album results.", ctx.p);
    }
    items
        .iter()
        .enumerate()
        .skip(ctx.scroll)
        .take(ctx.vis)
        .map(|(i, al)| {
            let badge = format!("[{}]", al.album_group.display_badge(al.total_tracks));
            format_simple_row(&RowSpec {
                is_sel: i == ctx.sel,
                is_cur: false,
                marker: " ",
                primary: &al.name,
                secondary: "",
                right: &badge,
                width: ctx.width,
                palette: ctx.p,
            })
        })
        .collect()
}

fn build_playlists<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let items = &ctx.state.search_results.playlists.items;
    if items.is_empty() {
        return empty_line("No playlist results.", ctx.p);
    }
    items
        .iter()
        .enumerate()
        .skip(ctx.scroll)
        .take(ctx.vis)
        .map(|(i, pl)| {
            format_simple_row(&RowSpec {
                is_sel: i == ctx.sel,
                is_cur: false,
                marker: " ",
                primary: &pl.name,
                secondary: "",
                right: &pl.owner_name,
                width: ctx.width,
                palette: ctx.p,
            })
        })
        .collect()
}

fn build_shows<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let items = &ctx.state.search_results.shows.items;
    if items.is_empty() {
        return empty_line("No show results.", ctx.p);
    }
    items
        .iter()
        .enumerate()
        .skip(ctx.scroll)
        .take(ctx.vis)
        .map(|(i, sh)| {
            format_simple_row(&RowSpec {
                is_sel: i == ctx.sel,
                is_cur: false,
                marker: " ",
                primary: &sh.name,
                secondary: "",
                right: &sh.publisher,
                width: ctx.width,
                palette: ctx.p,
            })
        })
        .collect()
}

fn build_episodes<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let items = &ctx.state.search_results.episodes.items;
    if items.is_empty() {
        return empty_line("No episode results.", ctx.p);
    }
    items
        .iter()
        .enumerate()
        .skip(ctx.scroll)
        .take(ctx.vis)
        .map(|(i, ep)| {
            let marker = status_marker(
                (&ep.uri, ctx.playing_uri),
                (ctx.state.playback.status, ctx.state.prefs.ascii_only),
            );
            format_two_col_row(&RowSpec {
                is_sel: i == ctx.sel,
                is_cur: ctx.playing_uri == Some(ep.uri.as_str()),
                marker,
                primary: &format_explicit_title(&ep.name, ep.explicit),
                secondary: &ep.show_name,
                right: &format_mm_ss(ep.duration_ms),
                width: ctx.width,
                palette: ctx.p,
            })
        })
        .collect()
}
