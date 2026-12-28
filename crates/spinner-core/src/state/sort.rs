use std::cmp::Ordering;

use crate::model::{PlayableItem, Track};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrackSortColumn {
    Track,
    Album,
    Artist,
    Length,
}

impl TrackSortColumn {
    pub fn default_direction(self) -> SortDirection {
        match self {
            Self::Track | Self::Album | Self::Artist => SortDirection::Asc,
            Self::Length => SortDirection::Desc,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDirection {
    Asc,
    Desc,
}

impl SortDirection {
    pub fn flip(self) -> Self {
        match self {
            Self::Asc => Self::Desc,
            Self::Desc => Self::Asc,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableSort {
    pub column: TrackSortColumn,
    pub direction: SortDirection,
}

impl TableSort {
    pub fn toggle_column(current: Option<Self>, column: TrackSortColumn) -> Self {
        match current {
            Some(existing) if existing.column == column => Self {
                column,
                direction: existing.direction.flip(),
            },
            _ => Self {
                column,
                direction: column.default_direction(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SortScope {
    Liked,
    Playlist(String),
    Album(String),
    SearchTracks,
    SearchDrill,
}

pub fn sort_tracks<'a>(items: &'a [Track], sort: Option<TableSort>) -> Vec<&'a Track> {
    let mut out: Vec<(usize, &'a Track)> = items.iter().enumerate().collect();
    if let Some(s) = sort {
        out.sort_by(|(ia, a), (ib, b)| {
            let ord = cmp_track(a, b, s.column);
            let dir = if s.direction == SortDirection::Desc {
                ord.reverse()
            } else {
                ord
            };
            dir.then_with(|| ia.cmp(ib))
        });
    }
    out.into_iter().map(|(_, t)| t).collect()
}

pub fn sort_playables<'a>(
    items: &'a [PlayableItem],
    sort: Option<TableSort>,
) -> Vec<&'a PlayableItem> {
    let mut out: Vec<(usize, &'a PlayableItem)> = items.iter().enumerate().collect();
    if let Some(s) = sort {
        out.sort_by(|(ia, a), (ib, b)| {
            let ord = cmp_playable(a, b, s.column);
            let dir = if s.direction == SortDirection::Desc {
                ord.reverse()
            } else {
                ord
            };
            dir.then_with(|| ia.cmp(ib))
        });
    }
    out.into_iter().map(|(_, t)| t).collect()
}

fn cmp_track(a: &Track, b: &Track, col: TrackSortColumn) -> Ordering {
    match col {
        TrackSortColumn::Track => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        TrackSortColumn::Album => a
            .album
            .name
            .to_lowercase()
            .cmp(&b.album.name.to_lowercase()),
        TrackSortColumn::Artist => a
            .artist_display()
            .to_lowercase()
            .cmp(&b.artist_display().to_lowercase()),
        TrackSortColumn::Length => a.duration_ms.cmp(&b.duration_ms),
    }
}

fn cmp_playable(a: &PlayableItem, b: &PlayableItem, col: TrackSortColumn) -> Ordering {
    match col {
        TrackSortColumn::Track => a.name().to_lowercase().cmp(&b.name().to_lowercase()),
        TrackSortColumn::Album => a
            .album_or_show_name()
            .to_lowercase()
            .cmp(&b.album_or_show_name().to_lowercase()),
        TrackSortColumn::Artist => a
            .subtitle()
            .to_lowercase()
            .cmp(&b.subtitle().to_lowercase()),
        TrackSortColumn::Length => a.duration_ms().cmp(&b.duration_ms()),
    }
}
