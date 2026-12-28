use crate::keybindings::KeyBindings;
use crate::state::display_opts::{LayoutOrientationMode, RecordStyle};
use crate::state::themes::ThemeKind;

pub const DEFAULT_NARROW_THRESHOLD: u16 = 110;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeToggles {
    pub mouse: bool,
    pub media_controls: bool,
    pub os_default_animated: bool,
}

impl Default for RuntimeToggles {
    fn default() -> Self {
        Self {
            mouse: true,
            media_controls: true,
            os_default_animated: true,
        }
    }
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "independent persisted UI preferences"
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiPreferences {
    pub theme: ThemeKind,
    pub record_style: RecordStyle,
    pub animations: bool,
    pub marquee: bool,
    pub show_queue_pane: bool,
    pub layout_orientation_mode: LayoutOrientationMode,
    pub narrow_threshold: u16,
    pub ascii_only: bool,
    pub no_color_locked: bool,
    pub soloist_mode: String,
    pub keybindings: KeyBindings,
    pub toggles: RuntimeToggles,
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            theme: ThemeKind::Default,
            record_style: RecordStyle::Turntable,
            animations: true,
            marquee: true,
            show_queue_pane: true,
            layout_orientation_mode: LayoutOrientationMode::Auto,
            narrow_threshold: DEFAULT_NARROW_THRESHOLD,
            ascii_only: false,
            no_color_locked: false,
            soloist_mode: "managed".to_string(),
            keybindings: KeyBindings::default(),
            toggles: RuntimeToggles::default(),
        }
    }
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "flat persisted boolean UI preferences"
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedSettings {
    pub theme: ThemeKind,
    pub record_style: RecordStyle,
    pub animations: bool,
    pub marquee: bool,
    pub show_queue_pane: bool,
    pub layout_orientation: LayoutOrientationMode,
    pub narrow_threshold: u16,
    pub ascii_only: bool,
    pub soloist_mode: String,
    pub keybindings: KeyBindings,
    pub toggles: RuntimeToggles,
}
