use ratatui::text::{Line, Span};
use spinner_core::model::BestMatch;
use spinner_core::state::SearchBucket;

use crate::ui::marquee::marquee_text;
use crate::ui::panes::{
    PaneViewCtx, RowSpec, empty_line, format_explicit_title, format_mm_ss, format_simple_row,
    format_two_col_row, status_marker,
};
use crate::ui::table::{TrackRowCells, TrackTableLayout};

pub(crate) use crate::ui::search_drill::build_search_drill_lines;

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

#[expect(
    clippy::too_many_lines,
    reason = "multi-line Top Match card covering all BestMatch variants"
)]
fn build_top_match<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let Some(bm) = &ctx.state.search_results.best_match else {
        return empty_line("No Top Match yet. Press / to search.", ctx.p);
    };
    let bm_uri = match bm {
        BestMatch::Track(t) => t.uri.as_str(),
        BestMatch::Episode(e) => e.uri.as_str(),
        BestMatch::Artist(a) => a.uri.as_str(),
        BestMatch::Album(al) => al.uri.as_str(),
        BestMatch::Playlist(pl) => pl.uri.as_str(),
        BestMatch::Show(sh) => sh.uri.as_str(),
    };
    let is_sel = ctx.sel == 0;
    let is_cur = ctx.playing_uri == Some(bm_uri);
    let anim = (ctx.state.tick_count, ctx.row_marquee(is_sel, is_cur));
    let sub_w = ctx.width.saturating_sub(4);
    let (title, right_badge, line2, line3) = match bm {
        BestMatch::Track(t) => (
            format_explicit_title(&t.name, t.explicit),
            format!("Track · {}", format_mm_ss(t.duration_ms)),
            format!("Artist: {}", t.artist_display()),
            (!t.album.name.is_empty()).then(|| format!("Album:  {}", t.album.name)),
        ),
        BestMatch::Episode(e) => (
            format_explicit_title(&e.name, e.explicit),
            format!("Episode · {}", format_mm_ss(e.duration_ms)),
            format!("Show:   {}", e.show_name),
            (!e.release_date.is_empty()).then(|| format!("Date:   {}", e.release_date)),
        ),
        BestMatch::Artist(a) => (
            a.name.clone(),
            "Artist".to_string(),
            "Press Enter to play · → to preview releases".to_string(),
            None,
        ),
        BestMatch::Album(al) => (
            al.name.clone(),
            format!(
                "[{}] {}",
                al.album_group.display_badge(al.total_tracks),
                al.year()
            ),
            format!("Artist: {}", al.artist_display()),
            Some(format!("Tracks: {}", al.total_tracks)),
        ),
        BestMatch::Playlist(pl) => (
            pl.name.clone(),
            format!("Playlist · {} items", pl.items_total),
            format!("By:     {}", pl.owner_name),
            None,
        ),
        BestMatch::Show(sh) => (
            sh.name.clone(),
            format!("Show · {} eps", sh.total_episodes),
            format!("By:     {}", sh.publisher),
            None,
        ),
    };
    let marker = status_marker(
        (bm_uri, ctx.playing_uri),
        (ctx.state.playback.status, ctx.state.prefs.ascii_only),
    );
    let mut lines = vec![format_simple_row(&RowSpec {
        is_sel,
        is_cur,
        marker,
        primary: &title,
        secondary: "",
        right: &right_badge,
        width: ctx.width,
        tick_count: ctx.state.tick_count,
        marquee: anim.1,
        palette: ctx.p,
    })];
    lines.push(Line::from(Span::styled(
        format!("    {}", marquee_text(&line2, sub_w, anim)),
        ctx.p.muted,
    )));
    if let Some(extra) = line3 {
        lines.push(Line::from(Span::styled(
            format!("    {}", marquee_text(&extra, sub_w, anim)),
            ctx.p.muted,
        )));
    }
    lines
}

fn build_tracks<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let items = ctx.state.visible_search_tracks();
    if items.is_empty() {
        return empty_line("No track results.", ctx.p);
    }
    let layout = TrackTableLayout::for_width(ctx.width, ctx.state.prefs.ascii_only);
    items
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
            let is_sel = i == ctx.sel;
            format_simple_row(&RowSpec {
                is_sel,
                is_cur: false,
                marker: " ",
                primary: &a.name,
                secondary: "",
                right: "Artist",
                width: ctx.width,
                tick_count: ctx.state.tick_count,
                marquee: ctx.row_marquee(is_sel, false),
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
            let is_sel = i == ctx.sel;
            let badge = format!("[{}]", al.album_group.display_badge(al.total_tracks));
            format_two_col_row(&RowSpec {
                is_sel,
                is_cur: false,
                marker: " ",
                primary: &al.name,
                secondary: &al.artist_display(),
                right: &badge,
                width: ctx.width,
                tick_count: ctx.state.tick_count,
                marquee: ctx.row_marquee(is_sel, false),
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
            let is_sel = i == ctx.sel;
            format_simple_row(&RowSpec {
                is_sel,
                is_cur: false,
                marker: " ",
                primary: &pl.name,
                secondary: "",
                right: &pl.owner_name,
                width: ctx.width,
                tick_count: ctx.state.tick_count,
                marquee: ctx.row_marquee(is_sel, false),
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
            let is_sel = i == ctx.sel;
            format_simple_row(&RowSpec {
                is_sel,
                is_cur: false,
                marker: " ",
                primary: &sh.name,
                secondary: "",
                right: &sh.publisher,
                width: ctx.width,
                tick_count: ctx.state.tick_count,
                marquee: ctx.row_marquee(is_sel, false),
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
            let is_sel = i == ctx.sel;
            let marker = status_marker(
                (&ep.uri, ctx.playing_uri),
                (ctx.state.playback.status, ctx.state.prefs.ascii_only),
            );
            format_two_col_row(&RowSpec {
                is_sel,
                is_cur: ctx.playing_uri == Some(ep.uri.as_str()),
                marker,
                primary: &format_explicit_title(&ep.name, ep.explicit),
                secondary: &ep.show_name,
                right: &format_mm_ss(ep.duration_ms),
                width: ctx.width,
                tick_count: ctx.state.tick_count,
                marquee: ctx.row_marquee(is_sel, false),
                palette: ctx.p,
            })
        })
        .collect()
}
