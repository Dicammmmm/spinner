use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Margin, Rect, Spacing};
use ratatui::symbols::merge::MergeStrategy;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use spinner_core::keybindings::BindableAction;
use spinner_core::state::{ActiveView, AppState, InputMode};
use unicode_width::UnicodeWidthStr;

use crate::ui::chrome_status::{auth_badge, device_badge};
use crate::ui::hitmap::HitMap;
use crate::ui::panes::truncate_width;
use crate::ui::theme::ThemePalette;

pub(crate) fn inset_h(rect: Rect) -> Rect {
    if rect.width >= 4 {
        rect.inner(Margin::new(1, 0))
    } else {
        rect
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line padded inline Search bar rendering and cursor placement"
)]
pub(crate) fn draw_search_bar(
    frame: &mut Frame<'_>,
    area: Rect,
    ctx: (&AppState, &ThemePalette, &mut HitMap),
) {
    let (state, p, hit) = ctx;
    hit.search_bar = area;
    let focused = state.input_mode == InputMode::Search;
    let block = Block::bordered()
        .merge_borders(MergeStrategy::Exact)
        .border_style(if focused { p.border_focused } else { p.border });
    let inner = inset_h(block.inner(area));
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let max_w = usize::from(inner.width);
    let sep = if state.prefs.ascii_only { "|" } else { "│" };
    let label_txt = "Search [/]";
    let sep_txt = format!(" {sep} ");
    let prefix_w = label_txt.width() + sep_txt.width();
    let input_budget = max_w.saturating_sub(prefix_w);
    let mut spans = vec![
        Span::styled(label_txt, if focused { p.accent } else { p.title }),
        Span::styled(sep_txt, p.muted),
    ];
    if state.search_query.is_empty() && !focused {
        let placeholder = if input_budget >= 58 {
            "Type / to search tracks, artists, albums, playlists, shows..."
        } else {
            "Type / to search..."
        };
        spans.push(Span::styled(
            truncate_width(placeholder, input_budget),
            p.muted,
        ));
    } else {
        spans.push(Span::styled(
            truncate_width(&state.search_query, input_budget),
            p.text,
        ));
        if state.search_phase.is_loading() {
            spans.push(Span::styled("  (searching...)", p.muted));
        }
    }
    if let Some(secs) = state.search_cooldown_secs {
        spans.push(Span::styled(format!(" [{secs}s]"), p.warning));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), inner);

    if focused {
        let cur_offset = prefix_w.saturating_add(state.search_query.width());
        let cur_u16 = u16::try_from(cur_offset).unwrap_or(inner.width - 1);
        frame.set_cursor_position((inner.x + cur_u16.min(inner.width - 1), inner.y));
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line responsive tab bar layout and hitbox setup"
)]
pub(crate) fn draw_tabs_bar(
    frame: &mut Frame<'_>,
    geom: (Rect, bool),
    ctx: (&AppState, &ThemePalette, &mut HitMap),
) {
    let (area, bordered) = geom;
    let (state, p, hit) = ctx;
    let inner = inset_h(if bordered {
        let block = Block::bordered()
            .merge_borders(MergeStrategy::Exact)
            .border_style(p.border);
        let i = block.inner(area);
        frame.render_widget(block, area);
        i
    } else {
        area
    });
    let defs: [(ActiveView, &str); 5] = if inner.width >= 72 {
        [
            (ActiveView::Liked, " [1] Liked "),
            (ActiveView::Playlists, " [2] Playlists "),
            (ActiveView::Artists, " [3] Artists "),
            (ActiveView::Podcasts, " [4] Podcasts "),
            (ActiveView::Settings, " [5] Settings "),
        ]
    } else if inner.width >= 44 {
        [
            (ActiveView::Liked, "1:Liked"),
            (ActiveView::Playlists, "2:Lists"),
            (ActiveView::Artists, "3:Art"),
            (ActiveView::Podcasts, "4:Pods"),
            (ActiveView::Settings, "5:Cfg"),
        ]
    } else {
        [
            (ActiveView::Liked, "1L"),
            (ActiveView::Playlists, "2P"),
            (ActiveView::Artists, "3A"),
            (ActiveView::Podcasts, "4S"),
            (ActiveView::Settings, "5*"),
        ]
    };
    let tab_gap = if inner.width >= 72 { "  " } else { " " };
    let tab_gap_w = u16::try_from(tab_gap.width()).unwrap_or(1);
    let mut spans = Vec::new();
    let mut x = inner.x;
    for (idx, (view, label)) in defs.iter().enumerate() {
        let w = u16::try_from(label.width()).unwrap_or(0);
        hit.tabs[idx] = Rect::new(x, inner.y, w, 1);
        let style = if state.active_view == *view {
            p.badge
        } else {
            p.text
        };
        spans.push(Span::styled(*label, style));
        spans.push(Span::raw(tab_gap));
        x = x.saturating_add(w + tab_gap_w);
    }
    if inner.width > x.saturating_sub(inner.x) + 20 {
        spans.push(Span::styled(
            format!("  Theme: {}", state.effective_theme().label()),
            p.muted,
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), inner);
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line top breadcrumb, status, device, and user bar"
)]
pub(crate) fn draw_breadcrumb_status_bar(
    frame: &mut Frame<'_>,
    area: Rect,
    ctx: (&AppState, &ThemePalette),
) {
    let (state, p) = ctx;
    let block = Block::bordered()
        .merge_borders(MergeStrategy::Exact)
        .border_style(p.border);
    let inner = inset_h(block.inner(area));
    frame.render_widget(block, area);
    let compact = inner.width < 68;
    let sep = if state.prefs.ascii_only {
        " > "
    } else {
        " › "
    };
    let crumb = state.breadcrumbs().join(sep);
    let (auth_lbl, auth_style) = auth_badge(state, compact, p);
    let (dev_lbl, dev_style) = device_badge(state, compact, p);
    let bar = if state.prefs.ascii_only { "|" } else { "│" };
    let status_note = state
        .status_line
        .as_deref()
        .or(state.soloist_warning.as_deref())
        .or(state.refresh_warning.as_deref());
    let right_base_w = auth_lbl.width() + dev_lbl.width() + 5;
    let total_w = usize::from(inner.width);
    let show_note = status_note
        .filter(|n| !n.is_empty() && total_w > right_base_w + crumb.width().min(20) + 12);
    let note_budget = show_note
        .map(|n| n.width().min(total_w.saturating_sub(right_base_w + 24)))
        .unwrap_or(0);
    let note_reserve = if note_budget > 0 { note_budget + 3 } else { 0 };
    let crumb_max = total_w.saturating_sub(right_base_w + note_reserve + 2);
    let crumb_disp = truncate_width(&crumb, crumb_max);
    let mut right_spans = Vec::new();
    if let Some(note) = show_note
        && note_budget > 0
    {
        right_spans.push(Span::styled(truncate_width(note, note_budget), p.warning));
        right_spans.push(Span::styled(format!(" {bar} "), p.muted));
    }
    right_spans.push(Span::styled(dev_lbl, dev_style));
    right_spans.push(Span::styled(format!(" {bar} "), p.muted));
    right_spans.push(Span::styled(auth_lbl, auth_style));
    let right_w: usize = right_spans.iter().map(|s| s.content.width()).sum();
    let pad = total_w.saturating_sub(crumb_disp.width() + right_w);
    let mut spans = vec![
        Span::styled(crumb_disp, p.title),
        Span::raw(" ".repeat(pad)),
    ];
    spans.extend(right_spans);
    frame.render_widget(Paragraph::new(Line::from(spans)), inner);
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line minimal footer with optional left banner and right-aligned help"
)]
pub(crate) fn draw_footer(
    frame: &mut Frame<'_>,
    area: Rect,
    ctx: (&AppState, &ThemePalette, &mut HitMap),
) {
    let (state, p, hit) = ctx;
    let inner = inset_h(area);
    let max_w = usize::from(inner.width);
    if max_w == 0 || inner.height == 0 {
        return;
    }
    let help_key = state.prefs.keybindings.get(BindableAction::Help).display();
    let help_lbl = format!("[{help_key}] Help");
    let help_w = help_lbl.width();
    let help_w_u16 = u16::try_from(help_w).unwrap_or(0);
    hit.btn_help = if max_w >= help_w {
        Rect::new(
            inner.right().saturating_sub(help_w_u16),
            inner.y,
            help_w_u16,
            1,
        )
    } else {
        Rect::default()
    };
    let left_budget = max_w.saturating_sub(help_w + 2);
    let left_span: Option<Span<'_>> = if let Some(banner) = &state.banner {
        let text = banner.remaining_secs.map_or_else(
            || banner.message.clone(),
            |secs| format!("{} ({secs}s)", banner.message),
        );
        let style = if banner.is_error { p.error } else { p.warning };
        Some(Span::styled(truncate_width(&text, left_budget), style))
    } else if matches!(state.input_mode, InputMode::CaptureKey { .. }) {
        Some(Span::styled(
            truncate_width(
                "REBIND: Press key to bind · Backspace default · Esc cancel",
                left_budget,
            ),
            p.badge,
        ))
    } else {
        None
    };

    let mut spans = Vec::new();
    let left_w = if let Some(sp) = left_span {
        let w = sp.content.width();
        spans.push(sp);
        w
    } else {
        0
    };
    if max_w >= left_w + help_w {
        let pad = max_w.saturating_sub(left_w + help_w);
        spans.push(Span::raw(" ".repeat(pad)));
        spans.push(Span::styled(help_lbl, p.muted));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), inner);
}

pub(crate) fn split_top_rows(left: Rect, compact: bool) -> (Option<Rect>, Rect) {
    if compact {
        (None, left)
    } else {
        let top_pair = Layout::vertical([Constraint::Length(3), Constraint::Length(3)])
            .spacing(Spacing::Overlap(1))
            .split(left);
        (Some(top_pair[0]), top_pair[1])
    }
}
