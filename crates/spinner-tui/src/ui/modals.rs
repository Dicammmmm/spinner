use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph, Wrap};
use spinner_core::keybindings::BindableAction;
use spinner_core::state::AppState;

use crate::ui::hitmap::HitMap;
use crate::ui::theme::ThemePalette;

fn centered_rect(area: Rect, max_w: u16, max_h: u16) -> Rect {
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
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let lines = if let Some(info) = info {
        let mut out = vec![
            Line::from(Span::styled(info.title, p.accent)),
            Line::from(""),
        ];
        for (label, value) in info.fields {
            out.push(Line::from(vec![
                Span::styled(format!("  {label:<14}"), p.muted),
                Span::styled(value, p.text),
            ]));
        }
        out
    } else {
        vec![
            Line::from(""),
            Line::from(Span::styled("  No item selected or playing.", p.muted)),
        ]
    };
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0)),
        inner,
    );
}

pub(crate) fn draw_help_modal(
    frame: &mut Frame<'_>,
    area: Rect,
    ctx: (&AppState, &ThemePalette, &mut HitMap),
) {
    let (state, p, hit) = ctx;
    let rect = centered_rect(area, 72, 24);
    hit.modal = rect;
    frame.render_widget(Clear, rect);

    let mut block = Block::bordered()
        .border_style(p.border_focused)
        .title(Span::styled(" spinner — Help (?) ", p.title));
    if let Some(bg) = p.surface {
        block = block.style(Style::default().bg(bg));
    }
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    let lines = build_help_lines(state, p);
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

#[expect(clippy::too_many_lines, reason = "declarative help modal text table")]
fn build_help_lines<'a>(state: &AppState, p: &ThemePalette) -> Vec<Line<'a>> {
    let kb = &state.prefs.keybindings;
    let k = |a: BindableAction| kb.get(a).display();
    let mut lines = vec![
        Line::from(Span::styled("Navigation", p.accent)),
        Line::from("  [1]-[6]          Liked, Playlists, Artists, Podcasts, Queue, Settings"),
        Line::from("  Tab / h/l / ←/→  Switch split pane focus"),
        Line::from("  j/k or ↑/↓       Move selection (PgUp/PgDn jump 10)"),
        Line::from(format!(
            "  {:<17}Live multi-type search (Esc exits)",
            k(BindableAction::Search)
        )),
        Line::from(""),
        Line::from(Span::styled("Playback & Queue", p.accent)),
        Line::from("  Enter / 2x click Play selected item or drill in"),
        Line::from(format!(
            "  {:<17}Play / Pause",
            k(BindableAction::TogglePlayPause)
        )),
        Line::from(format!(
            "  {:<17}Next / Previous in active list",
            format!(
                "{} / {}",
                k(BindableAction::NextTrack),
                k(BindableAction::PrevTrack)
            )
        )),
        Line::from(format!(
            "  {:<17}Add to queue / Dequeue locally (auto-skip)",
            format!(
                "{} / {}",
                k(BindableAction::AddToQueue),
                k(BindableAction::Dequeue)
            )
        )),
        Line::from(format!(
            "  {:<17}Toggle shuffle",
            k(BindableAction::ToggleShuffle)
        )),
        Line::from(format!(
            "  {:<17}Repeat playlist / Repeat track",
            format!(
                "{} / {}",
                k(BindableAction::RepeatPlaylist),
                k(BindableAction::RepeatTrack)
            )
        )),
        Line::from(format!(
            "  {:<17}Seek -15s / +15s (tracks & podcasts)",
            format!(
                "{} / {}",
                k(BindableAction::SeekBack15),
                k(BindableAction::SeekForward15)
            )
        )),
        Line::from(format!(
            "  {:<17}Volume up / down (click/scroll bar)",
            format!(
                "{} / {}",
                k(BindableAction::VolumeUp),
                k(BindableAction::VolumeDown)
            )
        )),
        Line::from("  Media keys       Windows SMTC & Win+A flyout supported"),
    ];
    lines.extend(build_help_general_lines(state, p));
    lines
}

fn build_help_general_lines<'a>(state: &AppState, p: &ThemePalette) -> Vec<Line<'a>> {
    let kb = &state.prefs.keybindings;
    let k = |a: BindableAction| kb.get(a).display();
    vec![
        Line::from(""),
        Line::from(Span::styled("General", p.accent)),
        Line::from(format!(
            "  {:<17}Cycle theme (saved to config.toml)",
            k(BindableAction::CycleTheme)
        )),
        Line::from(format!(
            "  {:<17}Prev / Next record style (incl. Hidden)",
            format!(
                "{} / {}",
                k(BindableAction::PrevRecordStyle),
                k(BindableAction::NextRecordStyle)
            )
        )),
        Line::from(format!(
            "  {:<17}Toggle animations",
            k(BindableAction::ToggleAnimations)
        )),
        Line::from(format!(
            "  {:<17}Item info / Open selected / Open playing",
            format!(
                "{} / {} / {}",
                k(BindableAction::ItemInfo),
                k(BindableAction::OpenSpotify),
                k(BindableAction::OpenNowPlayingSpotify)
            )
        )),
        Line::from(format!(
            "  {:<17}Login / Quit (Ctrl+C always quits)",
            format!("{} / {}", k(BindableAction::Login), k(BindableAction::Quit))
        )),
        Line::from("  Mouse copy       Hold Shift (WinTerm/Kitty) or Option (iTerm2)"),
    ]
}
