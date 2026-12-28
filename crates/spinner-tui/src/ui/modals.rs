use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph, Wrap};
use spinner_core::state::{AppState, ModalState};

use crate::ui::chrome::inset_h;
use crate::ui::hitmap::HitMap;
use crate::ui::panes::truncate_width;
use crate::ui::theme::ThemePalette;

pub(crate) fn centered_rect(area: Rect, max_w: u16, max_h: u16) -> Rect {
    let w = area.width.saturating_sub(8).min(max_w);
    let h = area.height.saturating_sub(4).min(max_h);
    Rect::new(
        area.x + (area.width.saturating_sub(w)) / 2,
        area.y + (area.height.saturating_sub(h)) / 2,
        w,
        h,
    )
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line item info modal layout"
)]
pub(crate) fn draw_info_modal(
    frame: &mut Frame<'_>,
    geom: (Rect, u16),
    ctx: (&AppState, &ThemePalette, &mut HitMap),
) {
    let (area, scroll) = geom;
    let (state, p, hit) = ctx;
    let rect = centered_rect(area, 74, 20);
    hit.modal = rect;
    frame.render_widget(Clear, rect);

    let info = state.selected_item_info();
    let title = match &info {
        Some(i) => format!(" {} Info (↑/↓ scroll · Esc/i close) ", i.kind),
        None => " Item Info (Esc/i to close) ".to_string(),
    };
    let mut block = Block::bordered()
        .border_style(p.border_focused)
        .title(Span::styled(title, p.title));
    if let Some(bg) = p.surface {
        block = block.style(Style::default().bg(bg));
    }
    let inner = inset_h(block.inner(rect));
    frame.render_widget(block, rect);

    let lines = if let Some(info) = info {
        let mut out = vec![
            Line::from(Span::styled(info.title, p.accent)),
            Line::from(""),
        ];
        for (label, value) in info.fields {
            out.push(Line::from(vec![
                Span::styled(format!("{label:<14}"), p.muted),
                Span::styled(value, p.text),
            ]));
        }
        out
    } else {
        vec![
            Line::from(""),
            Line::from(Span::styled("No item selected or playing.", p.muted)),
        ]
    };
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0)),
        inner,
    );
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line searchable Add-to-Playlist modal"
)]
#[expect(
    clippy::cognitive_complexity,
    reason = "flat modal empty/loaded list rendering"
)]
pub(crate) fn draw_add_to_playlist_modal(
    frame: &mut Frame<'_>,
    area: Rect,
    ctx: (&AppState, &ThemePalette, &mut HitMap),
) {
    let (state, p, hit) = ctx;
    let ModalState::AddToPlaylist {
        target_name,
        filter,
        selected,
        ..
    } = &state.modal
    else {
        return;
    };
    let rect = centered_rect(area, 64, 20);
    hit.modal = rect;
    frame.render_widget(Clear, rect);
    let mut block = Block::bordered()
        .border_style(p.border_focused)
        .title(Span::styled(
            " Add to Playlist (↑/↓ · Enter · Esc) ",
            p.title,
        ));
    if let Some(bg) = p.surface {
        block = block.style(Style::default().bg(bg));
    }
    let inner = inset_h(block.inner(rect));
    frame.render_widget(block, rect);
    if inner.width == 0 || inner.height < 4 {
        return;
    }
    let w = usize::from(inner.width);
    let playlists = state.editable_playlists(filter);
    let list_h = usize::from(inner.height.saturating_sub(3));
    let scroll = if list_h == 0 {
        0
    } else if *selected >= list_h {
        selected + 1 - list_h
    } else {
        0
    };
    let mut lines = vec![
        Line::from(Span::styled(
            truncate_width(&format!("Track: {target_name}"), w),
            p.accent,
        )),
        Line::from(vec![
            Span::styled("Filter: ", p.muted),
            Span::styled(
                if filter.is_empty() {
                    "(type to filter playlists)"
                } else {
                    filter.as_str()
                },
                if filter.is_empty() { p.muted } else { p.text },
            ),
        ]),
        Line::from(Span::styled("─".repeat(w), p.border)),
    ];
    if playlists.is_empty() {
        let msg = if state.playlists_phase.is_loading() {
            "Loading playlists..."
        } else {
            "No matching editable playlists."
        };
        lines.push(Line::from(Span::styled(msg, p.muted)));
    } else {
        for (slot, (idx, pl)) in playlists
            .iter()
            .enumerate()
            .skip(scroll)
            .take(list_h)
            .enumerate()
        {
            let is_sel = idx == *selected;
            let row_y = inner.y.saturating_add(3 + u16::try_from(slot).unwrap_or(0));
            hit.playlist_modal_rows
                .push((idx, Rect::new(inner.x, row_y, inner.width, 1)));
            let prefix = if is_sel { "> " } else { "  " };
            let text = truncate_width(&format!("{prefix}{} ({})", pl.name, pl.items_total), w);
            lines.push(Line::from(Span::styled(
                text,
                if is_sel { p.selected } else { p.text },
            )));
        }
    }
    frame.render_widget(Paragraph::new(lines), inner);
}
