use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::symbols::merge::MergeStrategy;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use spinner_core::keybindings::BindableAction;
use spinner_core::state::AppState;

use crate::ui::chrome::inset_h;
use crate::ui::hitmap::{HitMap, QueuePaneHit};
use crate::ui::marquee::marquee_text;
use crate::ui::panes::format_mm_ss;
use crate::ui::theme::ThemePalette;

#[expect(
    clippy::too_many_lines,
    reason = "spacious interactive 2-line card Queue pane rendering"
)]
#[expect(
    clippy::cognitive_complexity,
    reason = "linear 2-line queue card formatting loop"
)]
pub(crate) fn draw_queue_side_pane(
    frame: &mut Frame<'_>,
    area: Rect,
    ctx: (&AppState, &ThemePalette, &mut HitMap),
) {
    let (state, p, hit) = ctx;
    let toggle_key = state
        .prefs
        .keybindings
        .get(BindableAction::ToggleQueuePane)
        .display();
    let title = format!(" Queue ({}) [{toggle_key}] ", state.queue_state.queue.len());
    let focused = state.queue_pane_focused;
    let block = Block::bordered()
        .merge_borders(MergeStrategy::Exact)
        .border_style(if focused { p.border_focused } else { p.border })
        .title(Span::styled(title, p.title));
    let inner = inset_h(block.inner(area));
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        hit.queue_pane = Some(QueuePaneHit {
            outer: area,
            inner,
            rendered_scroll: 0,
            row_height: 3,
        });
        return;
    }
    let row_height: u16 = if inner.height >= 9 { 3 } else { 2 };
    let vis_items = usize::from(inner.height / row_height).max(1);
    let sel = state.queue_cursor.selected;
    let scroll = adjust_queue_scroll(state.queue_cursor.scroll, sel, vis_items);
    hit.queue_pane = Some(QueuePaneHit {
        outer: area,
        inner,
        rendered_scroll: scroll,
        row_height,
    });
    let width = usize::from(inner.width);
    let lines = if state.queue_state.queue.is_empty() {
        vec![Line::from(Span::styled("Queue is empty.", p.muted))]
    } else {
        let mut out = Vec::new();
        for (idx, item) in state
            .queue_state
            .queue
            .iter()
            .enumerate()
            .skip(scroll)
            .take(vis_items)
        {
            let is_sel = focused && idx == sel;
            let is_cur = state.playback.item.as_ref().map(|i| i.uri()) == Some(item.uri());
            let title_style = if is_sel {
                p.selected
            } else if is_cur {
                p.playing
            } else {
                p.text
            };
            let sub_style = if is_sel { p.selected } else { p.muted };
            let prefix = if is_sel {
                format!("> {:>2}. ", idx + 1)
            } else {
                format!("  {:>2}. ", idx + 1)
            };
            let title_w = width.saturating_sub(prefix.len());
            let title_txt = marquee_text(
                item.name(),
                title_w,
                (state.tick_count, state.prefs.marquee && (is_sel || is_cur)),
            );
            out.push(Line::from(Span::styled(
                format!("{prefix}{title_txt}"),
                title_style,
            )));
            let sub_indent = "      ";
            let sub_raw = format!(
                "{}  ·  {}",
                item.subtitle(),
                format_mm_ss(item.duration_ms())
            );
            let sub_w = width.saturating_sub(sub_indent.len());
            let sub_txt = marquee_text(
                &sub_raw,
                sub_w,
                (state.tick_count, state.prefs.marquee && (is_sel || is_cur)),
            );
            out.push(Line::from(Span::styled(
                format!("{sub_indent}{sub_txt}"),
                sub_style,
            )));
            if row_height >= 3 {
                out.push(Line::from(""));
            }
        }
        out
    };
    frame.render_widget(Paragraph::new(lines), inner);
}

fn adjust_queue_scroll(current: usize, selected: usize, visible: usize) -> usize {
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
