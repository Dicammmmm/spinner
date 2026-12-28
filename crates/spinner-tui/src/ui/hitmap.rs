use ratatui::layout::{Position, Rect};
use spinner_core::state::TrackSortColumn;

#[derive(Debug, Clone, Copy, Default)]
pub struct PaneHit {
    pub pane_index: usize,
    pub outer: Rect,
    pub inner: Rect,
    pub header_rows: u16,
    pub rendered_scroll: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct ColumnHeaderHit {
    pub pane_index: usize,
    pub column: TrackSortColumn,
    pub rect: Rect,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct QueuePaneHit {
    pub outer: Rect,
    pub inner: Rect,
    pub rendered_scroll: usize,
    pub row_height: u16,
}

#[derive(Debug, Clone)]
pub struct HeaderActionHit {
    pub rect: Rect,
    pub context_uri: String,
    pub name: String,
    pub kind: &'static str,
    pub shuffle: bool,
}

#[derive(Debug, Clone, Default)]
pub struct HitMap {
    pub search_bar: Rect,
    pub tabs: [Rect; 5],
    pub panes: Vec<PaneHit>,
    pub queue_pane: Option<QueuePaneHit>,
    pub header_actions: Vec<HeaderActionHit>,
    pub column_headers: Vec<ColumnHeaderHit>,
    pub btn_shuffle: Rect,
    pub btn_prev: Rect,
    pub btn_seek_back_15: Rect,
    pub btn_play_pause: Rect,
    pub btn_seek_fwd_15: Rect,
    pub btn_next: Rect,
    pub btn_repeat: Rect,
    pub btn_like: Rect,
    pub btn_help: Rect,
    pub progress_bar: Rect,
    pub volume_bar: Rect,
    pub open_spotify: Rect,
    pub modal: Rect,
    pub playlist_modal_rows: Vec<(usize, Rect)>,
}

impl HitMap {
    pub fn pane_at(&self, col: u16, row: u16) -> Option<&PaneHit> {
        let pos = Position::new(col, row);
        self.panes.iter().find(|p| p.outer.contains(pos))
    }

    pub fn header_action_at(&self, col: u16, row: u16) -> Option<&HeaderActionHit> {
        let pos = Position::new(col, row);
        self.header_actions.iter().find(|h| h.rect.contains(pos))
    }

    pub fn queue_row_at(&self, col: u16, row: u16) -> Option<usize> {
        let q = self.queue_pane?;
        let pos = Position::new(col, row);
        if !q.inner.contains(pos) || q.row_height == 0 {
            return None;
        }
        let rel = row.saturating_sub(q.inner.y);
        let idx = usize::from(rel / q.row_height);
        Some(q.rendered_scroll.saturating_add(idx))
    }

    pub fn playlist_modal_row_at(&self, col: u16, row: u16) -> Option<usize> {
        let pos = Position::new(col, row);
        self.playlist_modal_rows
            .iter()
            .find(|(_, r)| r.contains(pos))
            .map(|(idx, _)| *idx)
    }

    pub fn column_header_at(&self, col: u16, row: u16) -> Option<(usize, TrackSortColumn)> {
        let pos = Position::new(col, row);
        self.column_headers
            .iter()
            .find(|h| h.rect.contains(pos))
            .map(|h| (h.pane_index, h.column))
    }

    pub fn pane_row_at(&self, pos: (u16, u16), _scrolls: &[usize; 3]) -> Option<(usize, usize)> {
        let (col, row) = pos;
        let pos = Position::new(col, row);
        for pane in &self.panes {
            if pane.inner.contains(pos) {
                let rel_row = row.saturating_sub(pane.inner.y);
                if rel_row < pane.header_rows {
                    return None;
                }
                let offset = usize::from(rel_row - pane.header_rows);
                return Some((pane.pane_index, pane.rendered_scroll.saturating_add(offset)));
            }
        }
        None
    }

    pub fn ratio_on_bar(bar: Rect, col: u16) -> f64 {
        if bar.width == 0 {
            return 0.0;
        }
        let num = f64::from(col.saturating_sub(bar.x));
        let den = f64::from(bar.width.max(1));
        (num / den).clamp(0.0, 1.0)
    }

    pub fn seek_ms_at(&self, pos: (u16, u16), duration_ms: u64) -> Option<u64> {
        let (col, row) = pos;
        if self.progress_bar.contains(Position::new(col, row)) && duration_ms > 0 {
            let ratio = Self::ratio_on_bar(self.progress_bar, col);
            let scaled = (ratio * format!("{duration_ms}").parse::<f64>().unwrap_or(0.0)).round();
            let bounded = scaled.clamp(0.0, format!("{duration_ms}").parse::<f64>().unwrap_or(0.0));
            format!("{bounded:.0}").parse::<u64>().ok()
        } else {
            None
        }
    }

    pub fn volume_at(&self, col: u16, row: u16) -> Option<u8> {
        if self.volume_bar.contains(Position::new(col, row)) {
            let ratio = Self::ratio_on_bar(self.volume_bar, col);
            let scaled = (ratio * 100.0).round().clamp(0.0, 100.0);
            format!("{scaled:.0}").parse::<u8>().ok()
        } else {
            None
        }
    }
}
