use spinner_core::model::{AlbumRef, ArtistRef, Episode, PlayableItem, Track};

use crate::soloist::protocol_types::{
    SoloistDecorations, SoloistEntityItem, SoloistEntityRef, SoloistIdentity, SoloistNamedRef,
};

impl SoloistEntityItem {
    #[expect(clippy::too_many_lines, reason = "straight-line entity mapping")]
    pub fn into_playable_item(self) -> Option<PlayableItem> {
        if self.uri.is_empty() {
            return None;
        }
        let is_episode = self.uri.starts_with("spotify:episode:")
            || self
                .entity_type
                .as_deref()
                .is_some_and(|t| t.eq_ignore_ascii_case("episode"));
        let id = self.uri.split(':').next_back().unwrap_or("").to_string();
        let dec = self.decorations.unwrap_or_default();
        let ident = dec.identity.clone().unwrap_or_default();
        let playback_meta = dec.playback.clone().unwrap_or_default();
        let name = ident
            .name
            .clone()
            .or_else(|| ident.title.clone())
            .or(self.name)
            .or(self.title)
            .unwrap_or_default();
        let duration_ms = playback_meta
            .duration_ms
            .or(ident.duration_ms)
            .or(self.duration_ms)
            .unwrap_or(0);
        let explicit = ident.explicit || self.explicit;
        if is_episode {
            let (show_id, show_name) = extract_parent_id_name(&dec);
            return Some(PlayableItem::Episode(Episode {
                id,
                uri: self.uri,
                name,
                show_id,
                show_name,
                duration_ms,
                release_date: String::new(),
                resume_point: None,
                explicit,
                description: None,
                external_url: None,
            }));
        }
        Some(PlayableItem::Track(Track {
            id,
            uri: self.uri,
            name,
            artists: extract_artists(&dec, &ident, self.artists),
            album: extract_album(&dec, ident.album),
            duration_ms,
            explicit,
            external_url: None,
        }))
    }
}

fn entity_identity_name(ent: &SoloistEntityRef) -> String {
    let Some(dec) = ent.decorations.as_ref() else {
        return String::new();
    };
    dec.identity
        .as_ref()
        .and_then(|ident| ident.name.clone())
        .unwrap_or_default()
}

fn extract_parent_id_name(dec: &SoloistDecorations) -> (String, String) {
    dec.parent
        .as_ref()
        .and_then(|w| w.entity.as_ref())
        .map(|ent| {
            let name = entity_identity_name(ent);
            let id = ent.uri.split(':').next_back().unwrap_or("").to_string();
            (id, name)
        })
        .unwrap_or_default()
}

fn extract_artists(
    dec: &SoloistDecorations,
    ident: &SoloistIdentity,
    fallback: Vec<SoloistNamedRef>,
) -> Vec<ArtistRef> {
    if !dec.creators.is_empty() {
        return dec
            .creators
            .iter()
            .filter_map(|w| w.entity.as_ref())
            .filter_map(|ent| {
                let name = entity_identity_name(ent);
                (!name.is_empty()).then(|| ArtistRef {
                    id: ent.uri.split(':').next_back().unwrap_or("").to_string(),
                    name,
                    uri: ent.uri.clone(),
                })
            })
            .collect();
    }
    let raw = if !ident.artists.is_empty() {
        ident.artists.clone()
    } else if !dec.artists.is_empty() {
        dec.artists.clone()
    } else {
        fallback
    };
    raw.into_iter()
        .filter(|a| !a.name.is_empty())
        .map(|a| ArtistRef {
            id: a.uri.split(':').next_back().unwrap_or("").to_string(),
            name: a.name,
            uri: a.uri,
        })
        .collect()
}

fn extract_album(dec: &SoloistDecorations, ident_album: Option<SoloistNamedRef>) -> AlbumRef {
    if let Some(ent) = dec.parent.as_ref().and_then(|w| w.entity.as_ref()) {
        let name = entity_identity_name(ent);
        return AlbumRef {
            id: ent.uri.split(':').next_back().unwrap_or("").to_string(),
            name,
            uri: ent.uri.clone(),
        };
    }
    if let Some(a) = ident_album {
        return AlbumRef {
            id: a.uri.split(':').next_back().unwrap_or("").to_string(),
            name: a.name,
            uri: a.uri,
        };
    }
    AlbumRef {
        id: String::new(),
        name: String::new(),
        uri: String::new(),
    }
}
