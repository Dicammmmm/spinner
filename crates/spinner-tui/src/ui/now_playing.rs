use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::symbols::merge::MergeStrategy;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use spinner_core::keybindings::BindableAction;
use spinner_core::model::{PlayableItem, RepeatMode};
use spinner_core::state::AppState;
use unicode_width::UnicodeWidthStr;

use crate::ui::hitmap::HitMap;
use crate::ui::panes::{format_explicit_title, format_mm_ss, truncate_width};
use crate::ui::theme::ThemePalette;

const SEEK_BACK_LABEL: &str = "-15s";
const SEEK_FWD_LABEL: &str = "+15s";

type GlyphTuple = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);
type BarMetrics<'a> = (u16, &'a str, &'a str);

fn volume_meter(percent: u8, ascii_only: bool) -> String {
    let level = (usize::from(percent) * 8 + 50) / 100;
    if ascii_only {
        let bars: String = (0..8).map(|i| if i < level { '=' } else { '-' }).collect();
        format!("[{bars}]")
    } else {
        const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
        BARS.iter()
            .enumerate()
            .map(|(i, c)| if i < level { *c } else { '·' })
            .collect()
    }
}

fn transport_glyphs(state: &AppState) -> GlyphTuple {
    let ascii = state.prefs.ascii_only;
    let (prev, play, next) = if ascii {
        ("|<", if state.is_playing() { "||" } else { "|>" }, ">|")
    } else {
        ("«", if state.is_playing() { "‖" } else { "▸" }, "»")
    };
    let shuf = match (state.playback.shuffle, ascii) {
        (true, true) => "S",
        (false, true) => "s",
        (true, false) => "⇄",
        (false, false) => "→",
    };
    let rep = match (state.playback.repeat, ascii) {
        (RepeatMode::Off, true) => "r",
        (RepeatMode::Context, true) => "R",
        (RepeatMode::Track, true) => "1",
        (RepeatMode::Off, false) => "↻",
        (RepeatMode::Context, false) => "⇄",
        (RepeatMode::Track, false) => "①",
    };
    (shuf, prev, play, next, rep)
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line now playing bar layout"
)]
pub(crate) fn draw_now_playing(
    frame: &mut Frame<'_>,
    area: Rect,
    ctx: (&AppState, &ThemePalette, &mut HitMap),
) {
    let (state, p, hit) = ctx;
    let open_key = state
        .prefs
        .keybindings
        .get(BindableAction::OpenNowPlayingSpotify)
        .display();
    let open_label = format!(" [{open_key}] OPEN SPOTIFY ");
    let block = Block::bordered()
        .merge_borders(MergeStrategy::Exact)
        .border_style(p.border)
        .title(Span::styled(" Now Playing · Spotify ", p.title))
        .title_top(Line::from(Span::styled(open_label.clone(), p.accent)).right_aligned());
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let open_w = u16::try_from(open_label.width()).unwrap_or(0);
    hit.open_spotify = Rect::new(area.right().saturating_sub(open_w + 1), area.y, open_w, 1);
    if inner.width < 24 || inner.height == 0 {
        return;
    }

    let glyphs = transport_glyphs(state);
    let vol_str = volume_meter(state.playback.volume_percent, state.prefs.ascii_only);
    let dur_ms = state
        .playback
        .item
        .as_ref()
        .map(PlayableItem::duration_ms)
        .unwrap_or(0);
    let time_str = format!(
        "{} / {}",
        format_mm_ss(state.playback.position_ms),
        format_mm_ss(dur_ms)
    );
    let bar_w = if inner.width > 76 { 16u16 } else { 10u16 };
    let label_w = compute_label_width((inner.width, bar_w), glyphs, (&time_str, &vol_str));
    let label_disp = format!("{:<label_w$}", truncate_width(&now_label(state), label_w));

    record_hitboxes(
        (inner, label_disp.width()),
        (glyphs, (bar_w, &time_str, &vol_str)),
        (state, hit),
    );
    let spans = build_spans(
        (state, p),
        (glyphs, (&label_disp, &time_str, &vol_str)),
        (bar_w, dur_ms),
    );
    frame.render_widget(Paragraph::new(Line::from(spans)), inner);
}

fn now_label(state: &AppState) -> String {
    state
        .playback
        .item
        .as_ref()
        .map(|i| {
            format!(
                "{} — {}",
                format_explicit_title(i.name(), i.is_explicit()),
                i.subtitle()
            )
        })
        .unwrap_or_else(|| "Nothing playing".to_string())
}

fn compute_label_width(
    dims: (u16, u16),
    glyphs: (&str, &str, &str, &str, &str),
    meta: (&str, &str),
) -> usize {
    let (inner_w, bar_w) = dims;
    let (shuf, prev, play, next, rep) = glyphs;
    let (time_str, vol_str) = meta;
    let btn_w = shuf.width()
        + prev.width()
        + SEEK_BACK_LABEL.width()
        + play.width()
        + SEEK_FWD_LABEL.width()
        + next.width()
        + rep.width()
        + 6;
    let fixed_w = btn_w + 2 + usize::from(bar_w) + 1 + time_str.width() + 2 + vol_str.width() + 2;
    usize::from(inner_w).saturating_sub(fixed_w)
}

fn record_hitboxes(
    geom: (Rect, usize),
    layout: (GlyphTuple, BarMetrics<'_>),
    out: (&AppState, &mut HitMap),
) {
    let (inner, label_cols) = geom;
    let (glyphs, metrics) = layout;
    let (state, hit) = out;
    let (shuf, prev, play, next, rep) = glyphs;
    let (bar_w, time_str, vol_str) = metrics;
    let mut x = inner
        .x
        .saturating_add(u16::try_from(label_cols).unwrap_or(0) + 1);
    let place = |x: &mut u16, text: &str| {
        let w = u16::try_from(text.width()).unwrap_or(0);
        let r = Rect::new(*x, inner.y, w, 1);
        *x = x.saturating_add(w + 1);
        r
    };
    hit.btn_shuffle = place(&mut x, shuf);
    hit.btn_prev = place(&mut x, prev);
    hit.btn_seek_back_15 = place(&mut x, SEEK_BACK_LABEL);
    hit.btn_play_pause = place(&mut x, play);
    hit.btn_seek_fwd_15 = place(&mut x, SEEK_FWD_LABEL);
    hit.btn_next = place(&mut x, next);
    hit.btn_repeat = place(&mut x, rep);
    x = x.saturating_add(1);
    hit.progress_bar = if state.playback.restrictions.can_seek() {
        Rect::new(x, inner.y, bar_w, 1)
    } else {
        Rect::default()
    };
    let time_w = u16::try_from(time_str.width()).unwrap_or(0);
    let vol_w = u16::try_from(vol_str.width()).unwrap_or(0);
    hit.volume_bar = Rect::new(x.saturating_add(bar_w + 1 + time_w + 2), inner.y, vol_w, 1);
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line transport span construction"
)]
fn build_spans<'a>(
    ctx: (&AppState, &ThemePalette),
    content: (GlyphTuple, (&str, &str, &str)),
    bar_info: (u16, u64),
) -> Vec<Span<'a>> {
    let (state, p) = ctx;
    let (glyphs, texts) = content;
    let (shuf_g, prev_g, play_g, next_g, rep_g) = glyphs;
    let (label_disp, time_str, vol_str) = texts;
    let (bar_w, dur_ms) = bar_info;
    let r = state.playback.restrictions;

    let (filled_str, knob, empty_str) = progress_segments(state, bar_w, dur_ms);
    let shuf_style = if r.disallows_toggling_shuffle() || !state.playback.shuffle {
        p.muted
    } else {
        p.playing
    };
    let prev_style = if r.can_skip_prev() { p.accent } else { p.muted };
    let play_style = if state.is_playing() && r.disallows_pausing() {
        p.muted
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
    let prog_style = if r.can_seek() {
        p.progress_filled
    } else {
        p.muted
    };
    let knob_style = if r.can_seek() { p.accent } else { p.muted };

    vec![
        Span::styled(label_disp.to_string(), p.text),
        Span::raw(" "),
        Span::styled(shuf_g, shuf_style),
        Span::raw(" "),
        Span::styled(prev_g, prev_style),
        Span::raw(" "),
        Span::styled(SEEK_BACK_LABEL, seek_style),
        Span::raw(" "),
        Span::styled(play_g, play_style),
        Span::raw(" "),
        Span::styled(SEEK_FWD_LABEL, seek_style),
        Span::raw(" "),
        Span::styled(next_g, next_style),
        Span::raw(" "),
        Span::styled(rep_g, rep_style),
        Span::raw("  "),
        Span::styled(filled_str, prog_style),
        Span::styled(knob, knob_style),
        Span::styled(empty_str, p.progress_empty),
        Span::raw(" "),
        Span::styled(time_str.to_string(), p.muted),
        Span::raw("  "),
        Span::styled(vol_str.to_string(), p.accent),
    ]
}

fn progress_segments(state: &AppState, bar_w: u16, dur_ms: u64) -> (String, &'static str, String) {
    let ratio = if dur_ms > 0 {
        let p_f = format!("{}", state.playback.position_ms)
            .parse::<f64>()
            .unwrap_or(0.0);
        let d_f = format!("{dur_ms}").parse::<f64>().unwrap_or(1.0);
        (p_f / d_f).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let scaled = (ratio * f64::from(bar_w))
        .round()
        .clamp(0.0, f64::from(bar_w));
    let filled = format!("{scaled:.0}")
        .parse::<usize>()
        .unwrap_or(0)
        .min(usize::from(bar_w.saturating_sub(1)));
    let empty = usize::from(bar_w).saturating_sub(filled + 1);
    let (f_ch, knob, e_ch) = if state.prefs.ascii_only {
        ("=", "o", "-")
    } else {
        ("━", "●", "─")
    };
    (f_ch.repeat(filled), knob, e_ch.repeat(empty))
}
