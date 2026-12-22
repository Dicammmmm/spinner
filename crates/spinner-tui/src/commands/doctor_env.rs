use std::io::IsTerminal;

use spinner_core::state::ThemeKind;

use crate::commands::doctor_checks::{CheckResult, CheckStatus};
use crate::soloist::discovery::read_live_ws_url;
use crate::soloist::version::{
    EXPIRY_WARN_DAYS_REMAINING, SOLOIST_DOWNLOADS_URL, probe_version, resolve_soloist_binary,
};
use crate::store::config::AppConfig;
use crate::ui::theme::is_no_color_env;

pub async fn check_soloist(config: &AppConfig) -> CheckResult {
    let Some(bin) = resolve_soloist_binary(config.playback.soloist_path.as_deref()) else {
        return CheckResult::new(
            "7. Soloist Engine",
            CheckStatus::Fail,
            "soloist binary not found.",
        )
        .with_hint(Some(format!(
            "Download official Soloist at {SOLOIST_DOWNLOADS_URL}"
        )));
    };
    let ws = if read_live_ws_url().await.is_some() {
        ", live WS: active (loopback)"
    } else {
        ""
    };
    format_soloist_version_check(&bin, ws)
}

fn format_soloist_version_check(bin: &std::path::Path, ws: &str) -> CheckResult {
    let hint = Some(format!("Download a fresh build at {SOLOIST_DOWNLOADS_URL}"));
    match probe_version(bin) {
        Some(i) if i.days_remaining <= 0 => CheckResult::new(
            "7. Soloist Engine",
            CheckStatus::Fail,
            format!("Soloist {} expired (90-day limit){ws}", i.version),
        )
        .with_hint(hint),
        Some(i) if i.days_remaining <= EXPIRY_WARN_DAYS_REMAINING => CheckResult::new(
            "7. Soloist Engine",
            CheckStatus::Warn,
            format!("Soloist {} expires in {}d{ws}", i.version, i.days_remaining),
        )
        .with_hint(hint),
        Some(i) => CheckResult::new(
            "7. Soloist Engine",
            CheckStatus::Pass,
            format!("Soloist {} ({}d left){ws}", i.version, i.days_remaining),
        ),
        None => CheckResult::new(
            "7. Soloist Engine",
            CheckStatus::Warn,
            format!("Found {} (could not parse --version){ws}", bin.display()),
        ),
    }
}

pub fn check_terminal(config: &AppConfig) -> CheckResult {
    let is_tty = std::io::stdout().is_terminal();
    let (w, h) = crossterm::terminal::size().unwrap_or((0, 0));
    let no_color = is_no_color_env();
    let theme = if no_color {
        ThemeKind::Mono
    } else {
        ThemeKind::from_config(&config.ui.theme)
    };
    let smtc = smtc_status_label(config.ui.media_controls);
    if is_tty && w >= 80 && h >= 24 {
        let note = if w < config.ui.narrow_threshold {
            format!(" (narrow auto-sliding <{})", config.ui.narrow_threshold)
        } else {
            String::new()
        };
        CheckResult::new(
            "6. Terminal & SMTC",
            CheckStatus::Pass,
            format!(
                "{w}x{h}{note}, theme={}, NO_COLOR={no_color}, {smtc}",
                theme.label()
            ),
        )
    } else {
        CheckResult::new(
            "6. Terminal & SMTC",
            CheckStatus::Warn,
            format!(
                "TTY={is_tty}, viewport={w}x{h}, theme={}, NO_COLOR={no_color}, {smtc}",
                theme.label()
            ),
        )
        .with_hint(Some(
            "Use a terminal at least 80x24 (>=110x28 recommended for 3-pane mode).".to_string(),
        ))
    }
}

fn smtc_status_label(enabled: bool) -> &'static str {
    if cfg!(target_os = "windows") {
        if enabled {
            "SMTC: enabled"
        } else {
            "SMTC: disabled"
        }
    } else {
        "SMTC: N/A"
    }
}
