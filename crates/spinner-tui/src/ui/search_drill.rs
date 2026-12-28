use ratatui::text::{Line, Span};
use spinner_core::model::PlayableItem;
use spinner_core::state::SearchDrillState;

use crate::ui::marquee::marquee_text;
use crate::ui::panes::{
    PaneViewCtx, empty_line, format_explicit_title, format_mm_ss, status_marker, truncate_width,
};
use crate::ui::table::{TrackRowCells, TrackTableLayout};
use crate::ui::theme::ThemePalette;

#[expect(
    clippy::too_many_lines,
    reason = "flat SearchDrillState match for preview pane rendering"
)]
pub(crate) fn build_search_drill_lines<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let s = ctx.state;
    match &s.search_drill {
        SearchDrillState::Empty => empty_line("Select an artist, album, playlist, or show.", ctx.p),
        SearchDrillState::Loading => empty_line("Loading preview...", ctx.p),
        SearchDrillState::EditorialUnavailable => vec![Line::from(Span::styled(
            "  Editorial playlist unavailable on Personal tier.",
            ctx.p.warning,
        ))],
        SearchDrillState::Summary(item) => build_item_summary_lines(ctx, item),
        SearchDrillState::Tracks { items, .. } if items.is_empty() => {
            empty_line("No items.", ctx.p)
        }
        SearchDrillState::Tracks { .. } => {
            let layout = TrackTableLayout::for_width(ctx.width, s.prefs.ascii_only);
            s.visible_search_drill_items()
                .into_iter()
                .enumerate()
                .skip(ctx.scroll)
                .take(ctx.vis)
                .map(|(i, item)| {
                    let is_sel = i == ctx.sel;
                    let is_cur = ctx.playing_uri == Some(item.uri());
                    let marker = status_marker(
                        (item.uri(), ctx.playing_uri),
                        (s.playback.status, s.prefs.ascii_only),
                    );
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

#[expect(
    clippy::too_many_lines,
    reason = "flat Track/Episode metadata summary card for Search Preview pane"
)]
fn build_item_summary_lines<'a>(ctx: &PaneViewCtx<'a>, item: &PlayableItem) -> Vec<Line<'a>> {
    let s = ctx.state;
    let w = ctx.width.saturating_sub(2);
    let anim = (s.tick_count, s.prefs.marquee);
    let mut lines = Vec::new();
    match item {
        PlayableItem::Track(t) => {
            let title = format_explicit_title(&t.name, t.explicit);
            let liked = if s.liked_uris.contains(&t.uri) {
                if s.prefs.ascii_only {
                    "Liked (*)"
                } else {
                    "Liked ♥"
                }
            } else {
                "Not liked"
            };
            lines.push(Line::from(Span::styled(
                format!("  {}", marquee_text(&title, w, anim)),
                ctx.p.title,
            )));
            lines.push(Line::from(""));
            lines.push(summary_kv(("Type", "Track"), w, ctx.p));
            lines.push(summary_kv(("Artist", &t.artist_display()), w, ctx.p));
            if !t.album.name.is_empty() {
                lines.push(summary_kv(("Album", &t.album.name), w, ctx.p));
            }
            lines.push(summary_kv(
                ("Length", &format_mm_ss(t.duration_ms)),
                w,
                ctx.p,
            ));
            lines.push(summary_kv(("Library", liked), w, ctx.p));
        }
        PlayableItem::Episode(ep) => {
            let title = format_explicit_title(&ep.name, ep.explicit);
            lines.push(Line::from(Span::styled(
                format!("  {}", marquee_text(&title, w, anim)),
                ctx.p.title,
            )));
            lines.push(Line::from(""));
            lines.push(summary_kv(("Type", "Episode"), w, ctx.p));
            if !ep.show_name.is_empty() {
                lines.push(summary_kv(("Show", &ep.show_name), w, ctx.p));
            }
            if !ep.release_date.is_empty() {
                lines.push(summary_kv(("Released", &ep.release_date), w, ctx.p));
            }
            lines.push(summary_kv(
                ("Length", &format_mm_ss(ep.duration_ms)),
                w,
                ctx.p,
            ));
        }
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "  [Enter] Play · [q] Queue · [f] Like · [A] +Playlist",
        ctx.p.muted,
    )));
    lines
}

fn summary_kv<'a>(kv: (&str, &str), max_w: usize, p: &ThemePalette) -> Line<'a> {
    let (label, value) = kv;
    let prefix = format!("  {label:<9} ");
    let val_w = max_w.saturating_sub(prefix.len());
    Line::from(vec![
        Span::styled(prefix, p.muted),
        Span::styled(truncate_width(value, val_w), p.text),
    ])
}
