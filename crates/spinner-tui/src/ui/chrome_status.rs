use ratatui::style::Style;
use spinner_core::keybindings::BindableAction;
use spinner_core::state::{AppState, AuthStatus, SoloistStatus};

use crate::ui::theme::ThemePalette;

#[expect(
    clippy::too_many_lines,
    reason = "flat exhaustive AuthStatus badge formatting"
)]
pub(crate) fn auth_badge(state: &AppState, compact: bool, p: &ThemePalette) -> (String, Style) {
    let login_key = state.prefs.keybindings.get(BindableAction::Login).display();
    match &state.auth_status {
        AuthStatus::Checking => (
            if compact { "Auth:.." } else { "Auth: ..." }.to_string(),
            p.muted,
        ),
        AuthStatus::LoggedOut => (
            if compact {
                format!("Sign in[{login_key}]")
            } else {
                format!("Signed out [{login_key}]")
            },
            p.warning,
        ),
        AuthStatus::LoggingIn => (
            if compact {
                "Login..."
            } else {
                "Browser login..."
            }
            .to_string(),
            p.accent,
        ),
        AuthStatus::Authenticated { .. } => {
            let user_lbl = state
                .current_user
                .as_ref()
                .and_then(|u| {
                    u.display_name
                        .as_deref()
                        .filter(|n| !n.trim().is_empty())
                        .or((!u.id.is_empty()).then_some(u.id.as_str()))
                })
                .unwrap_or("Spotify");
            (user_lbl.to_string(), p.accent)
        }
        AuthStatus::Expired => (
            if compact {
                format!("Exp[{login_key}]")
            } else {
                format!("Login expired [{login_key}]")
            },
            p.error,
        ),
    }
}

pub(crate) fn device_badge(state: &AppState, compact: bool, p: &ThemePalette) -> (String, Style) {
    match &state.soloist_status {
        SoloistStatus::NotPaired => (
            if compact {
                "Unpaired"
            } else {
                "Soloist: unpaired"
            }
            .to_string(),
            p.error,
        ),
        SoloistStatus::Expired(_) => (
            if compact {
                "Sol:exp"
            } else {
                "Soloist: expired"
            }
            .to_string(),
            p.error,
        ),
        SoloistStatus::Error(_) => (
            if compact { "Sol:err" } else { "Soloist: error" }.to_string(),
            p.error,
        ),
        SoloistStatus::Starting | SoloistStatus::Connected { .. } => {
            healthy_device_badge(state, compact, p)
        }
    }
}

fn healthy_device_badge(state: &AppState, compact: bool, p: &ThemePalette) -> (String, Style) {
    let icon = if state.prefs.ascii_only { ">" } else { "♪" };
    if let Some(dev) = state.active_device_label() {
        let is_active = state.playback.is_active || state.active_connect_device.is_some();
        let style = if is_active { p.playing } else { p.muted };
        return (format!("{icon} {dev}"), style);
    }
    if matches!(state.soloist_status, SoloistStatus::Starting) {
        (
            if compact {
                "Dev:.."
            } else {
                "Device: starting..."
            }
            .to_string(),
            p.muted,
        )
    } else {
        (
            if compact {
                "No dev"
            } else {
                "No active device"
            }
            .to_string(),
            p.muted,
        )
    }
}
