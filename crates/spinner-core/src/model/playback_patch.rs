use crate::model::{PlayableItem, PlaybackState, PlaybackStatus, RepeatMode};

#[derive(Debug, Clone, PartialEq)]
pub enum PlaybackPatch {
    FullSnapshot(Box<PlaybackState>),
    StatusChanged(PlaybackStatus),
    TrackChanged(Option<PlayableItem>),
    ContextChanged(Option<String>),
    PositionSync {
        position_ms: u64,
        anchor_unix_ms: Option<u64>,
        speed: f64,
    },
    VolumeChanged(u8),
    OptionsChanged {
        shuffle: bool,
        repeat: RepeatMode,
        playback_speed: Option<f64>,
    },
    DeviceChanged {
        is_active: bool,
        device_name: Option<String>,
    },
}

const MAX_ELAPSED_MS: u64 = 86_400_000;
const MAX_ELAPSED_MS_U32: u32 = 86_400_000;
const SPEED_UNIT_EPSILON: f64 = 1e-6;
const MAX_VOLUME_PERCENT: u8 = 100;

fn effective_speed(speed: f64) -> f64 {
    if speed > 0.0 && speed.is_finite() {
        speed
    } else {
        1.0
    }
}

/// Convert a finite non-negative integer-valued `f64` to `u64` without a fallible `as` cast.
fn finite_nonneg_f64_to_u64(value: f64) -> u64 {
    if !value.is_finite() || value < 1.0 {
        return 0;
    }
    let bits = value.to_bits();
    let exp_raw = (bits >> 52) & 0x7ff;
    let mantissa = (bits & ((1u64 << 52) - 1)) | (1u64 << 52);
    let Some(exp) = exp_raw.checked_sub(1023) else {
        return 0;
    };
    if exp >= 64 {
        return u64::MAX;
    }
    if exp >= 52 {
        let shift = u32::try_from(exp - 52).unwrap_or(63);
        mantissa.checked_shl(shift).unwrap_or(u64::MAX)
    } else {
        mantissa >> (52 - exp)
    }
}

pub fn scale_elapsed_ms(elapsed_ms: u64, speed: f64) -> u64 {
    let eff = effective_speed(speed);
    if (eff - 1.0).abs() < SPEED_UNIT_EPSILON {
        return elapsed_ms;
    }
    let whole = u32::try_from(elapsed_ms.min(MAX_ELAPSED_MS)).unwrap_or(MAX_ELAPSED_MS_U32);
    let max_f64 = f64::from(MAX_ELAPSED_MS_U32);
    let scaled = (f64::from(whole) * eff).round().clamp(0.0, max_f64);
    finite_nonneg_f64_to_u64(scaled)
}

impl PlaybackState {
    pub fn effective_position_ms(&self, now_unix_ms: u64) -> u64 {
        let base = if self.status == PlaybackStatus::Playing
            && let Some(anchor) = self.position_anchor_unix_ms
        {
            let elapsed = now_unix_ms.saturating_sub(anchor);
            self.position_ms
                .saturating_add(scale_elapsed_ms(elapsed, self.speed))
        } else {
            self.position_ms
        };
        let max_dur = self.duration_ms();
        if max_dur > 0 { base.min(max_dur) } else { base }
    }

    pub fn reanchor_at(&mut self, position_ms: u64, now_unix_ms: u64) {
        self.position_ms = position_ms;
        self.position_anchor_unix_ms = Some(now_unix_ms);
    }

    pub fn apply_patch(&mut self, patch: &PlaybackPatch, now_unix_ms: u64) {
        match patch {
            PlaybackPatch::FullSnapshot(snapshot) => {
                self.apply_full_snapshot(snapshot, now_unix_ms)
            }
            PlaybackPatch::StatusChanged(status) => self.apply_status_changed(*status, now_unix_ms),
            PlaybackPatch::TrackChanged(item) => {
                self.item = item.clone();
                self.reanchor_at(0, now_unix_ms);
            }
            PlaybackPatch::ContextChanged(uri) => self.context_uri = uri.clone(),
            PlaybackPatch::PositionSync {
                position_ms,
                anchor_unix_ms,
                speed,
            } => self.apply_position_sync((*position_ms, *anchor_unix_ms, *speed), now_unix_ms),
            PlaybackPatch::VolumeChanged(vol) => {
                self.volume_percent = (*vol).min(MAX_VOLUME_PERCENT)
            }
            PlaybackPatch::OptionsChanged {
                shuffle,
                repeat,
                playback_speed,
            } => self.apply_options_changed((*shuffle, *repeat, *playback_speed), now_unix_ms),
            PlaybackPatch::DeviceChanged {
                is_active,
                device_name,
            } => self.apply_device_changed(*is_active, device_name.as_deref()),
        }
    }

    fn apply_full_snapshot(&mut self, snapshot: &PlaybackState, now_unix_ms: u64) {
        let mut next = snapshot.clone();
        if next.position_anchor_unix_ms.is_none() {
            next.position_anchor_unix_ms = Some(now_unix_ms);
        }
        if next.status == PlaybackStatus::Playing && (next.speed <= 0.0 || !next.speed.is_finite())
        {
            next.speed = 1.0;
        }
        *self = next;
    }

    fn apply_status_changed(&mut self, status: PlaybackStatus, now_unix_ms: u64) {
        let live_pos = self.effective_position_ms(now_unix_ms);
        if self.status != status {
            self.reanchor_at(live_pos, now_unix_ms);
        }
        self.status = status;
        if status == PlaybackStatus::Playing && self.speed <= 0.0 {
            self.speed = 1.0;
        }
    }

    fn apply_position_sync(&mut self, sync: (u64, Option<u64>, f64), now_unix_ms: u64) {
        let (position_ms, anchor_unix_ms, speed) = sync;
        self.position_ms = position_ms;
        self.position_anchor_unix_ms = anchor_unix_ms.or(Some(now_unix_ms));
        if speed > 0.0 && speed.is_finite() {
            self.speed = speed;
        } else if self.status == PlaybackStatus::Playing {
            self.speed = 1.0;
        } else {
            // Preserve existing speed when paused/idle and incoming speed is invalid.
        }
    }

    fn apply_options_changed(&mut self, opts: (bool, RepeatMode, Option<f64>), now_unix_ms: u64) {
        let (shuffle, repeat, playback_speed) = opts;
        self.shuffle = shuffle;
        self.repeat = repeat;
        if let Some(spd) = playback_speed
            && spd > 0.0
            && spd.is_finite()
        {
            let live_pos = self.effective_position_ms(now_unix_ms);
            self.reanchor_at(live_pos, now_unix_ms);
            self.speed = spd;
        }
    }

    fn apply_device_changed(&mut self, is_active: bool, device_name: Option<&str>) {
        self.is_active = is_active;
        if let Some(name) = device_name
            && !name.is_empty()
        {
            self.device_name = name.to_string();
        }
    }
}
