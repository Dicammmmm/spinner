use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::symbols::merge::MergeStrategy;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use spinner_core::keybindings::BindableAction;
use spinner_core::state::{AppState, DetectedOrientation};
use unicode_width::UnicodeWidthStr;

use crate::ui::chrome::inset_h;
use crate::ui::hitmap::HitMap;
use crate::ui::marquee::marquee_text;
use crate::ui::now_playing_parts::{transport_glyphs, volume_meter};
use crate::ui::now_playing_transport::{
    build_single_line_meta, build_transport_spans, draw_timeline_row, like_button_spec,
    record_transport_hitboxes, transport_width,
};
use crate::ui::panes::{format_explicit_title, truncate_width};
use crate::ui::theme::ThemePalette;

const WIDE_NOW_PLAYING_MIN_WIDTH: u16 = 90;
const COMPACT_TITLE_MIN_WIDTH: u16 = 44;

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
    let open_label = if area.width < 36 {
        format!(" [{open_key}] ")
    } else {
        format!(" [{open_key}] OPEN SPOTIFY ")
    };
    let title_text = if area.width < COMPACT_TITLE_MIN_WIDTH {
        " Spotify "
    } else {
        " Now Playing · Spotify "
    };
    let block = Block::bordered()
        .merge_borders(MergeStrategy::Exact)
        .border_style(p.border)
        .title(Span::styled(title_text, p.title))
        .title_top(Line::from(Span::styled(open_label.clone(), p.accent)).right_aligned());
    let inner = inset_h(block.inner(area));
    frame.render_widget(block, area);

    let open_w = u16::try_from(open_label.width()).unwrap_or(0);
    hit.open_spotify = Rect::new(area.right().saturating_sub(open_w + 1), area.y, open_w, 1);
    if inner.width < 16 || inner.height == 0 {
        return;
    }

    let is_wide = area.width >= WIDE_NOW_PLAYING_MIN_WIDTH
        && state.effective_orientation() == DetectedOrientation::Horizontal
        && inner.height >= 2;
    if is_wide {
        draw_wide_three_zone(frame, inner, (state, p, hit));
    } else {
        draw_stacked_rows(frame, inner, (state, p, hit));
    }
}

fn draw_wide_three_zone(
    frame: &mut Frame<'_>,
    inner: Rect,
    ctx: (&AppState, &ThemePalette, &mut HitMap),
) {
    let (state, p, hit) = ctx;
    let vol_str = volume_meter(state.playback.volume_percent, state.prefs.ascii_only);
    let zones = Layout::horizontal([
        Constraint::Percentage(28),
        Constraint::Fill(1),
        Constraint::Percentage(28),
    ])
    .spacing(2)
    .split(inner);

    draw_wide_left_meta(frame, zones[0], (state, p));
    draw_wide_center_transport(frame, zones[1], (state, p, hit));
    draw_wide_right_device_vol(frame, (zones[2], &vol_str), (state, p, hit));
}

fn draw_wide_left_meta(frame: &mut Frame<'_>, area: Rect, ctx: (&AppState, &ThemePalette)) {
    let (state, p) = ctx;
    let w = usize::from(area.width);
    let anim = state.prefs.marquee;
    let lines = if let Some(item) = state.playback.item.as_ref() {
        let title = format_explicit_title(item.name(), item.is_explicit());
        let artist = item.subtitle();
        let album = item.album_or_show_name();
        let sub = if !album.is_empty() {
            format!("{artist} · {album}")
        } else {
            artist
        };
        vec![
            Line::from(Span::styled(
                marquee_text(&title, w, (state.tick_count, anim)),
                p.text,
            )),
            Line::from(Span::styled(
                marquee_text(&sub, w, (state.tick_count, anim)),
                p.muted,
            )),
        ]
    } else {
        vec![
            Line::from(Span::styled(truncate_width("Nothing playing", w), p.muted)),
            Line::from(""),
        ]
    };
    frame.render_widget(Paragraph::new(lines), area);
}

fn draw_wide_center_transport(
    frame: &mut Frame<'_>,
    area: Rect,
    ctx: (&AppState, &ThemePalette, &mut HitMap),
) {
    let (state, p, hit) = ctx;
    let glyphs = transport_glyphs(state);
    let avail = usize::from(area.width);
    let show_seek = avail >= transport_width(glyphs, true, 1);
    let gap = if avail >= transport_width(glyphs, show_seek, 2) {
        2
    } else {
        1
    };
    let btn_w = transport_width(glyphs, show_seek, gap);
    let pad_left = avail.saturating_sub(btn_w) / 2;
    let start_x = area.x.saturating_add(u16::try_from(pad_left).unwrap_or(0));
    let row0 = Rect::new(area.x, area.y, area.width, 1);
    record_transport_hitboxes((start_x, area.y), (show_seek, gap), (glyphs, hit));
    let mut ctrl_spans = vec![Span::raw(" ".repeat(pad_left))];
    ctrl_spans.extend(build_transport_spans((state, p), glyphs, (show_seek, gap)));
    frame.render_widget(Paragraph::new(Line::from(ctrl_spans)), row0);

    let row1 = Rect::new(area.x, area.y + 1, area.width, 1);
    draw_timeline_row(frame, row1, (state, p, hit));
}

#[expect(
    clippy::too_many_lines,
    reason = "straight-line wide right zone device, like button, and volume meter"
)]
fn draw_wide_right_device_vol(
    frame: &mut Frame<'_>,
    geom: (Rect, &str),
    ctx: (&AppState, &ThemePalette, &mut HitMap),
) {
    let (area, vol_str) = geom;
    let (state, p, hit) = ctx;
    let w = usize::from(area.width);
    let (like_lbl, like_style) = like_button_spec(state, p);
    let dev_icon = if state.prefs.ascii_only { ">" } else { "♪" };
    let dev_raw = state
        .active_device_label()
        .map(|d| format!("{dev_icon} {d}"))
        .unwrap_or_default();
    let max_dev = w.saturating_sub(like_lbl.width() + 2);
    let dev_disp = truncate_width(&dev_raw, max_dev);
    let top_content_w = if dev_disp.is_empty() {
        like_lbl.width()
    } else {
        dev_disp.width() + 2 + like_lbl.width()
    };
    let top_pad = w.saturating_sub(top_content_w);
    let mut row0_spans = vec![Span::raw(" ".repeat(top_pad))];
    if !dev_disp.is_empty() {
        let dev_style = if state.playback.is_active || state.active_connect_device.is_some() {
            p.playing
        } else {
            p.muted
        };
        row0_spans.push(Span::styled(dev_disp, dev_style));
        row0_spans.push(Span::raw("  "));
    }
    let like_w = u16::try_from(like_lbl.width()).unwrap_or(1);
    hit.btn_like = Rect::new(area.right().saturating_sub(like_w), area.y, like_w, 1);
    row0_spans.push(Span::styled(like_lbl, like_style));
    frame.render_widget(
        Paragraph::new(Line::from(row0_spans)),
        Rect::new(area.x, area.y, area.width, 1),
    );

    let vol_w = vol_str.width();
    let vol_pad = w.saturating_sub(vol_w);
    let vol_row = Rect::new(area.x, area.y + 1, area.width, 1);
    let vol_bar_w = if state.prefs.ascii_only { 12 } else { 10 };
    let vol_x = area.x.saturating_add(u16::try_from(vol_pad).unwrap_or(0));
    hit.volume_bar = Rect::new(
        vol_x,
        vol_row.y,
        vol_bar_w.min(u16::try_from(vol_w).unwrap_or(10)),
        1,
    );
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::raw(" ".repeat(vol_pad)),
            Span::styled(vol_str.to_string(), p.accent),
        ])),
        vol_row,
    );
}

#[expect(
    clippy::too_many_lines,
    reason = "3-row stacked Now Playing layout for narrow/vertical viewports"
)]
fn draw_stacked_rows(
    frame: &mut Frame<'_>,
    inner: Rect,
    ctx: (&AppState, &ThemePalette, &mut HitMap),
) {
    let (state, p, hit) = ctx;
    let w = usize::from(inner.width);
    let (like_lbl, like_style) = like_button_spec(state, p);
    let like_w = u16::try_from(like_lbl.width()).unwrap_or(1);
    let meta_w = w.saturating_sub(like_lbl.width() + 2);
    let meta_text = build_single_line_meta(state, meta_w);
    let meta_pad = meta_w.saturating_sub(meta_text.width());
    hit.btn_like = Rect::new(inner.right().saturating_sub(like_w), inner.y, like_w, 1);
    let meta_style = if state.playback.item.is_some() {
        p.text
    } else {
        p.muted
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(meta_text, meta_style),
            Span::raw(" ".repeat(meta_pad + 2)),
            Span::styled(like_lbl, like_style),
        ])),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    if inner.height < 2 {
        return;
    }

    let ctrl_row = Rect::new(inner.x, inner.y + 1, inner.width, 1);
    let row_w = usize::from(ctrl_row.width);
    let vol_str = volume_meter(state.playback.volume_percent, state.prefs.ascii_only);
    let glyphs = transport_glyphs(state);
    let show_seek = row_w >= transport_width(glyphs, true, 1);
    let gap = if row_w >= transport_width(glyphs, show_seek, 2) + vol_str.width() + 2 {
        2
    } else {
        1
    };
    let btn_w = transport_width(glyphs, show_seek, gap);
    let pad_left = row_w.saturating_sub(btn_w) / 2;
    let ctrl_x = ctrl_row
        .x
        .saturating_add(u16::try_from(pad_left).unwrap_or(0));
    record_transport_hitboxes((ctrl_x, ctrl_row.y), (show_seek, gap), (glyphs, hit));
    let mut ctrl_spans = vec![Span::raw(" ".repeat(pad_left))];
    ctrl_spans.extend(build_transport_spans((state, p), glyphs, (show_seek, gap)));
    let right_avail = row_w.saturating_sub(pad_left + btn_w);
    if right_avail >= vol_str.width() + 2 {
        let gap = right_avail.saturating_sub(vol_str.width());
        ctrl_spans.push(Span::raw(" ".repeat(gap)));
        ctrl_spans.push(Span::styled(vol_str.clone(), p.accent));
        let vol_bar_w = if state.prefs.ascii_only { 12 } else { 10 };
        let vol_x = ctrl_row
            .x
            .saturating_add(u16::try_from(pad_left + btn_w + gap).unwrap_or(0));
        hit.volume_bar = Rect::new(
            vol_x,
            ctrl_row.y,
            vol_bar_w.min(u16::try_from(vol_str.width()).unwrap_or(10)),
            1,
        );
    } else {
        hit.volume_bar = Rect::default();
    }
    frame.render_widget(Paragraph::new(Line::from(ctrl_spans)), ctrl_row);

    if inner.height >= 3 {
        let time_w = ((inner.width * 3) / 4).clamp(24, 64).min(inner.width);
        let time_x = inner.x.saturating_add((inner.width - time_w) / 2);
        let time_row = Rect::new(time_x, inner.y + 2, time_w, 1);
        draw_timeline_row(frame, time_row, (state, p, hit));
    } else {
        hit.progress_bar = Rect::default();
    }
}
