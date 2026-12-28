use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect, Spacing};
use ratatui::style::Style;
use ratatui::symbols::merge::MergeStrategy;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use spinner_core::keybindings::BindableAction;
use spinner_core::state::{AppState, AuthStatus, DetectedOrientation, ModalState, RecordStyle};

use crate::ui::chrome::{
    draw_breadcrumb_status_bar, draw_footer, draw_search_bar, draw_tabs_bar, inset_h,
    split_top_rows,
};
use crate::ui::hitmap::HitMap;
use crate::ui::layout_queue::draw_queue_side_pane;
use crate::ui::modals::{draw_add_to_playlist_modal, draw_info_modal};
use crate::ui::modals_help::draw_help_modal;
use crate::ui::now_playing::draw_now_playing;
use crate::ui::panes::draw_single_pane;
use crate::ui::record::frame_for;
use crate::ui::theme::{ThemePalette, palette_for};

const TWO_PANE_WIDE_PCT: u16 = 38;
const TWO_PANE_DEFAULT_PCT: u16 = 32;
const THREE_PANE_VERT_FIRST_PCT: u16 = 28;
const THREE_PANE_HORIZ_FIRST_PCT: u16 = 26;
const THREE_PANE_MID_PCT: u16 = 32;
const QUEUE_PANE_VERT_PCT: u16 = 26;
const QUEUE_PANE_HORIZ_PCT: u16 = 24;

#[expect(
    clippy::too_many_lines,
    reason = "top-level responsive layout split and modal dispatch"
)]
pub fn draw(frame: &mut Frame<'_>, state: &AppState) -> HitMap {
    let area = frame.area();
    let p = palette_for(state.effective_theme());
    if let Some(bg) = p.surface {
        frame.render_widget(Block::default().style(Style::default().bg(bg)), area);
    }
    let mut hit = HitMap::default();
    let compact_top = area.height < 24;
    let top_height = if compact_top { 3 } else { 5 };
    let search_height = 3;
    let stacked_bottom =
        area.width < 90 || state.effective_orientation() == DetectedOrientation::Vertical;
    let np_height = if stacked_bottom && area.height >= 20 {
        5
    } else {
        4
    };
    let footer_height = 1;

    let vertical = Layout::vertical([
        Constraint::Length(top_height),
        Constraint::Length(search_height),
        Constraint::Fill(1),
        Constraint::Length(np_height),
        Constraint::Length(footer_height),
    ])
    .split(area);

    draw_top_strip(frame, (vertical[0], compact_top), (state, &p, &mut hit));
    draw_search_bar(frame, vertical[1], (state, &p, &mut hit));
    draw_workspace(frame, vertical[2], (state, &p, &mut hit));
    draw_now_playing(frame, vertical[3], (state, &p, &mut hit));
    draw_footer(frame, vertical[4], (state, &p, &mut hit));

    match &state.modal {
        ModalState::ItemInfo { scroll } => {
            draw_info_modal(frame, (area, *scroll), (state, &p, &mut hit))
        }
        ModalState::Help { scroll } => {
            draw_help_modal(frame, (area, *scroll), (state, &p, &mut hit))
        }
        ModalState::AddToPlaylist { .. } => {
            draw_add_to_playlist_modal(frame, area, (state, &p, &mut hit))
        }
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
    let (left, rec_area) =
        if state.prefs.record_style == RecordStyle::Hidden || area.width < 92 || compact {
            (area, None)
        } else {
            let cols =
                Layout::horizontal([Constraint::Fill(1), Constraint::Length(13)]).split(area);
            (cols[0], Some(cols[1]))
        };

    let (crumb_opt, tabs_rect) = split_top_rows(left, compact);
    if let Some(crumb_rect) = crumb_opt {
        draw_breadcrumb_status_bar(frame, crumb_rect, (state, p));
    }
    draw_tabs_bar(frame, (tabs_rect, true), (state, p, hit));
    if let Some(rec) = rec_area {
        draw_record_widget(frame, rec, (state, p));
    }
}

fn draw_record_widget(frame: &mut Frame<'_>, area: Rect, ctx: (&AppState, &ThemePalette)) {
    let (state, p) = ctx;
    let glyph_frame = frame_for(
        state.prefs.record_style,
        state.record_frame,
        state.is_playing() && state.prefs.animations,
    );
    let inner = inset_h(area);
    let lines: Vec<Line<'_>> = glyph_frame
        .iter()
        .take(usize::from(inner.height))
        .map(|row| Line::from(Span::styled(*row, p.record)))
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line workspace split including optional Queue pane"
)]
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
    let is_vertical = state.effective_orientation() == DetectedOrientation::Vertical;
    let main_area = if state.is_queue_pane_visible() {
        let split = if is_vertical {
            Layout::vertical([
                Constraint::Fill(1),
                Constraint::Percentage(QUEUE_PANE_VERT_PCT),
            ])
            .spacing(Spacing::Overlap(1))
            .split(area)
        } else {
            Layout::horizontal([
                Constraint::Fill(1),
                Constraint::Percentage(QUEUE_PANE_HORIZ_PCT),
            ])
            .spacing(Spacing::Overlap(1))
            .split(area)
        };
        draw_queue_side_pane(frame, split[1], (state, p, hit));
        split[0]
    } else {
        area
    };
    let visible: Vec<usize> = state.visible_pane_range().collect();
    let constraints = pane_constraints(visible.len(), state.pane_count(), is_vertical);
    let chunks = if is_vertical {
        Layout::vertical(constraints)
            .spacing(Spacing::Overlap(1))
            .split(main_area)
    } else {
        Layout::horizontal(constraints)
            .spacing(Spacing::Overlap(1))
            .split(main_area)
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
            vec![
                Constraint::Percentage(TWO_PANE_WIDE_PCT),
                Constraint::Fill(1),
            ]
        }
        2 => vec![
            Constraint::Percentage(TWO_PANE_DEFAULT_PCT),
            Constraint::Fill(1),
        ],
        // 3+ visible panes in vertical stack use equalized top/mid percentages.
        _ if is_vertical => vec![
            Constraint::Percentage(THREE_PANE_VERT_FIRST_PCT),
            Constraint::Percentage(THREE_PANE_MID_PCT),
            Constraint::Fill(1),
        ],
        // Default 3-pane horizontal split.
        _ => vec![
            Constraint::Percentage(THREE_PANE_HORIZ_FIRST_PCT),
            Constraint::Percentage(THREE_PANE_MID_PCT),
            Constraint::Fill(1),
        ],
    }
}
