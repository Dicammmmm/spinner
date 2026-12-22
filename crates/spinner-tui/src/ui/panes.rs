use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::symbols::merge::MergeStrategy;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use spinner_core::model::{PlayableItem, PlaybackStatus};
use spinner_core::state::{ActiveView, AppState, InputMode, SearchDrillState};
use unicode_width::UnicodeWidthStr;

use crate::ui::hitmap::{HitMap, PaneHit};
use crate::ui::pane_extra::{
    build_episodes, build_queue, build_search_buckets, build_settings_general, build_settings_keys,
    build_shows,
};
use crate::ui::pane_lists::{
    build_album_tracks, build_artist_albums, build_artists, build_liked, build_playlist_items,
    build_playlists,
};
use crate::ui::search_panes::{build_search_bucket_lines, build_search_drill_lines};
use crate::ui::theme::ThemePalette;

pub(crate) struct RowSpec<'a> {
    pub is_sel: bool,
    pub is_cur: bool,
    pub marker: &'a str,
    pub primary: &'a str,
    pub secondary: &'a str,
    pub right: &'a str,
    pub width: usize,
    pub palette: &'a ThemePalette,
}

pub(crate) struct PaneViewCtx<'a> {
    pub state: &'a AppState,
    pub playing_uri: Option<&'a str>,
    pub sel: usize,
    pub scroll: usize,
    pub vis: usize,
    pub width: usize,
    pub p: &'a ThemePalette,
}

pub fn format_mm_ss(ms: u64) -> String {
    let total_secs = ms / 1000;
    format!("{:02}:{:02}", total_secs / 60, total_secs % 60)
}

pub(crate) fn format_explicit_title(name: &str, explicit: bool) -> String {
    if explicit {
        format!("[E] {name}")
    } else {
        name.to_string()
    }
}

pub fn truncate_width(s: &str, max_cols: usize) -> String {
    if s.width() <= max_cols {
        return s.to_string();
    }
    if max_cols <= 1 {
        return "…".chars().take(max_cols).collect();
    }
    let mut out = String::new();
    let mut used = 0usize;
    for ch in s.chars() {
        let w = ch.to_string().width();
        if used + w + 1 > max_cols {
            break;
        }
        out.push(ch);
        used += w;
    }
    out.push('…');
    out
}

pub(crate) fn draw_single_pane(
    frame: &mut Frame<'_>,
    area: Rect,
    args: (usize, &AppState, &ThemePalette, &mut HitMap),
) {
    let (pane_index, state, p, hit) = args;
    let focused = state.input_mode == InputMode::Normal && state.focused_pane == pane_index;
    let title = pane_title(state, pane_index);
    let block = Block::bordered()
        .merge_borders(MergeStrategy::Exact)
        .border_style(if focused { p.border_focused } else { p.border })
        .title(Span::styled(format!(" {title} "), p.title));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    hit.panes.push(PaneHit {
        pane_index,
        outer: area,
        inner,
        header_rows: 0,
    });
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    let sel = state.pane_cursors[pane_index].selected;
    let vis = usize::from(inner.height);
    let scroll = adjust_scroll(state.pane_cursors[pane_index].scroll, sel, vis);
    let ctx = PaneViewCtx {
        state,
        playing_uri: state.playback.item.as_ref().map(PlayableItem::uri),
        sel,
        scroll,
        vis,
        width: usize::from(inner.width),
        p,
    };
    let lines = build_pane_lines(&ctx, pane_index);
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
        (ActiveView::Queue, 0) => format!("Queue ({})", state.queue_state.queue.len()),
        (ActiveView::Settings, 0) => "Settings (h/l or ←/→ adjust)".to_string(),
        (ActiveView::Settings, 1) => "Keybindings (Enter rebind · Backspace default)".to_string(),
        (ActiveView::Search, 0) => "Buckets".to_string(),
        (ActiveView::Search, 1) => state.search_bucket.label().to_string(),
        (ActiveView::Search, 2) => match &state.search_drill {
            SearchDrillState::Tracks { title, .. } if !title.is_empty() => title.clone(),
            SearchDrillState::Empty
            | SearchDrillState::Loading
            | SearchDrillState::EditorialUnavailable
            | SearchDrillState::Tracks { .. } => "Preview".to_string(),
        },
        _ => String::new(),
    }
}

pub(crate) fn status_marker(
    uris: (&str, Option<&str>),
    mode: (PlaybackStatus, bool),
) -> &'static str {
    let (uri, playing_uri) = uris;
    let (status, ascii_only) = mode;
    if playing_uri != Some(uri) {
        return " ";
    }
    match (status, ascii_only) {
        (PlaybackStatus::Playing, true) => ">",
        (PlaybackStatus::Playing, false) => "▸",
        (PlaybackStatus::Paused, true) => "=",
        (PlaybackStatus::Paused, false) => "‖",
        (PlaybackStatus::Buffering | PlaybackStatus::Idle, _) => " ",
    }
}

pub(crate) fn empty_line<'a>(msg: &'a str, p: &ThemePalette) -> Vec<Line<'a>> {
    vec![Line::from(Span::styled(format!("  {msg}"), p.muted))]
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
        (ActiveView::Queue, 0) => build_queue(ctx),
        (ActiveView::Settings, 0) => build_settings_general(ctx),
        (ActiveView::Settings, 1) => build_settings_keys(ctx),
        (ActiveView::Search, 0) => build_search_buckets(ctx),
        (ActiveView::Search, 1) => build_search_bucket_lines(ctx),
        (ActiveView::Search, 2) => build_search_drill_lines(ctx),
        _ => Vec::new(),
    }
}

pub(crate) fn format_two_col_row<'a>(spec: &RowSpec<'_>) -> Line<'a> {
    let sel = if spec.is_sel { ">" } else { " " };
    let content_w = spec.width.saturating_sub(5 + spec.right.width());
    let p_w = content_w * 58 / 100;
    let s_w = content_w.saturating_sub(p_w);
    let p_str = truncate_width(spec.primary, p_w.saturating_sub(1));
    let s_str = truncate_width(spec.secondary, s_w.saturating_sub(1));
    let text = format!(
        "{sel} {} {:<p_w$} {:<s_w$} {}",
        spec.marker, p_str, s_str, spec.right
    );
    Line::from(Span::styled(text, row_style(spec)))
}

pub(crate) fn format_simple_row<'a>(spec: &RowSpec<'_>) -> Line<'a> {
    let sel = if spec.is_sel { ">" } else { " " };
    let badge_w = if spec.right.is_empty() {
        0
    } else {
        spec.right.width() + 1
    };
    let main_w = spec.width.saturating_sub(4 + badge_w);
    let main_str = truncate_width(spec.primary, main_w.saturating_sub(1));
    let text = if spec.right.is_empty() {
        format!("{sel} {} {:<main_w$}", spec.marker, main_str)
    } else {
        format!("{sel} {} {:<main_w$} {}", spec.marker, main_str, spec.right)
    };
    Line::from(Span::styled(text, row_style(spec)))
}

fn row_style(spec: &RowSpec<'_>) -> ratatui::style::Style {
    if spec.is_sel {
        spec.palette.selected
    } else if spec.is_cur {
        spec.palette.playing
    } else {
        spec.palette.text
    }
}
