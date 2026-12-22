use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect, Spacing};
use ratatui::style::Style;
use ratatui::symbols::merge::MergeStrategy;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use spinner_core::keybindings::BindableAction;
use spinner_core::state::{AppState, AuthStatus, DetectedOrientation, ModalState, RecordStyle};

use crate::ui::chrome::{
    draw_breadcrumb_status_bar, draw_footer, draw_search_bar, draw_tabs_bar, split_top_rows,
};
use crate::ui::hitmap::HitMap;
use crate::ui::modals::{draw_help_modal, draw_info_modal};
use crate::ui::now_playing::draw_now_playing;
use crate::ui::panes::draw_single_pane;
use crate::ui::record::frame_for;
use crate::ui::theme::{ThemePalette, palette_for};

pub fn draw(frame: &mut Frame<'_>, state: &AppState) -> HitMap {
    let area = frame.area();
    let p = palette_for(state.effective_theme());
    if let Some(bg) = p.surface {
        frame.render_widget(Block::default().style(Style::default().bg(bg)), area);
    }
    let mut hit = HitMap::default();
    let compact_top = area.height < 22;
    let top_height = if compact_top { 5 } else { 7 };

    let vertical = Layout::vertical([
        Constraint::Length(top_height),
        Constraint::Fill(1),
        Constraint::Length(3),
        Constraint::Length(1),
    ])
    .spacing(Spacing::Overlap(1))
    .split(area);

    draw_top_strip(frame, (vertical[0], compact_top), (state, &p, &mut hit));
    draw_workspace(frame, vertical[1], (state, &p, &mut hit));
    draw_now_playing(frame, vertical[2], (state, &p, &mut hit));
    draw_footer(frame, vertical[3], (state, &p));

    match state.modal {
        ModalState::ItemInfo { scroll } => {
            draw_info_modal(frame, (area, scroll), (state, &p, &mut hit))
        }
        ModalState::Help => draw_help_modal(frame, area, (state, &p, &mut hit)),
        ModalState::None => {}
    }
    hit
}

fn draw_top_strip(
    frame: &mut Frame<'_>,
    geom: (Rect, bool),
    ctx: (&AppState, &ThemePalette, &mut HitMap),
) {
    let (area, compact) = geom;
    let (state, p, hit) = ctx;
    let (left, rec_area) = if state.prefs.record_style == RecordStyle::Hidden {
        (area, None)
    } else {
        let rec_col = if compact { 11 } else { 13 };
        let cols = Layout::horizontal([Constraint::Fill(1), Constraint::Length(rec_col)])
            .spacing(Spacing::Overlap(1))
            .split(area);
        (cols[0], Some(cols[1]))
    };

    let rows = split_top_rows(left, compact);
    draw_search_bar(frame, rows[0], (state, p, hit));
    draw_tabs_bar(frame, (rows[1], !compact), (state, p, hit));
    if !compact {
        draw_breadcrumb_status_bar(frame, rows[2], (state, p));
    }
    if let Some(area) = rec_area {
        draw_record_widget(frame, (area, compact), (state, p));
    }
}

fn draw_record_widget(frame: &mut Frame<'_>, geom: (Rect, bool), ctx: (&AppState, &ThemePalette)) {
    let (area, compact) = geom;
    let (state, p) = ctx;
    let glyph_frame = frame_for(
        state.prefs.record_style,
        state.record_frame,
        state.is_playing() && state.prefs.animations,
    );
    let inner = if compact {
        area
    } else {
        let block = Block::bordered()
            .merge_borders(MergeStrategy::Exact)
            .border_style(p.border);
        let i = block.inner(area);
        frame.render_widget(block, area);
        i
    };
    let lines: Vec<Line<'_>> = glyph_frame
        .iter()
        .take(usize::from(inner.height))
        .map(|row| Line::from(Span::styled(*row, p.record)))
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

fn draw_workspace(frame: &mut Frame<'_>, area: Rect, ctx: (&AppState, &ThemePalette, &mut HitMap)) {
    let (state, p, hit) = ctx;
    if matches!(
        state.auth_status,
        AuthStatus::LoggedOut | AuthStatus::Expired
    ) {
        draw_auth_gate(frame, area, (state, p));
        return;
    }
    if state.auth_status == AuthStatus::LoggingIn {
        draw_logging_in(frame, area, p);
        return;
    }
    let visible: Vec<usize> = state.visible_pane_range().collect();
    let is_vertical = state.effective_orientation() == DetectedOrientation::Vertical;
    let constraints = pane_constraints(visible.len(), state.pane_count(), is_vertical);
    let chunks = if is_vertical {
        Layout::vertical(constraints)
            .spacing(Spacing::Overlap(1))
            .split(area)
    } else {
        Layout::horizontal(constraints)
            .spacing(Spacing::Overlap(1))
            .split(area)
    };
    for (slot, &pane_idx) in visible.iter().enumerate() {
        draw_single_pane(frame, chunks[slot], (pane_idx, state, p, hit));
    }
}

fn draw_logging_in(frame: &mut Frame<'_>, area: Rect, p: &ThemePalette) {
    let block = Block::bordered()
        .merge_borders(MergeStrategy::Exact)
        .border_style(p.border_focused)
        .title(Span::styled(" Signing In ", p.title));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "  Waiting for Spotify authorization in your browser...",
            p.accent,
        )),
        Line::from(Span::styled("  Press [Esc] to cancel.", p.muted)),
    ];
    frame.render_widget(Paragraph::new(lines), inner);
}

fn draw_auth_gate(frame: &mut Frame<'_>, area: Rect, ctx: (&AppState, &ThemePalette)) {
    let (state, p) = ctx;
    let block = Block::bordered()
        .merge_borders(MergeStrategy::Exact)
        .border_style(p.border_focused)
        .title(Span::styled(" Sign In Required ", p.title));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let msg = if state.auth_status == AuthStatus::Expired {
        "Your 6-month Spotify login expired."
    } else {
        "Sign in with Spotify to load your library and search."
    };
    let key = state.prefs.keybindings.get(BindableAction::Login).display();
    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(format!("  {msg}"), p.warning)),
        Line::from(Span::styled(
            format!("  Press [{key}] to sign in via browser PKCE, or run `spinner setup`."),
            p.text,
        )),
    ];
    frame.render_widget(Paragraph::new(lines), inner);
}

fn pane_constraints(vis_len: usize, total_panes: usize, is_vertical: bool) -> Vec<Constraint> {
    match vis_len {
        1 => vec![Constraint::Fill(1)],
        2 if is_vertical || total_panes == 3 => {
            vec![Constraint::Percentage(38), Constraint::Fill(1)]
        }
        2 => vec![Constraint::Percentage(32), Constraint::Fill(1)],
        _ if is_vertical => vec![
            Constraint::Percentage(28),
            Constraint::Percentage(32),
            Constraint::Fill(1),
        ],
        _ => vec![
            Constraint::Percentage(26),
            Constraint::Percentage(32),
            Constraint::Fill(1),
        ],
    }
}
