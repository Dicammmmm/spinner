#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LayoutOrientationMode {
    #[default]
    Auto,
    Horizontal,
    Vertical,
}

impl LayoutOrientationMode {
    pub const ALL: [Self; 3] = [Self::Auto, Self::Horizontal, Self::Vertical];

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|m| *m == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|m| *m == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub fn config_id(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Horizontal => "horizontal",
            Self::Vertical => "vertical",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Horizontal => "Horizontal",
            Self::Vertical => "Vertical",
        }
    }

    pub fn from_config(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "horizontal" | "landscape" | "side-by-side" => Self::Horizontal,
            "vertical" | "portrait" | "stacked" => Self::Vertical,
            _ => Self::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DetectedOrientation {
    #[default]
    Horizontal,
    Vertical,
}

impl DetectedOrientation {
    pub fn label(self) -> &'static str {
        match self {
            Self::Horizontal => "Horizontal",
            Self::Vertical => "Vertical",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingRow {
    Theme,
    RecordStyle,
    Animations,
    LayoutOrientation,
    NarrowThreshold,
    AsciiOnly,
    Mouse,
    MediaControls,
    SoloistMode,
    ResetDefaults,
}

impl SettingRow {
    pub const ALL: [Self; 10] = [
        Self::Theme,
        Self::RecordStyle,
        Self::Animations,
        Self::LayoutOrientation,
        Self::NarrowThreshold,
        Self::AsciiOnly,
        Self::Mouse,
        Self::MediaControls,
        Self::SoloistMode,
        Self::ResetDefaults,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Theme => "Theme",
            Self::RecordStyle => "Record Style",
            Self::Animations => "Animations",
            Self::LayoutOrientation => "Pane Layout",
            Self::NarrowThreshold => "Narrow Threshold",
            Self::AsciiOnly => "ASCII Only",
            Self::Mouse => "Mouse Support",
            Self::MediaControls => "Media Controls (SMTC)",
            Self::SoloistMode => "Soloist Mode",
            Self::ResetDefaults => "Reset All to Defaults",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RecordStyle {
    #[default]
    Turntable,
    Vinyl,
    Glint,
    Ascii,
    Hidden,
}

impl RecordStyle {
    pub const ALL: [Self; 5] = [
        Self::Turntable,
        Self::Vinyl,
        Self::Glint,
        Self::Ascii,
        Self::Hidden,
    ];

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|s| *s == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|s| *s == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub fn config_id(self) -> &'static str {
        match self {
            Self::Turntable => "turntable",
            Self::Vinyl => "vinyl",
            Self::Glint => "glint",
            Self::Ascii => "ascii",
            Self::Hidden => "hidden",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Turntable => "Turntable",
            Self::Vinyl => "Vinyl",
            Self::Glint => "Glint",
            Self::Ascii => "ASCII",
            Self::Hidden => "Hidden",
        }
    }

    pub fn ticks_per_frame(self) -> u64 {
        match self {
            Self::Turntable | Self::Glint => 3,
            Self::Vinyl | Self::Ascii => 4,
            Self::Hidden => u64::MAX,
        }
    }

    pub fn from_config(s: &str, ascii_only: bool) -> Self {
        let trimmed = s.trim().to_ascii_lowercase();
        if trimmed == "hidden" {
            return Self::Hidden;
        }
        if ascii_only {
            return Self::Ascii;
        }
        match trimmed.as_str() {
            "vinyl" => Self::Vinyl,
            "glint" => Self::Glint,
            "ascii" => Self::Ascii,
            _ => Self::Turntable,
        }
    }
}
