use unicode_width::UnicodeWidthChar;
use unicode_width::UnicodeWidthStr;

use crate::ui::panes::truncate_width;

const START_PAUSE_TICKS: u64 = 8;
const TICKS_PER_COL: u64 = 1;
const LOOP_GAP: &str = "   ·   ";

/// Continuously loops `text` horizontally across `max_cols` display columns when `animated`
/// is true and `text` overflows `max_cols`. Falls back to static ellipsis truncation otherwise.
pub fn marquee_text(text: &str, max_cols: usize, anim: (u64, bool)) -> String {
    let (tick_count, animated) = anim;
    if max_cols == 0 {
        return String::new();
    }
    let total_w = text.width();
    if total_w <= max_cols {
        return text.to_string();
    }
    if !animated {
        return truncate_width(text, max_cols);
    }
    let ribbon = format!("{text}{LOOP_GAP}");
    let ribbon_w = ribbon.width();
    let scroll_ticks = u64::try_from(ribbon_w)
        .unwrap_or(0)
        .saturating_mul(TICKS_PER_COL);
    let cycle = START_PAUSE_TICKS.saturating_add(scroll_ticks);
    if cycle == 0 || ribbon_w == 0 {
        return truncate_width(text, max_cols);
    }
    let phase = tick_count % cycle;
    let offset_cols = if phase < START_PAUSE_TICKS {
        0usize
    } else {
        let step = (phase - START_PAUSE_TICKS) / TICKS_PER_COL;
        usize::try_from(step).unwrap_or(0) % ribbon_w
    };
    let doubled = format!("{ribbon}{ribbon}");
    slice_display_window(&doubled, offset_cols, max_cols)
}

fn slice_display_window(text: &str, skip_cols: usize, max_cols: usize) -> String {
    let mut skipped = 0usize;
    let mut taken = 0usize;
    let mut out = String::new();
    for ch in text.chars() {
        let w = ch.width().unwrap_or(0);
        if skipped < skip_cols {
            skipped += w;
            continue;
        }
        if taken + w > max_cols {
            break;
        }
        out.push(ch);
        taken += w;
    }
    out
}
