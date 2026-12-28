use spinner_core::model::{PlaybackStatus, RepeatMode};
use tokio::sync::mpsc;
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Media::{
    AutoRepeatModeChangeRequestedEventArgs, MediaPlaybackAutoRepeatMode, MediaPlaybackStatus,
    MediaPlaybackType, PlaybackPositionChangeRequestedEventArgs,
    ShuffleEnabledChangeRequestedEventArgs, SystemMediaTransportControls,
    SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
    SystemMediaTransportControlsTimelineProperties,
};
use windows::core::HSTRING;

use crate::media_controls::{
    MediaControlEvent, MediaControlSnapshot, ms_to_timespan_ticks, timespan_ticks_to_ms,
};

pub(crate) type HandlerTokens = (
    windows::core::Result<i64>,
    windows::core::Result<i64>,
    windows::core::Result<i64>,
    windows::core::Result<i64>,
);

pub(crate) fn apply_snapshot(smtc: &SystemMediaTransportControls, snap: &MediaControlSnapshot) {
    let status = match snap.status {
        PlaybackStatus::Playing => MediaPlaybackStatus::Playing,
        PlaybackStatus::Paused => MediaPlaybackStatus::Paused,
        PlaybackStatus::Buffering => MediaPlaybackStatus::Changing,
        PlaybackStatus::Idle => MediaPlaybackStatus::Stopped,
    };
    let repeat = match snap.repeat {
        RepeatMode::Off => MediaPlaybackAutoRepeatMode::None,
        RepeatMode::Context => MediaPlaybackAutoRepeatMode::List,
        RepeatMode::Track => MediaPlaybackAutoRepeatMode::Track,
    };
    // Best-effort SMTC property pushes; OS may ignore updates while inactive.
    let _ = smtc.SetPlaybackStatus(status);
    // Sync shuffle state to SMTC overlay.
    let _ = smtc.SetShuffleEnabled(snap.shuffle);
    // Sync repeat mode to SMTC overlay.
    let _ = smtc.SetAutoRepeatMode(repeat);
    // Reflect current Spotify playback restrictions in SMTC buttons.
    let _ = smtc.SetIsPauseEnabled(snap.restrictions.can_pause());
    // Reflect skip-next restriction in SMTC buttons.
    let _ = smtc.SetIsNextEnabled(snap.restrictions.can_skip_next());
    // Reflect skip-previous restriction in SMTC buttons.
    let _ = smtc.SetIsPreviousEnabled(snap.restrictions.can_skip_prev());
    update_display_and_timeline(smtc, snap);
}

fn update_display_and_timeline(smtc: &SystemMediaTransportControls, snap: &MediaControlSnapshot) {
    if let Ok(updater) = smtc.DisplayUpdater() {
        // Best-effort metadata update for OS media overlay.
        let _ = updater.SetType(MediaPlaybackType::Music);
        if let Ok(props) = updater.MusicProperties() {
            // Optional title text for SMTC overlay.
            let _ = props.SetTitle(&HSTRING::from(snap.title.as_str()));
            // Optional artist text for SMTC overlay.
            let _ = props.SetArtist(&HSTRING::from(snap.artist.as_str()));
            // Optional album text for SMTC overlay.
            let _ = props.SetAlbumTitle(&HSTRING::from(snap.album.as_str()));
        }
        // Commit metadata to SMTC overlay.
        let _ = updater.Update();
    }
    if let Ok(timeline) = SystemMediaTransportControlsTimelineProperties::new() {
        let dur_ticks = ms_to_timespan_ticks(snap.duration_ms);
        let pos_ticks =
            ms_to_timespan_ticks(snap.position_ms.min(snap.duration_ms.max(snap.position_ms)));
        // Best-effort timeline bounds update for SMTC scrubber.
        let _ = timeline.SetStartTime(TimeSpan { Duration: 0 });
        // Best-effort minimum seek time update.
        let _ = timeline.SetMinSeekTime(TimeSpan { Duration: 0 });
        // Best-effort end time update.
        let _ = timeline.SetEndTime(TimeSpan {
            Duration: dur_ticks,
        });
        // Best-effort maximum seek time update.
        let _ = timeline.SetMaxSeekTime(TimeSpan {
            Duration: dur_ticks,
        });
        // Best-effort position update.
        let _ = timeline.SetPosition(TimeSpan {
            Duration: pos_ticks,
        });
        // Commit timeline properties to SMTC.
        let _ = smtc.UpdateTimelineProperties(&timeline);
    }
}

pub(crate) fn enable_smtc_controls(smtc: &SystemMediaTransportControls) {
    // Enable SMTC control surface; individual buttons are updated per snapshot.
    let _ = smtc.SetIsEnabled(true);
    // Play button stays enabled so user can resume.
    let _ = smtc.SetIsPlayEnabled(true);
    // Pause button defaults enabled until first snapshot syncs restrictions.
    let _ = smtc.SetIsPauseEnabled(true);
    // Stop button stays enabled.
    let _ = smtc.SetIsStopEnabled(true);
    // Next button defaults enabled until first snapshot syncs restrictions.
    let _ = smtc.SetIsNextEnabled(true);
    // Previous button defaults enabled until first snapshot syncs restrictions.
    let _ = smtc.SetIsPreviousEnabled(true);
}

pub(crate) fn register_smtc_handlers(
    smtc: &SystemMediaTransportControls,
    tx: mpsc::Sender<MediaControlEvent>,
) -> HandlerTokens {
    let btn = register_button_handler(smtc, tx.clone());
    let seek = register_seek_handler(smtc, tx.clone());
    let shuf = register_shuffle_handler(smtc, tx.clone());
    let rep = register_repeat_handler(smtc, tx);
    (btn, seek, shuf, rep)
}

fn register_button_handler(
    smtc: &SystemMediaTransportControls,
    tx: mpsc::Sender<MediaControlEvent>,
) -> windows::core::Result<i64> {
    smtc.ButtonPressed(&TypedEventHandler::<
        SystemMediaTransportControls,
        SystemMediaTransportControlsButtonPressedEventArgs,
    >::new(move |_, args| {
        if let Some(a) = args.as_ref()
            && let Ok(b) = a.Button()
        {
            let ev = match b {
                SystemMediaTransportControlsButton::Play => Some(MediaControlEvent::Play),
                SystemMediaTransportControlsButton::Pause => Some(MediaControlEvent::Pause),
                SystemMediaTransportControlsButton::Stop => Some(MediaControlEvent::Stop),
                SystemMediaTransportControlsButton::Next => Some(MediaControlEvent::Next),
                SystemMediaTransportControlsButton::Previous => Some(MediaControlEvent::Previous),
                // Ignore unsupported SMTC buttons (e.g. FastForward/Rewind/Record).
                _ => None,
            };
            if let Some(e) = ev {
                // Drop oldest press when bounded channel is full/closed to avoid blocking WinRT.
                let _ = tx.try_send(e);
            }
        }
        Ok(())
    }))
}

fn register_seek_handler(
    smtc: &SystemMediaTransportControls,
    tx: mpsc::Sender<MediaControlEvent>,
) -> windows::core::Result<i64> {
    smtc.PlaybackPositionChangeRequested(&TypedEventHandler::<
        SystemMediaTransportControls,
        PlaybackPositionChangeRequestedEventArgs,
    >::new(move |_, args| {
        if let Some(a) = args.as_ref()
            && let Ok(ts) = a.RequestedPlaybackPosition()
        {
            // Non-blocking send on WinRT callback thread.
            let _ = tx.try_send(MediaControlEvent::Seek(timespan_ticks_to_ms(ts.Duration)));
        }
        Ok(())
    }))
}

fn register_shuffle_handler(
    smtc: &SystemMediaTransportControls,
    tx: mpsc::Sender<MediaControlEvent>,
) -> windows::core::Result<i64> {
    smtc.ShuffleEnabledChangeRequested(&TypedEventHandler::<
        SystemMediaTransportControls,
        ShuffleEnabledChangeRequestedEventArgs,
    >::new(move |_, args| {
        if let Some(a) = args.as_ref()
            && let Ok(enabled) = a.RequestedShuffleEnabled()
        {
            // Non-blocking send on WinRT callback thread.
            let _ = tx.try_send(MediaControlEvent::SetShuffle(enabled));
        }
        Ok(())
    }))
}

fn register_repeat_handler(
    smtc: &SystemMediaTransportControls,
    tx: mpsc::Sender<MediaControlEvent>,
) -> windows::core::Result<i64> {
    smtc.AutoRepeatModeChangeRequested(&TypedEventHandler::<
        SystemMediaTransportControls,
        AutoRepeatModeChangeRequestedEventArgs,
    >::new(move |_, args| {
        if let Some(a) = args.as_ref()
            && let Ok(mode) = a.RequestedAutoRepeatMode()
        {
            let mapped = match mode {
                MediaPlaybackAutoRepeatMode::Track => RepeatMode::Track,
                MediaPlaybackAutoRepeatMode::List => RepeatMode::Context,
                // Map None and any future WinRT repeat modes to Off.
                _ => RepeatMode::Off,
            };
            // Non-blocking send on WinRT callback thread.
            let _ = tx.try_send(MediaControlEvent::SetRepeat(mapped));
        }
        Ok(())
    }))
}

pub(crate) fn unregister_smtc_handlers(smtc: &SystemMediaTransportControls, tokens: HandlerTokens) {
    if let Ok(tok) = tokens.0 {
        // Best-effort unregister on thread teardown.
        let _ = smtc.RemoveButtonPressed(tok);
    }
    if let Ok(tok) = tokens.1 {
        // Best-effort unregister on thread teardown.
        let _ = smtc.RemovePlaybackPositionChangeRequested(tok);
    }
    if let Ok(tok) = tokens.2 {
        // Best-effort unregister on thread teardown.
        let _ = smtc.RemoveShuffleEnabledChangeRequested(tok);
    }
    if let Ok(tok) = tokens.3 {
        // Best-effort unregister on thread teardown.
        let _ = smtc.RemoveAutoRepeatModeChangeRequested(tok);
    }
}
