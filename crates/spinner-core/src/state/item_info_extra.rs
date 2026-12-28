use crate::model::{
    Album, Artist, Episode, PlayableItem, PlaybackState, PlaybackStatus, PlaylistSummary,
    RepeatMode, Show,
};
use crate::state::app_state::AppState;
use crate::state::item_info_fmt::ItemInfo;
use crate::state::views::PlaylistDetail;

pub(crate) fn fmt_dur(ms: u64) -> String {
    let secs = ms / 1000;
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

pub(crate) fn fmt_total_dur(total_ms: u64) -> String {
    let secs = total_ms / 1000;
    let mins = secs / 60;
    let hrs = mins / 60;
    if hrs > 0 {
        format!("{hrs}h {:02}m {:02}s", mins % 60, secs % 60)
    } else {
        format!("{mins}m {:02}s", secs % 60)
    }
}

pub(crate) fn append_live_playback_fields(
    fields: &mut Vec<(&'static str, String)>,
    uri: &str,
    clock: (&PlaybackState, u64),
) {
    let (pb, now_ms) = clock;
    let Some(cur) = pb.item.as_ref() else {
        return;
    };
    if cur.uri() != uri {
        return;
    }
    let status = match pb.status {
        PlaybackStatus::Playing => "Playing",
        PlaybackStatus::Paused => "Paused",
        PlaybackStatus::Buffering => "Buffering",
        PlaybackStatus::Idle => "Idle",
    };
    let pos = pb.effective_position_ms(now_ms);
    let rem = cur.duration_ms().saturating_sub(pos);
    let repeat = match pb.repeat {
        RepeatMode::Off => "Off",
        RepeatMode::Context => "Context",
        RepeatMode::Track => "Track",
    };
    fields.push(("Playback", status.to_string()));
    fields.push((
        "Position",
        format!("{} ({} left)", fmt_dur(pos), fmt_total_dur(rem)),
    ));
    fields.push((
        "Mode",
        format!(
            "Shuffle: {} · Repeat: {repeat}",
            if pb.shuffle { "On" } else { "Off" }
        ),
    ));
    if !pb.device_name.is_empty() {
        fields.push(("Device", pb.device_name.clone()));
    }
    if !pb.restrictions.can_seek() {
        fields.push(("Restrictions", "Seeking disabled".to_string()));
    }
}

pub(crate) fn info_from_episode(e: &Episode, state: &AppState) -> ItemInfo {
    let mut fields = vec![
        ("Show", e.show_name.clone()),
        ("Release Date", e.release_date.clone()),
        ("Duration", fmt_dur(e.duration_ms)),
    ];
    if e.explicit {
        fields.push(("Explicit", "Yes".to_string()));
    }
    if let Some(rp) = &e.resume_point {
        let status = if rp.fully_played {
            "Fully played".to_string()
        } else {
            let rem = e.duration_ms.saturating_sub(rp.resume_position_ms);
            format!(
                "{} ({} left)",
                fmt_dur(rp.resume_position_ms),
                fmt_total_dur(rem)
            )
        };
        fields.push(("Resume Point", status));
    }
    append_live_playback_fields(&mut fields, &e.uri, (&state.playback, state.now_ms));
    if let Some(desc) = e.description.as_deref().filter(|d| !d.trim().is_empty()) {
        fields.push(("Description", desc.to_string()));
    }
    fields.push(("Spotify URL", e.external_url()));
    ItemInfo {
        kind: "Episode",
        title: e.name.clone(),
        fields,
    }
}

pub(crate) fn info_from_playlist(p: &PlaylistSummary, state: &AppState) -> ItemInfo {
    let vis = match p.public {
        Some(true) => "Public",
        Some(false) => "Private",
        None => "Unknown",
    };
    let mut fields = vec![
        ("Owner", p.owner_name.clone()),
        ("Items", p.items_total.to_string()),
        (
            "Collaborative",
            if p.collaborative { "Yes" } else { "No" }.to_string(),
        ),
        ("Visibility", vis.to_string()),
    ];
    if let Some(PlaylistDetail::Loaded(page)) = state.playlist_details.get(&p.id)
        && !page.items.is_empty()
    {
        let total_ms: u64 = page.items.iter().map(PlayableItem::duration_ms).sum();
        fields.push(("Loaded Dur.", fmt_total_dur(total_ms)));
    }
    if let Some(desc) = p.description.as_deref().filter(|d| !d.trim().is_empty()) {
        fields.push(("Description", desc.to_string()));
    }
    fields.push(("Spotify URL", p.external_url()));
    ItemInfo {
        kind: "Playlist",
        title: p.name.clone(),
        fields,
    }
}

pub(crate) fn info_from_artist(a: &Artist, state: &AppState) -> ItemInfo {
    let mut fields = Vec::new();
    if let Some(page) = state.artist_albums.get(&a.id)
        && !page.items.is_empty()
    {
        fields.push(("Releases", format!("{} loaded", page.items.len())));
        if let Some(latest) = page.items.iter().map(Album::year).max()
            && !latest.is_empty()
        {
            fields.push(("Latest Year", latest.to_string()));
        }
    }
    fields.push(("Spotify URL", a.external_url()));
    ItemInfo {
        kind: "Artist",
        title: a.name.clone(),
        fields,
    }
}

pub(crate) fn info_from_album(al: &Album, state: &AppState) -> ItemInfo {
    let mut fields = vec![
        ("Artists", al.artist_display()),
        (
            "Type",
            al.album_group.display_badge(al.total_tracks).to_string(),
        ),
        ("Release Date", al.release_date.clone()),
        ("Tracks", al.total_tracks.to_string()),
    ];
    if let Some(page) = state.album_tracks.get(&al.id)
        && !page.items.is_empty()
    {
        let total_ms: u64 = page.items.iter().map(|t| t.duration_ms).sum();
        fields.push(("Loaded Dur.", fmt_total_dur(total_ms)));
    }
    if let Some(label) = al.label.as_deref().filter(|l| !l.trim().is_empty()) {
        fields.push(("Label", label.to_string()));
    }
    if !al.copyrights.is_empty() {
        let joined = al
            .copyrights
            .iter()
            .map(|c| format!("({}) {}", c.kind, c.text))
            .collect::<Vec<_>>()
            .join("; ");
        fields.push(("Copyrights", joined));
    }
    fields.push(("Spotify URL", al.external_url()));
    ItemInfo {
        kind: "Album",
        title: al.name.clone(),
        fields,
    }
}

pub(crate) fn info_from_show(s: &Show) -> ItemInfo {
    let mut fields = vec![
        ("Publisher", s.publisher.clone()),
        ("Episodes", s.total_episodes.to_string()),
    ];
    if !s.copyrights.is_empty() {
        let joined = s
            .copyrights
            .iter()
            .map(|c| format!("({}) {}", c.kind, c.text))
            .collect::<Vec<_>>()
            .join("; ");
        fields.push(("Copyrights", joined));
    }
    if let Some(desc) = s.description.as_deref().filter(|d| !d.trim().is_empty()) {
        fields.push(("Description", desc.to_string()));
    }
    fields.push(("Spotify URL", s.external_url()));
    ItemInfo {
        kind: "Show",
        title: s.name.clone(),
        fields,
    }
}
