use ratatui::text::{Line, Span};
use spinner_core::model::PlaybackStatus;
use unicode_width::UnicodeWidthStr;

use crate::ui::marquee::marquee_text;
use crate::ui::panes::RowSpec;
use crate::ui::theme::ThemePalette;

const TWO_COL_ROW_PADDING_COLS: usize = 6;
const TWO_COL_PRIMARY_RATIO_PCT: usize = 58;
const SIMPLE_ROW_PADDING_COLS: usize = 4;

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

pub fn pad_to_width(s: &str, target_cols: usize) -> String {
    let w = s.width();
    if w >= target_cols {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + (target_cols - w));
    out.push_str(s);
    out.extend(std::iter::repeat_n(' ', target_cols - w));
    out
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

pub(crate) fn format_two_col_row<'a>(spec: &RowSpec<'_>) -> Line<'a> {
    let sel = if spec.is_sel { ">" } else { " " };
    let r_w = spec.right.width();
    let content_w = spec.width.saturating_sub(TWO_COL_ROW_PADDING_COLS + r_w);
    let p_w = content_w * TWO_COL_PRIMARY_RATIO_PCT / 100;
    let s_w = content_w.saturating_sub(p_w);
    let p_str = pad_to_width(
        &marquee_text(spec.primary, p_w, (spec.tick_count, spec.marquee)),
        p_w,
    );
    let s_str = pad_to_width(
        &marquee_text(spec.secondary, s_w, (spec.tick_count, spec.marquee)),
        s_w,
    );
    let text = format!("{sel} {} {p_str} {s_str} {}", spec.marker, spec.right);
    Line::from(Span::styled(text, row_style(spec)))
}

pub(crate) fn format_simple_row<'a>(spec: &RowSpec<'_>) -> Line<'a> {
    let sel = if spec.is_sel { ">" } else { " " };
    let badge_w = if spec.right.is_empty() {
        0
    } else {
        spec.right.width() + 1
    };
    let main_w = spec.width.saturating_sub(SIMPLE_ROW_PADDING_COLS + badge_w);
    let main_str = pad_to_width(
        &marquee_text(spec.primary, main_w, (spec.tick_count, spec.marquee)),
        main_w,
    );
    let text = if spec.right.is_empty() {
        format!("{sel} {} {main_str}", spec.marker)
    } else {
        format!("{sel} {} {main_str} {}", spec.marker, spec.right)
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
