use spinner_core::model::RepeatMode;
use spinner_core::state::AppState;

pub(crate) type GlyphTuple = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

pub fn volume_meter(percent: u8, ascii_only: bool) -> String {
    let clamped = percent.min(100);
    let half_steps = (usize::from(clamped) + 2) / 5;
    let full = half_steps / 2;
    let has_half = (half_steps % 2) == 1;
    let empty = 10usize.saturating_sub(full + usize::from(has_half));
    if ascii_only {
        let mut s = String::with_capacity(17);
        s.push('[');
        s.extend(std::iter::repeat_n('#', full));
        if has_half {
            s.push('-');
        }
        s.extend(std::iter::repeat_n('.', empty));
        s.push_str(&format!("] {clamped:>3}%"));
        s
    } else {
        let mut s = String::with_capacity(24);
        s.extend(std::iter::repeat_n('█', full));
        if has_half {
            s.push('▌');
        }
        s.extend(std::iter::repeat_n('─', empty));
        s.push_str(&format!(" {clamped:>3}%"));
        s
    }
}

pub(crate) fn transport_glyphs(state: &AppState) -> GlyphTuple {
    let ascii = state.prefs.ascii_only;
    let (prev, play, next) = if ascii {
        (
            "|<",
            if state.is_playing() {
                "[ || ]"
            } else {
                "[ |> ]"
            },
            ">|",
        )
    } else {
        (
            "|◀",
            if state.is_playing() {
                "[ ❚❚ ]"
            } else {
                "[ ▶ ]"
            },
            "▶|",
        )
    };
    let shuf = match (state.playback.shuffle, ascii) {
        (true, true) => "[S]",
        (false, true) => "[s]",
        (true, false) => "[⇄]",
        (false, false) => "[→]",
    };
    let rep = match (state.playback.repeat, ascii) {
        (RepeatMode::Off, true) => "[r]",
        (RepeatMode::Context, true) => "[R]",
        (RepeatMode::Track, true) => "[1]",
        (RepeatMode::Off | RepeatMode::Context, false) => "[↻]",
        (RepeatMode::Track, false) => "[↻1]",
    };
    (shuf, prev, play, next, rep)
}

pub(crate) fn progress_segments(
    state: &AppState,
    bar_w: u16,
    times: (u64, u64),
) -> (String, &'static str, String) {
    let (pos_ms, dur_ms) = times;
    let ratio = if dur_ms > 0 {
        let p_f = format!("{pos_ms}").parse::<f64>().unwrap_or(0.0);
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
