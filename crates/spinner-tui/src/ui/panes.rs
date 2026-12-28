use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::symbols::merge::MergeStrategy;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use spinner_core::model::PlayableItem;
use spinner_core::state::{ActiveView, AppState, InputMode, SearchDrillState};
use unicode_width::UnicodeWidthStr;

use crate::ui::chrome::inset_h;
use crate::ui::hitmap::{HeaderActionHit, HitMap, PaneHit};
use crate::ui::pane_extra::{
    build_episodes, build_search_buckets, build_settings_general, build_settings_keys, build_shows,
};
use crate::ui::pane_lists::{
    build_album_tracks, build_artist_albums, build_artists, build_liked, build_playlist_items,
    build_playlists,
};
use crate::ui::search_panes::{build_search_bucket_lines, build_search_drill_lines};
use crate::ui::theme::ThemePalette;

pub(crate) use crate::ui::pane_rows::{
    empty_line, format_explicit_title, format_simple_row, format_two_col_row, status_marker,
};
pub use crate::ui::pane_rows::{format_mm_ss, pad_to_width, truncate_width};

pub(crate) struct RowSpec<'a> {
    pub is_sel: bool,
    pub is_cur: bool,
    pub marker: &'a str,
    pub primary: &'a str,
    pub secondary: &'a str,
    pub right: &'a str,
    pub width: usize,
    pub tick_count: u64,
    pub marquee: bool,
    pub palette: &'a ThemePalette,
}

pub(crate) struct PaneViewCtx<'a> {
    pub state: &'a AppState,
    pub playing_uri: Option<&'a str>,
    pub active_for_marquee: bool,
    pub sel: usize,
    pub scroll: usize,
    pub vis: usize,
    pub width: usize,
    pub p: &'a ThemePalette,
}

impl PaneViewCtx<'_> {
    pub(crate) fn row_marquee(&self, is_sel: bool, is_cur: bool) -> bool {
        self.state.prefs.marquee && (is_cur || (is_sel && self.active_for_marquee))
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line bordered pane rendering with optional table header"
)]
pub(crate) fn draw_single_pane(
    frame: &mut Frame<'_>,
    area: Rect,
    args: (usize, &AppState, &ThemePalette, &mut HitMap),
) {
    let (pane_index, state, p, hit) = args;
    let focused = state.input_mode == InputMode::Normal
        && !state.queue_pane_focused
        && state.focused_pane == pane_index;
    let title = pane_title(state, pane_index);
    let mut block = Block::bordered()
        .merge_borders(MergeStrategy::Exact)
        .border_style(if focused { p.border_focused } else { p.border })
        .title(Span::styled(format!(" {title} "), p.title));
    if let Some(target) = state.pane_header_context(pane_index)
        && area.width >= 34
    {
        let (play_lbl, shuf_lbl) = if state.prefs.ascii_only {
            ("[> Play]", "[S Shuf]")
        } else {
            ("[▶ Play]", "[⇄ Shuffle]")
        };
        let play_w = u16::try_from(play_lbl.width()).unwrap_or(8);
        let shuf_w = u16::try_from(shuf_lbl.width()).unwrap_or(11);
        let shuf_x = area.right().saturating_sub(shuf_w + 2);
        let play_x = shuf_x.saturating_sub(play_w + 1);
        hit.header_actions.push(HeaderActionHit {
            rect: Rect::new(play_x, area.y, play_w, 1),
            context_uri: target.uri.clone(),
            name: target.name.clone(),
            kind: target.kind,
            shuffle: false,
        });
        hit.header_actions.push(HeaderActionHit {
            rect: Rect::new(shuf_x, area.y, shuf_w, 1),
            context_uri: target.uri,
            name: target.name,
            kind: target.kind,
            shuffle: true,
        });
        block = block.title_top(
            Line::from(vec![
                Span::styled(play_lbl, p.playing),
                Span::raw(" "),
                Span::styled(shuf_lbl, p.accent),
                Span::raw(" "),
            ])
            .right_aligned(),
        );
    }
    let inner = inset_h(block.inner(area));
    frame.render_widget(block, area);
    let is_table = state.sort_scope_for_pane(pane_index).is_some() && inner.height >= 3;
    let header_rows: u16 = if is_table { 2 } else { 0 };
    if inner.width == 0 || inner.height == 0 {
        hit.panes.push(PaneHit {
            pane_index,
            outer: area,
            inner,
            header_rows,
            rendered_scroll: 0,
        });
        return;
    }
    let vis = usize::from(inner.height.saturating_sub(header_rows));
    let sel = state.pane_cursors[pane_index].selected;
    let scroll = adjust_scroll(state.pane_cursors[pane_index].scroll, sel, vis);
    hit.panes.push(PaneHit {
        pane_index,
        outer: area,
        inner,
        header_rows,
        rendered_scroll: scroll,
    });
    let ctx = PaneViewCtx {
        state,
        playing_uri: state.playback.item.as_ref().map(PlayableItem::uri),
        active_for_marquee: !state.queue_pane_focused && state.focused_pane == pane_index,
        sel,
        scroll,
        vis,
        width: usize::from(inner.width),
        p,
    };
    let mut lines = Vec::new();
    if is_table {
        let layout = crate::ui::table::TrackTableLayout::for_width(
            usize::from(inner.width),
            state.prefs.ascii_only,
        );
        layout.push_header_hits((inner, pane_index), &mut hit.column_headers);
        let sort = state.active_sort_for_pane(pane_index);
        lines.extend(layout.header_lines((sort, state.prefs.ascii_only), p));
    }
    lines.extend(build_pane_lines(&ctx, pane_index));
    frame.render_widget(Paragraph::new(lines), inner);
}

fn adjust_scroll(current: usize, selected: usize, visible: usize) -> usize {
    if visible == 0 {
        return 0;
    }
    if selected >= current + visible {
        selected + 1 - visible
    } else if selected < current {
        selected
    } else {
        current
    }
}

fn pane_title(state: &AppState, pane_index: usize) -> String {
    match (state.active_view, pane_index) {
        (ActiveView::Liked, 0) => format!("Liked Songs ({})", state.liked_page.total),
        (ActiveView::Playlists, 0) => format!("Playlists ({})", state.playlists_page.total),
        (ActiveView::Playlists, 1) => state
            .active_playlist()
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Items".to_string()),
        (ActiveView::Artists, 0) => "Followed Artists".to_string(),
        (ActiveView::Artists, 1) => state
            .active_artist()
            .map(|a| format!("{} Releases", a.name))
            .unwrap_or_else(|| "Releases".to_string()),
        (ActiveView::Artists, 2) => state
            .active_album()
            .map(|a| a.name.clone())
            .unwrap_or_else(|| "Tracks".to_string()),
        (ActiveView::Podcasts, 0) => format!("Shows ({})", state.shows_page.total),
        (ActiveView::Podcasts, 1) => state
            .active_show()
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "Episodes".to_string()),
        (ActiveView::Settings, 0) => "Settings (h/l or ←/→ adjust)".to_string(),
        (ActiveView::Settings, 1) => "Keybindings (Enter rebind · Backspace default)".to_string(),
        (ActiveView::Search, 0) => "Buckets".to_string(),
        (ActiveView::Search, 1) => state.search_bucket.label().to_string(),
        (ActiveView::Search, 2) => match &state.search_drill {
            SearchDrillState::Tracks { title, .. } if !title.is_empty() => title.clone(),
            SearchDrillState::Summary(_) => "Details".to_string(),
            SearchDrillState::Empty
            | SearchDrillState::Loading
            | SearchDrillState::EditorialUnavailable
            | SearchDrillState::Tracks { .. } => "Preview".to_string(),
        },
        // Out-of-range pane indices render no title.
        _ => String::new(),
    }
}

fn build_pane_lines<'a>(ctx: &PaneViewCtx<'a>, pane_index: usize) -> Vec<Line<'a>> {
    let s = ctx.state;
    match (s.active_view, pane_index) {
        (ActiveView::Liked, 0) => build_liked(ctx),
        (ActiveView::Playlists, 0) => build_playlists(ctx),
        (ActiveView::Playlists, 1) => build_playlist_items(ctx),
        (ActiveView::Artists, 0) => build_artists(ctx),
        (ActiveView::Artists, 1) => build_artist_albums(ctx),
        (ActiveView::Artists, 2) => build_album_tracks(ctx),
        (ActiveView::Podcasts, 0) => build_shows(ctx),
        (ActiveView::Podcasts, 1) => build_episodes(ctx),
        (ActiveView::Settings, 0) => build_settings_general(ctx),
        (ActiveView::Settings, 1) => build_settings_keys(ctx),
        (ActiveView::Search, 0) => build_search_buckets(ctx),
        (ActiveView::Search, 1) => build_search_bucket_lines(ctx),
        (ActiveView::Search, 2) => build_search_drill_lines(ctx),
        // Out-of-range pane indices render no rows.
        _ => Vec::new(),
    }
}
