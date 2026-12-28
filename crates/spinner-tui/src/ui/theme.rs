use ratatui::style::{Color, Modifier, Style};
use spinner_core::state::ThemeKind;

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub surface: Option<Color>,
    pub border: Style,
    pub border_focused: Style,
    pub title: Style,
    pub text: Style,
    pub muted: Style,
    pub accent: Style,
    pub selected: Style,
    pub playing: Style,
    pub error: Style,
    pub warning: Style,
    pub badge: Style,
    pub progress_filled: Style,
    pub progress_empty: Style,
    pub record: Style,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct BundledThemeSpec {
    pub surface: (u8, u8, u8),
    pub ink: (u8, u8, u8),
    pub accent: (u8, u8, u8),
    pub diff_added: (u8, u8, u8),
    pub diff_removed: (u8, u8, u8),
    pub skill: (u8, u8, u8),
    pub contrast: u8,
}

fn rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::Rgb(r, g, b)
}

fn mix_u8(a: u8, b: u8, t: f64) -> u8 {
    let af = f64::from(a);
    let bf = f64::from(b);
    let val = (af + (bf - af) * t).round().clamp(0.0, 255.0);
    format!("{val:.0}").parse::<u8>().unwrap_or(a)
}

fn blend_rgb(bg: (u8, u8, u8), fg: (u8, u8, u8), t: f64) -> (u8, u8, u8) {
    (
        mix_u8(bg.0, fg.0, t),
        mix_u8(bg.1, fg.1, t),
        mix_u8(bg.2, fg.2, t),
    )
}

fn linearize_channel(c: u8) -> f64 {
    let s = f64::from(c) / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

pub fn relative_luminance((r, g, b): (u8, u8, u8)) -> f64 {
    0.2126 * linearize_channel(r) + 0.7152 * linearize_channel(g) + 0.0722 * linearize_channel(b)
}

pub fn contrast_ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn best_badge_fg(accent: (u8, u8, u8), surface: (u8, u8, u8), ink: (u8, u8, u8)) -> (u8, u8, u8) {
    let candidates = [surface, ink, (0, 0, 0), (255, 255, 255)];
    candidates
        .into_iter()
        .max_by(|a, b| {
            contrast_ratio(*a, accent)
                .partial_cmp(&contrast_ratio(*b, accent))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or(ink)
}

fn ensure_min_contrast(fg: (u8, u8, u8), bg: (u8, u8, u8), min_ratio: f64) -> (u8, u8, u8) {
    if contrast_ratio(fg, bg) >= min_ratio {
        return fg;
    }
    let target = if relative_luminance(bg) < 0.4 {
        (255, 255, 255)
    } else {
        (0, 0, 0)
    };
    for step in 1..=20 {
        let t = f64::from(step) / 20.0;
        let candidate = blend_rgb(fg, target, t);
        if contrast_ratio(candidate, bg) >= min_ratio {
            return candidate;
        }
    }
    target
}

pub(crate) fn from_spec(spec: BundledThemeSpec) -> ThemePalette {
    let border_t = if spec.contrast >= 60 { 0.28 } else { 0.24 };
    let border_rgb = blend_rgb(spec.surface, spec.ink, border_t);
    let muted_base = blend_rgb(spec.surface, spec.ink, 0.56);
    let muted_rgb = ensure_min_contrast(muted_base, spec.surface, 3.2);
    let accent_rgb = ensure_min_contrast(spec.accent, spec.surface, 3.2);
    let badge_fg_rgb = best_badge_fg(accent_rgb, spec.surface, spec.ink);
    let accent = rgb(accent_rgb);
    let badge_fg = rgb(badge_fg_rgb);

    ThemePalette {
        surface: Some(rgb(spec.surface)),
        border: Style::default().fg(rgb(border_rgb)),
        border_focused: Style::default().fg(accent),
        title: Style::default().fg(accent).add_modifier(Modifier::BOLD),
        text: Style::default().fg(rgb(spec.ink)),
        muted: Style::default().fg(rgb(muted_rgb)),
        accent: Style::default().fg(accent),
        selected: Style::default()
            .fg(badge_fg)
            .bg(accent)
            .add_modifier(Modifier::BOLD),
        playing: Style::default()
            .fg(rgb(ensure_min_contrast(spec.diff_added, spec.surface, 3.2)))
            .add_modifier(Modifier::BOLD),
        error: Style::default()
            .fg(rgb(ensure_min_contrast(
                spec.diff_removed,
                spec.surface,
                3.2,
            )))
            .add_modifier(Modifier::BOLD),
        warning: Style::default().fg(rgb(ensure_min_contrast(spec.skill, spec.surface, 3.2))),
        badge: Style::default()
            .fg(badge_fg)
            .bg(accent)
            .add_modifier(Modifier::BOLD),
        progress_filled: Style::default().fg(accent),
        progress_empty: Style::default().fg(rgb(border_rgb)),
        record: Style::default().fg(accent),
    }
}

pub fn is_no_color_env() -> bool {
    std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty())
}

pub fn palette_for(kind: ThemeKind) -> ThemePalette {
    if kind == ThemeKind::Default {
        return default_palette();
    }
    if kind == ThemeKind::Mono {
        return mono_palette();
    }
    let spec = crate::ui::theme_specs_a::spec_for_a(kind)
        .or_else(|| crate::ui::theme_specs_b::spec_for_b(kind))
        .unwrap_or(crate::ui::theme_specs_a::FALLBACK_SPEC);
    from_spec(spec)
}

fn default_palette() -> ThemePalette {
    ThemePalette {
        surface: None,
        border: Style::default().fg(Color::DarkGray),
        border_focused: Style::default().fg(Color::Cyan),
        title: Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
        text: Style::default().fg(Color::Reset),
        muted: Style::default().fg(Color::DarkGray),
        accent: Style::default().fg(Color::Yellow),
        selected: Style::default()
            .fg(Color::Black)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
        playing: Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
        error: Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        warning: Style::default().fg(Color::Yellow),
        badge: Style::default()
            .fg(Color::Black)
            .bg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
        progress_filled: Style::default().fg(Color::Cyan),
        progress_empty: Style::default().fg(Color::DarkGray),
        record: Style::default().fg(Color::Cyan),
    }
}

fn mono_palette() -> ThemePalette {
    ThemePalette {
        surface: None,
        border: Style::default(),
        border_focused: Style::default().add_modifier(Modifier::BOLD),
        title: Style::default().add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
        text: Style::default(),
        muted: Style::default().add_modifier(Modifier::DIM),
        accent: Style::default().add_modifier(Modifier::BOLD),
        selected: Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD),
        playing: Style::default().add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
        error: Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD),
        warning: Style::default().add_modifier(Modifier::BOLD),
        badge: Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD),
        progress_filled: Style::default().add_modifier(Modifier::BOLD),
        progress_empty: Style::default().add_modifier(Modifier::DIM),
        record: Style::default().add_modifier(Modifier::BOLD),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spinner_core::state::AppState;

    fn as_rgb(c: Option<Color>) -> Option<(u8, u8, u8)> {
        match c {
            Some(Color::Rgb(r, g, b)) => Some((r, g, b)),
            // Non-RGB terminal colors have no RGB triple to compare.
            _ => None,
        }
    }

    #[test]
    fn no_color_env_forces_monochrome_theme() {
        let mut state = AppState::default();
        state.prefs.theme = ThemeKind::Catppuccin;
        state.prefs.no_color_locked = true;
        assert_eq!(state.effective_theme(), ThemeKind::Mono);
        let p = palette_for(state.effective_theme());
        assert_eq!(p.surface, None);
        assert!(p.selected.add_modifier.contains(Modifier::REVERSED));
    }

    fn assert_palette_contrast(kind: ThemeKind, p: &ThemePalette) {
        let Some(bg) = as_rgb(p.surface) else { return };
        let fg_checks = [
            (p.text.fg, 4.5, "text"),
            (p.accent.fg, 3.0, "accent"),
            (p.muted.fg, 3.0, "muted"),
        ];
        for (color, min, label) in fg_checks {
            if let Some(fg) = as_rgb(color) {
                assert!(
                    contrast_ratio(fg, bg) >= min,
                    "{kind:?} {label} contrast too low"
                );
            }
        }
        if let (Some(fg), Some(sbg)) = (as_rgb(p.selected.fg), as_rgb(p.selected.bg)) {
            assert!(
                contrast_ratio(fg, sbg) >= 4.5,
                "{kind:?} selected contrast too low"
            );
        }
    }

    #[test]
    fn all_28_rgb_palettes_meet_wcag_contrast_and_exclude_spotify_green() {
        let spotify_green = Color::Rgb(0x1d, 0xb9, 0x54);
        for kind in ThemeKind::ALL {
            let p = palette_for(kind);
            assert_ne!(
                p.accent.fg,
                Some(spotify_green),
                "{kind:?} uses Spotify Green"
            );
            assert_palette_contrast(kind, &p);
        }
    }
}
