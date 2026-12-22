use spinner_core::model::{
    Album, AlbumGroup, AlbumRef, Artist, ArtistRef, BestMatch, CopyrightNotice, Episode,
    PlayableItem, PlaylistSummary, ResumePoint, Show, Track,
};

use crate::spotify::dto::{
    RawAlbumFull, RawArtist, RawCopyright, RawEpisode, RawPlaylist, RawShow, RawTrack,
};

pub fn parse_playable_value(val: serde_json::Value) -> Option<PlayableItem> {
    if val.is_null() {
        return None;
    }
    let ty = val.get("type").and_then(|t| t.as_str()).unwrap_or("track");
    if ty == "episode" {
        let ep: RawEpisode = serde_json::from_value(val).ok()?;
        if ep.uri.is_empty() && ep.name.is_empty() {
            return None;
        }
        Some(PlayableItem::Episode(ep.into()))
    } else {
        let tr: RawTrack = serde_json::from_value(val).ok()?;
        if tr.uri.is_empty() && tr.name.is_empty() {
            return None;
        }
        Some(PlayableItem::Track(tr.into()))
    }
}

pub fn parse_best_match(val: serde_json::Value) -> Option<BestMatch> {
    let ty = val.get("type")?.as_str()?;
    match ty {
        "track" => serde_json::from_value::<RawTrack>(val)
            .ok()
            .map(|t| BestMatch::Track(t.into())),
        "artist" => serde_json::from_value::<RawArtist>(val)
            .ok()
            .map(|a| BestMatch::Artist(a.into())),
        "album" => serde_json::from_value::<RawAlbumFull>(val)
            .ok()
            .map(|a| BestMatch::Album(a.into())),
        "playlist" => serde_json::from_value::<RawPlaylist>(val)
            .ok()
            .map(|p| BestMatch::Playlist(p.into())),
        "show" => serde_json::from_value::<RawShow>(val)
            .ok()
            .map(|s| BestMatch::Show(s.into())),
        "episode" => serde_json::from_value::<RawEpisode>(val)
            .ok()
            .map(|e| BestMatch::Episode(e.into())),
        _ => None,
    }
}

fn map_copyrights(raw: Vec<RawCopyright>) -> Vec<CopyrightNotice> {
    raw.into_iter()
        .map(|c| CopyrightNotice {
            kind: c.kind,
            text: c.text,
        })
        .collect()
}

impl From<RawTrack> for Track {
    fn from(r: RawTrack) -> Self {
        Self {
            id: r.id,
            uri: r.uri,
            name: r.name,
            artists: r
                .artists
                .into_iter()
                .map(|a| ArtistRef {
                    id: a.id,
                    name: a.name,
                    uri: a.uri,
                })
                .collect(),
            album: AlbumRef {
                id: r.album.id,
                name: r.album.name,
                uri: r.album.uri,
            },
            duration_ms: r.duration_ms,
            explicit: r.explicit,
            external_url: r.external_urls.spotify,
        }
    }
}

impl From<RawArtist> for Artist {
    fn from(a: RawArtist) -> Self {
        Self {
            id: a.id,
            uri: a.uri,
            name: a.name,
            external_url: a.external_urls.spotify,
        }
    }
}

impl From<RawAlbumFull> for Album {
    fn from(a: RawAlbumFull) -> Self {
        let group = a
            .album_group
            .as_deref()
            .or(a.album_type.as_deref())
            .map(AlbumGroup::from_api_str)
            .unwrap_or(AlbumGroup::Album);
        Self {
            id: a.id,
            uri: a.uri,
            name: a.name,
            artists: a
                .artists
                .into_iter()
                .map(|r| ArtistRef {
                    id: r.id,
                    name: r.name,
                    uri: r.uri,
                })
                .collect(),
            release_date: a.release_date,
            total_tracks: a.total_tracks,
            album_group: group,
            label: a.label,
            copyrights: map_copyrights(a.copyrights),
            external_url: a.external_urls.spotify,
        }
    }
}

impl From<RawPlaylist> for PlaylistSummary {
    fn from(p: RawPlaylist) -> Self {
        let owner_name = p
            .owner
            .display_name
            .filter(|s| !s.is_empty())
            .unwrap_or(p.owner.id);
        Self {
            id: p.id,
            uri: p.uri,
            name: p.name,
            owner_name,
            items_total: p.items.total,
            collaborative: p.collaborative,
            public: p.public,
            description: p.description,
            external_url: p.external_urls.spotify,
        }
    }
}

impl From<RawShow> for Show {
    fn from(s: RawShow) -> Self {
        Self {
            id: s.id,
            uri: s.uri,
            name: s.name,
            publisher: s.publisher,
            total_episodes: s.total_episodes,
            description: s.description,
            copyrights: map_copyrights(s.copyrights),
            external_url: s.external_urls.spotify,
        }
    }
}

impl From<RawEpisode> for Episode {
    fn from(e: RawEpisode) -> Self {
        let (show_id, show_name) = match e.show {
            Some(s) => (s.id, s.name),
            None => (e.show_id, String::new()),
        };
        Self {
            id: e.id,
            uri: e.uri,
            name: e.name,
            show_id,
            show_name,
            duration_ms: e.duration_ms,
            release_date: e.release_date,
            resume_point: e.resume_point.map(|rp| ResumePoint {
                fully_played: rp.fully_played,
                resume_position_ms: rp.resume_position_ms,
            }),
            explicit: e.explicit,
            description: e.description,
            external_url: e.external_urls.spotify,
        }
    }
}
