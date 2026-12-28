use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use spinner_core::model::RepeatMode;
use spinner_core::state::AppState;
use unicode_width::UnicodeWidthStr;

use crate::ui::hitmap::HitMap;
use crate::ui::marquee::marquee_text;
use crate::ui::now_playing_parts::{GlyphTuple, progress_segments};
use crate::ui::panes::{format_explicit_title, format_mm_ss, pad_to_width, truncate_width};
use crate::ui::theme::ThemePalette;

const SEEK_BACK_LABEL: &str = "-15s";
const SEEK_FWD_LABEL: &str = "+15s";

pub(crate) fn draw_timeline_row(
    frame: &mut Frame<'_>,
    area: Rect,
    ctx: (&AppState, &ThemePalette, &mut HitMap),
) {
    let (state, p, hit) = ctx;
    let dur_ms = state.playback.duration_ms();
    let pos_ms = state.playback.effective_position_ms(state.now_ms);
    let left_t = format_mm_ss(pos_ms);
    let right_t = format_mm_ss(dur_ms);
    let bar_w_usize = usize::from(area.width)
        .saturating_sub(left_t.width() + right_t.width() + 2)
        .max(4);
    let bar_w = u16::try_from(bar_w_usize).unwrap_or(6);
    let (filled, knob, empty) = progress_segments(state, bar_w, (pos_ms, dur_ms));
    let can_seek = state.playback.restrictions.can_seek();
    let bar_x = area
        .x
        .saturating_add(u16::try_from(left_t.width() + 1).unwrap_or(6));
    hit.progress_bar = if can_seek {
        Rect::new(bar_x, area.y, bar_w, 1)
    } else {
        Rect::default()
    };
    let prog_style = if can_seek { p.progress_filled } else { p.muted };
    let knob_style = if can_seek { p.accent } else { p.muted };
    let line = Line::from(vec![
        Span::styled(left_t, p.muted),
        Span::raw(" "),
        Span::styled(filled, prog_style),
        Span::styled(knob, knob_style),
        Span::styled(empty, p.progress_empty),
        Span::raw(" "),
        Span::styled(right_t, p.muted),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

pub(crate) fn build_single_line_meta(state: &AppState, max_w: usize) -> String {
    let Some(item) = state.playback.item.as_ref() else {
        return truncate_width("Nothing playing", max_w);
    };
    let title = format_explicit_title(item.name(), item.is_explicit());
    let artist = item.subtitle();
    let album = item.album_or_show_name();
    let full = if max_w >= 54 && !album.is_empty() {
        format!("{title} — {artist} · {album}")
    } else {
        format!("{title} — {artist}")
    };
    marquee_text(&full, max_w, (state.tick_count, state.prefs.marquee))
}

pub(crate) fn like_button_spec(
    state: &AppState,
    p: &ThemePalette,
) -> (String, ratatui::style::Style) {
    let liked = state
        .playback
        .item
        .as_ref()
        .is_some_and(|i| state.liked_uris.contains(i.uri()));
    let lbl = match (liked, state.prefs.ascii_only) {
        (true, true) => "[*]".to_string(),
        (false, true) => "[ ]".to_string(),
        (true, false) => "[♥]".to_string(),
        (false, false) => "[♡]".to_string(),
    };
    let style = if liked { p.playing } else { p.muted };
    (pad_to_width(&lbl, lbl.width()), style)
}

pub(crate) fn transport_width(glyphs: GlyphTuple, show_seek_btns: bool, gap: usize) -> usize {
    let (shuf, prev, play, next, rep) = glyphs;
    let base = shuf.width() + prev.width() + play.width() + next.width() + rep.width() + gap * 4;
    if show_seek_btns {
        base + SEEK_BACK_LABEL.width() + SEEK_FWD_LABEL.width() + gap * 2
    } else {
        base
    }
}

pub(crate) fn record_transport_hitboxes(
    origin: (u16, u16),
    opts: (bool, usize),
    out: (GlyphTuple, &mut HitMap),
) {
    let (start_x, y) = origin;
    let (show_seek_btns, gap) = opts;
    let (glyphs, hit) = out;
    let (shuf, prev, play, next, rep) = glyphs;
    let gap_u16 = u16::try_from(gap).unwrap_or(1);
    let mut x = start_x;
    let place = |x: &mut u16, text: &str| {
        let w = u16::try_from(text.width()).unwrap_or(0);
        let r = Rect::new(*x, y, w, 1);
        *x = x.saturating_add(w + gap_u16);
        r
    };
    hit.btn_shuffle = place(&mut x, shuf);
    hit.btn_prev = place(&mut x, prev);
    hit.btn_seek_back_15 = if show_seek_btns {
        place(&mut x, SEEK_BACK_LABEL)
    } else {
        Rect::default()
    };
    hit.btn_play_pause = place(&mut x, play);
    hit.btn_seek_fwd_15 = if show_seek_btns {
        place(&mut x, SEEK_FWD_LABEL)
    } else {
        Rect::default()
    };
    hit.btn_next = place(&mut x, next);
    hit.btn_repeat = place(&mut x, rep);
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line transport button styling"
)]
#[expect(
    clippy::cognitive_complexity,
    reason = "flat transport button style flags"
)]
pub(crate) fn build_transport_spans<'a>(
    ctx: (&AppState, &ThemePalette),
    glyphs: GlyphTuple,
    opts: (bool, usize),
) -> Vec<Span<'a>> {
    let (state, p) = ctx;
    let (show_seek_btns, gap) = opts;
    let (shuf_g, prev_g, play_g, next_g, rep_g) = glyphs;
    let sep = if gap >= 2 { "  " } else { " " };
    let r = state.playback.restrictions;
    let shuf_style = if r.disallows_toggling_shuffle() || !state.playback.shuffle {
        p.muted
    } else {
        p.playing
    };
    let prev_style = if r.can_skip_prev() { p.accent } else { p.muted };
    let play_style = if state.is_playing() && r.disallows_pausing() {
        p.muted
    } else if state.is_playing() {
        p.badge
    } else {
        p.playing
    };
    let next_style = if r.can_skip_next() { p.accent } else { p.muted };
    let seek_style = if r.can_seek() { p.accent } else { p.muted };
    let rep_disallowed = match state.playback.repeat.next() {
        RepeatMode::Context => r.disallows_toggling_repeat_context(),
        RepeatMode::Track => r.disallows_toggling_repeat_track(),
        RepeatMode::Off => false,
    };
    let rep_style = if rep_disallowed || state.playback.repeat == RepeatMode::Off {
        p.muted
    } else {
        p.playing
    };
    let mut spans = vec![
        Span::styled(shuf_g, shuf_style),
        Span::raw(sep),
        Span::styled(prev_g, prev_style),
        Span::raw(sep),
    ];
    if show_seek_btns {
        spans.push(Span::styled(SEEK_BACK_LABEL, seek_style));
        spans.push(Span::raw(sep));
    }
    spans.push(Span::styled(play_g, play_style));
    spans.push(Span::raw(sep));
    if show_seek_btns {
        spans.push(Span::styled(SEEK_FWD_LABEL, seek_style));
        spans.push(Span::raw(sep));
    }
    spans.extend([
        Span::styled(next_g, next_style),
        Span::raw(sep),
        Span::styled(rep_g, rep_style),
    ]);
    spans
}
