use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use spinner_core::state::{SortDirection, TableSort, TrackSortColumn};
use unicode_width::UnicodeWidthStr;

use crate::ui::hitmap::ColumnHeaderHit;
use crate::ui::marquee::marquee_text;
use crate::ui::panes::{pad_to_width, truncate_width};
use crate::ui::theme::ThemePalette;

#[derive(Debug, Clone, Copy)]
pub(crate) struct TableColSpec {
    pub col: TrackSortColumn,
    pub label: &'static str,
    pub width: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct TrackTableLayout {
    pub prefix_w: usize,
    pub cols: Vec<TableColSpec>,
    pub sep: &'static str,
    pub hrule: &'static str,
    pub cross: &'static str,
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "independent visual row flags for track table rendering"
)]
pub(crate) struct TrackRowCells<'a> {
    pub is_sel: bool,
    pub is_cur: bool,
    pub is_liked: bool,
    pub marquee: bool,
    pub tick_count: u64,
    pub ascii_only: bool,
    pub marker: &'a str,
    pub track: &'a str,
    pub album: &'a str,
    pub artist: &'a str,
    pub length: &'a str,
}

impl TrackTableLayout {
    #[expect(
        clippy::too_many_lines,
        reason = "responsive 4-col / 3-col / 2-col width calculation"
    )]
    pub(crate) fn for_width(total_w: usize, ascii_only: bool) -> Self {
        let prefix_w = 6usize;
        let (sep, hrule, cross) = if ascii_only {
            ("|", "-", "+")
        } else {
            ("│", "─", "┼")
        };
        let len_w = 6usize;
        let cols = if total_w >= 66 {
            let body = total_w.saturating_sub(prefix_w + len_w + 9);
            let track_w = (body * 39 / 100).max(8);
            let album_w = (body * 31 / 100).max(6);
            let artist_w = body.saturating_sub(track_w + album_w).max(6);
            vec![
                TableColSpec {
                    col: TrackSortColumn::Track,
                    label: "Track",
                    width: track_w,
                },
                TableColSpec {
                    col: TrackSortColumn::Album,
                    label: "Album",
                    width: album_w,
                },
                TableColSpec {
                    col: TrackSortColumn::Artist,
                    label: "Artist",
                    width: artist_w,
                },
                TableColSpec {
                    col: TrackSortColumn::Length,
                    label: "Length",
                    width: len_w,
                },
            ]
        } else if total_w >= 44 {
            let body = total_w.saturating_sub(prefix_w + len_w + 6);
            let track_w = (body * 56 / 100).max(8);
            let artist_w = body.saturating_sub(track_w).max(6);
            vec![
                TableColSpec {
                    col: TrackSortColumn::Track,
                    label: "Track",
                    width: track_w,
                },
                TableColSpec {
                    col: TrackSortColumn::Artist,
                    label: "Artist",
                    width: artist_w,
                },
                TableColSpec {
                    col: TrackSortColumn::Length,
                    label: "Length",
                    width: len_w,
                },
            ]
        } else {
            let track_w = total_w.saturating_sub(prefix_w + len_w + 3).max(6);
            vec![
                TableColSpec {
                    col: TrackSortColumn::Track,
                    label: "Track",
                    width: track_w,
                },
                TableColSpec {
                    col: TrackSortColumn::Length,
                    label: "Len",
                    width: len_w,
                },
            ]
        };
        Self {
            prefix_w,
            cols,
            sep,
            hrule,
            cross,
        }
    }

    pub(crate) fn push_header_hits(&self, target: (Rect, usize), out: &mut Vec<ColumnHeaderHit>) {
        let (inner, pane_index) = target;
        let mut x = inner
            .x
            .saturating_add(u16::try_from(self.prefix_w).unwrap_or(4));
        for (i, spec) in self.cols.iter().enumerate() {
            if i > 0 {
                x = x.saturating_add(3);
            }
            let w = u16::try_from(spec.width).unwrap_or(0);
            out.push(ColumnHeaderHit {
                pane_index,
                column: spec.col,
                rect: Rect::new(x, inner.y, w, 1),
            });
            x = x.saturating_add(w);
        }
    }

    pub(crate) fn header_lines<'a>(
        &self,
        opts: (Option<TableSort>, bool),
        p: &ThemePalette,
    ) -> [Line<'a>; 2] {
        let (active_sort, ascii_only) = opts;
        let sep_str = format!(" {} ", self.sep);
        let mut header_spans = vec![Span::raw(" ".repeat(self.prefix_w))];
        let mut rule_parts = vec![self.hrule.repeat(self.prefix_w)];
        for (i, spec) in self.cols.iter().enumerate() {
            if i > 0 {
                header_spans.push(Span::styled(sep_str.clone(), p.muted));
                rule_parts.push(format!("{}{}{}", self.hrule, self.cross, self.hrule));
            }
            let arrow = active_sort
                .filter(|s| s.column == spec.col)
                .map(|s| match (s.direction, ascii_only) {
                    (SortDirection::Asc, true) => " ^",
                    (SortDirection::Desc, true) => " v",
                    (SortDirection::Asc, false) => " ▲",
                    (SortDirection::Desc, false) => " ▼",
                })
                .unwrap_or("");
            let is_sorted = active_sort.is_some_and(|s| s.column == spec.col);
            let title = format!("{}{arrow}", spec.label);
            let cell = pad_to_width(&truncate_width(&title, spec.width), spec.width);
            header_spans.push(Span::styled(
                cell,
                if is_sorted { p.accent } else { p.title },
            ));
            rule_parts.push(self.hrule.repeat(spec.width));
        }
        [
            Line::from(header_spans),
            Line::from(Span::styled(rule_parts.concat(), p.border)),
        ]
    }

    pub(crate) fn format_row<'a>(&self, cells: &TrackRowCells<'_>, p: &ThemePalette) -> Line<'a> {
        let sel = if cells.is_sel { ">" } else { " " };
        let heart = if cells.is_liked {
            if cells.ascii_only { "*" } else { "♥" }
        } else {
            " "
        };
        let prefix = format!("{sel} {} {heart} ", cells.marker);
        let mut out = String::with_capacity(prefix.len() + 64);
        out.push_str(&pad_to_width(&prefix, self.prefix_w));
        let sep_str = format!(" {} ", self.sep);
        for (i, spec) in self.cols.iter().enumerate() {
            if i > 0 {
                out.push_str(&sep_str);
            }
            let raw = match spec.col {
                TrackSortColumn::Track => cells.track,
                TrackSortColumn::Album => cells.album,
                TrackSortColumn::Artist => cells.artist,
                TrackSortColumn::Length => cells.length,
            };
            if spec.col == TrackSortColumn::Length {
                let trunc = truncate_width(raw, spec.width);
                let pad = spec.width.saturating_sub(trunc.width());
                out.extend(std::iter::repeat_n(' ', pad));
                out.push_str(&trunc);
            } else {
                let fitted = marquee_text(raw, spec.width, (cells.tick_count, cells.marquee));
                out.push_str(&pad_to_width(&fitted, spec.width));
            }
        }
        let style = if cells.is_sel {
            p.selected
        } else if cells.is_cur {
            p.playing
        } else {
            p.text
        };
        Line::from(Span::styled(out, style))
    }
}
