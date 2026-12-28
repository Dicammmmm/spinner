use ratatui::text::Line;
use spinner_core::keybindings::BindableAction;
use spinner_core::state::{InputMode, LayoutOrientationMode, SearchBucket, SettingRow};

use crate::ui::panes::{
    PaneViewCtx, RowSpec, empty_line, format_explicit_title, format_mm_ss, format_simple_row,
    format_two_col_row, status_marker,
};

pub(crate) fn build_shows<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let s = ctx.state;
    if s.shows_phase.is_loading() && s.shows_page.items.is_empty() {
        return empty_line("Loading saved shows...", ctx.p);
    }
    if s.shows_page.items.is_empty() {
        return empty_line("No saved podcasts.", ctx.p);
    }
    s.shows_page
        .items
        .iter()
        .enumerate()
        .skip(ctx.scroll)
        .take(ctx.vis)
        .map(|(i, sh)| {
            let is_sel = i == ctx.sel;
            let badge = sh.total_episodes.to_string();
            format_simple_row(&RowSpec {
                is_sel,
                is_cur: false,
                marker: " ",
                primary: &sh.name,
                secondary: "",
                right: &badge,
                width: ctx.width,
                tick_count: s.tick_count,
                marquee: ctx.row_marquee(is_sel, false),
                palette: ctx.p,
            })
        })
        .collect()
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line episode list row formatting"
)]
pub(crate) fn build_episodes<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let eps = ctx.state.active_show_episodes();
    if ctx.state.show_episodes_phase.is_loading() && eps.is_empty() {
        return empty_line("Loading episodes...", ctx.p);
    }
    if eps.is_empty() {
        return empty_line("No episodes loaded.", ctx.p);
    }
    let ascii = ctx.state.prefs.ascii_only;
    eps.iter()
        .enumerate()
        .skip(ctx.scroll)
        .take(ctx.vis)
        .map(|(i, ep)| {
            let is_sel = i == ctx.sel;
            let badge = match ep.resume_point.as_ref() {
                Some(rp) if rp.fully_played => {
                    if ascii {
                        "*"
                    } else {
                        "✓"
                    }
                }
                Some(rp) if rp.resume_position_ms > 0 => {
                    if ascii {
                        "~"
                    } else {
                        "◐"
                    }
                }
                // Unplayed episodes (None or resume_position_ms == 0) fall back to playback marker.
                _ => status_marker(
                    (&ep.uri, ctx.playing_uri),
                    (ctx.state.playback.status, ascii),
                ),
            };
            let is_cur = ctx.playing_uri == Some(ep.uri.as_str());
            format_two_col_row(&RowSpec {
                is_sel,
                is_cur,
                marker: badge,
                primary: &format_explicit_title(&ep.name, ep.explicit),
                secondary: &ep.release_date,
                right: &format_mm_ss(ep.duration_ms),
                width: ctx.width,
                tick_count: ctx.state.tick_count,
                marquee: ctx.row_marquee(is_sel, is_cur),
                palette: ctx.p,
            })
        })
        .collect()
}

#[expect(
    clippy::too_many_lines,
    reason = "flat exhaustive settings row formatting"
)]
pub(crate) fn build_settings_general<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let s = ctx.state;
    let on_off = |b: bool| if b { "On" } else { "Off" };
    SettingRow::ALL
        .iter()
        .enumerate()
        .skip(ctx.scroll)
        .take(ctx.vis)
        .map(|(i, &row)| {
            let value = match row {
                SettingRow::Theme => format!("< {} >", s.effective_theme().label()),
                SettingRow::RecordStyle => format!("< {} >", s.prefs.record_style.label()),
                SettingRow::Animations => format!("< {} >", on_off(s.prefs.animations)),
                SettingRow::Marquee => format!("< {} >", on_off(s.prefs.marquee)),
                SettingRow::QueuePane => format!("< {} >", on_off(s.prefs.show_queue_pane)),
                SettingRow::LayoutOrientation => match s.prefs.layout_orientation_mode {
                    LayoutOrientationMode::Auto => {
                        format!("< Auto ({}) >", s.detected_orientation.label())
                    }
                    other @ (LayoutOrientationMode::Horizontal
                    | LayoutOrientationMode::Vertical) => format!("< {} >", other.label()),
                },
                SettingRow::NarrowThreshold => format!("< {} cols >", s.prefs.narrow_threshold),
                SettingRow::AsciiOnly => format!("< {} >", on_off(s.prefs.ascii_only)),
                SettingRow::Mouse => format!("< {} >", on_off(s.prefs.toggles.mouse)),
                SettingRow::MediaControls => {
                    format!("< {} >", on_off(s.prefs.toggles.media_controls))
                }
                SettingRow::SoloistMode => format!("< {} >", s.prefs.soloist_mode),
                SettingRow::ResetDefaults => "[Enter]".to_string(),
            };
            format_simple_row(&RowSpec {
                is_sel: i == ctx.sel,
                is_cur: false,
                marker: " ",
                primary: row.label(),
                secondary: "",
                right: &value,
                width: ctx.width,
                tick_count: s.tick_count,
                marquee: false,
                palette: ctx.p,
            })
        })
        .collect()
}

pub(crate) fn build_settings_keys<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    let s = ctx.state;
    BindableAction::ALL
        .iter()
        .enumerate()
        .skip(ctx.scroll)
        .take(ctx.vis)
        .map(|(i, &act)| {
            let cap = matches!(s.input_mode, InputMode::CaptureKey { action } if action == act);
            let badge = if cap {
                "[press key...]".to_string()
            } else {
                format!("[{}]", s.prefs.keybindings.get(act).display())
            };
            format_simple_row(&RowSpec {
                is_sel: i == ctx.sel,
                is_cur: cap,
                marker: " ",
                primary: act.label(),
                secondary: "",
                right: &badge,
                width: ctx.width,
                tick_count: s.tick_count,
                marquee: false,
                palette: ctx.p,
            })
        })
        .collect()
}

pub(crate) fn build_search_buckets<'a>(ctx: &PaneViewCtx<'a>) -> Vec<Line<'a>> {
    SearchBucket::ALL
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let count = ctx.state.search_bucket_len(*b).to_string();
            format_simple_row(&RowSpec {
                is_sel: i == ctx.sel,
                is_cur: ctx.state.search_bucket == *b,
                marker: " ",
                primary: b.label(),
                secondary: "",
                right: &count,
                width: ctx.width,
                tick_count: ctx.state.tick_count,
                marquee: false,
                palette: ctx.p,
            })
        })
        .collect()
}
