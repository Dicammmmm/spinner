use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect, Spacing};
use ratatui::symbols::merge::MergeStrategy;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use spinner_core::keybindings::BindableAction;
use spinner_core::state::{ActiveView, AppState, AuthStatus, InputMode, SoloistStatus};
use unicode_width::UnicodeWidthStr;

use crate::ui::hitmap::HitMap;
use crate::ui::panes::truncate_width;
use crate::ui::theme::ThemePalette;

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
        .border_style(if focused { p.border_focused } else { p.border })
        .title(Span::styled(" Search (/) ", p.title));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut spans = Vec::new();
    if state.search_query.is_empty() && !focused {
        spans.push(Span::styled(
            "Type / to search tracks, artists, albums, playlists, shows...",
            p.muted,
        ));
    } else {
        spans.push(Span::styled(state.search_query.as_str(), p.text));
        if state.search_phase.is_loading() {
            spans.push(Span::styled("  (searching...)", p.muted));
        }
    }
    if let Some(secs) = state.search_cooldown_secs {
        spans.push(Span::styled(
            format!("  [Search cooldown {secs}s]"),
            p.warning,
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), inner);

    if focused && inner.width > 0 && inner.height > 0 {
        let q_w = u16::try_from(state.search_query.width()).unwrap_or(inner.width - 1);
        frame.set_cursor_position((inner.x + q_w.min(inner.width - 1), inner.y));
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line tab bar layout and hitbox setup"
)]
pub(crate) fn draw_tabs_bar(
    frame: &mut Frame<'_>,
    geom: (Rect, bool),
    ctx: (&AppState, &ThemePalette, &mut HitMap),
) {
    let (area, bordered) = geom;
    let (state, p, hit) = ctx;
    let inner = if bordered {
        let block = Block::bordered()
            .merge_borders(MergeStrategy::Exact)
            .border_style(p.border);
        let i = block.inner(area);
        frame.render_widget(block, area);
        i
    } else {
        area
    };
    let defs = [
        (ActiveView::Liked, "[1] Liked"),
        (ActiveView::Playlists, "[2] Playlists"),
        (ActiveView::Artists, "[3] Artists"),
        (ActiveView::Podcasts, "[4] Podcasts"),
        (ActiveView::Queue, "[5] Queue"),
        (ActiveView::Settings, "[6] Settings"),
    ];
    let mut spans = Vec::new();
    let mut x = inner.x;
    for (idx, (view, text)) in defs.iter().enumerate() {
        let label = format!(" {text} ");
        let w = u16::try_from(label.width()).unwrap_or(0);
        hit.tabs[idx] = Rect::new(x, inner.y, w, 1);
        let style = if state.active_view == *view {
            p.badge
        } else {
            p.text
        };
        spans.push(Span::styled(label, style));
        spans.push(Span::raw(" "));
        x = x.saturating_add(w + 1);
    }
    if inner.width > x.saturating_sub(inner.x) + 18 {
        spans.push(Span::styled(
            format!("  Theme: {}", state.effective_theme().label()),
            p.muted,
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), inner);
}

pub(crate) fn draw_breadcrumb_status_bar(
    frame: &mut Frame<'_>,
    area: Rect,
    ctx: (&AppState, &ThemePalette),
) {
    let (state, p) = ctx;
    let block = Block::bordered()
        .merge_borders(MergeStrategy::Exact)
        .border_style(p.border);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let sep = if state.prefs.ascii_only {
        " > "
    } else {
        " › "
    };
    let crumb = state.breadcrumbs().join(sep);
    let login_key = state.prefs.keybindings.get(BindableAction::Login).display();
    let auth_out = format!("Auth: signed out [{login_key}]");
    let auth_exp = format!("Auth: expired [{login_key}]");
    let (auth_lbl, auth_style) = match &state.auth_status {
        AuthStatus::Checking => ("Auth: ...", p.muted),
        AuthStatus::LoggedOut => (auth_out.as_str(), p.warning),
        AuthStatus::LoggingIn => ("Auth: browser login...", p.accent),
        AuthStatus::Authenticated { .. } => ("Auth: OK", p.accent),
        AuthStatus::Expired => (auth_exp.as_str(), p.error),
    };
    let (sol_lbl, sol_style) = match &state.soloist_status {
        SoloistStatus::Starting => ("Soloist: starting", p.muted),
        SoloistStatus::Connected { .. } => ("Soloist: ready", p.accent),
        SoloistStatus::NotPaired => ("Soloist: unpaired", p.error),
        SoloistStatus::Expired(_) => ("Soloist: expired", p.error),
        SoloistStatus::Error(_) => ("Soloist: error", p.error),
    };
    let right_w = format!(" {auth_lbl} │ {sol_lbl} ").width() + 1;
    let crumb_disp = truncate_width(&crumb, usize::from(inner.width).saturating_sub(right_w));
    let line = Line::from(vec![
        Span::styled(crumb_disp, p.title),
        Span::styled("  │  ", p.muted),
        Span::styled(auth_lbl, auth_style),
        Span::styled(" │ ", p.muted),
        Span::styled(sol_lbl, sol_style),
    ]);
    frame.render_widget(Paragraph::new(line), inner);
}

pub(crate) fn draw_footer(frame: &mut Frame<'_>, area: Rect, ctx: (&AppState, &ThemePalette)) {
    let (state, p) = ctx;
    if let Some(banner) = &state.banner {
        let text = banner.remaining_secs.map_or_else(
            || format!(" {} ", banner.message),
            |secs| format!(" {} ({secs}s) ", banner.message),
        );
        let style = if banner.is_error { p.error } else { p.warning };
        frame.render_widget(Paragraph::new(Line::from(Span::styled(text, style))), area);
        return;
    }
    let mode_label = match state.input_mode {
        InputMode::Normal => " NORMAL ",
        InputMode::Search => " SEARCH ",
        InputMode::CaptureKey { .. } => " REBIND ",
    };
    let normal = format_normal_hints(state);
    let hints = match state.input_mode {
        InputMode::Normal => normal.as_str(),
        InputMode::Search => " Type to search · Up/Down select · Enter search/play · Esc normal ",
        InputMode::CaptureKey { .. } => " Press any key to bind · Backspace default · Esc cancel ",
    };
    let extra = state
        .status_line
        .as_deref()
        .or(state.soloist_warning.as_deref())
        .or(state.refresh_warning.as_deref())
        .unwrap_or("");
    let mut spans = vec![
        Span::styled(mode_label, p.badge),
        Span::styled(hints, p.muted),
    ];
    if !extra.is_empty() {
        spans.push(Span::styled(format!("│ {extra}"), p.warning));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn format_normal_hints(state: &AppState) -> String {
    let kb = &state.prefs.keybindings;
    format!(
        " h/j/k/l nav · {} play · {}/{} queue · {} shuf · {} open · {} info · {} search · {} help · {} quit ",
        kb.get(BindableAction::TogglePlayPause).display(),
        kb.get(BindableAction::AddToQueue).display(),
        kb.get(BindableAction::Dequeue).display(),
        kb.get(BindableAction::ToggleShuffle).display(),
        kb.get(BindableAction::OpenSpotify).display(),
        kb.get(BindableAction::ItemInfo).display(),
        kb.get(BindableAction::Search).display(),
        kb.get(BindableAction::Help).display(),
        kb.get(BindableAction::Quit).display(),
    )
}

pub(crate) fn split_top_rows(left: Rect, compact: bool) -> std::rc::Rc<[Rect]> {
    if compact {
        Layout::vertical([Constraint::Length(3), Constraint::Length(2)])
            .spacing(Spacing::Overlap(1))
            .split(left)
    } else {
        Layout::vertical([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(3),
        ])
        .spacing(Spacing::Overlap(1))
        .split(left)
    }
}
