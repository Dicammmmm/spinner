use serde::{Deserialize, Deserializer, Serialize, Serializer};

const MAX_FN_KEY: u8 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyCodeSpec {
    Char(char),
    Space,
    Enter,
    Tab,
    BackTab,
    Esc,
    Backspace,
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    F(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeySpec {
    pub code: KeyCodeSpec,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl KeySpec {
    pub const fn new(code: KeyCodeSpec) -> Self {
        Self {
            code,
            ctrl: false,
            alt: false,
            shift: false,
        }
    }

    pub const fn char(c: char) -> Self {
        Self::new(KeyCodeSpec::Char(c))
    }

    pub const fn ctrl_char(c: char) -> Self {
        Self {
            code: KeyCodeSpec::Char(c),
            ctrl: true,
            alt: false,
            shift: false,
        }
    }

    /// Normalize uppercase ASCII chars so `Shift+q` and `Char('Q')` match identically.
    pub fn normalized(mut self) -> Self {
        if let KeyCodeSpec::Char(c) = self.code {
            if c.is_ascii_lowercase() && self.shift {
                self.code = KeyCodeSpec::Char(c.to_ascii_uppercase());
                self.shift = false;
            } else if (c.is_ascii_uppercase() && self.shift) || !c.is_ascii_alphabetic() {
                self.shift = false;
            } else {
                // Lowercase/uppercase without redundant shift stays unchanged.
            }
        }
        self
    }

    pub fn display(&self) -> String {
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("Ctrl".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        if self.shift && !matches!(self.code, KeyCodeSpec::BackTab) {
            parts.push("Shift".to_string());
        }
        parts.push(display_key_code(self.code));
        parts.join("+")
    }

    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        if trimmed.chars().count() == 1 {
            return parse_single_char(trimmed);
        }
        let (key_str, ctrl, alt, mut shift) = split_modifiers_and_key(trimmed)?;
        let code = parse_key_code(key_str, &mut shift)?;
        Some(
            Self {
                code,
                ctrl,
                alt,
                shift,
            }
            .normalized(),
        )
    }
}

fn display_key_code(code: KeyCodeSpec) -> String {
    match code {
        KeyCodeSpec::Char(c) => c.to_string(),
        KeyCodeSpec::Space => "Space".to_string(),
        KeyCodeSpec::Enter => "Enter".to_string(),
        KeyCodeSpec::Tab => "Tab".to_string(),
        KeyCodeSpec::BackTab => "Shift+Tab".to_string(),
        KeyCodeSpec::Esc => "Esc".to_string(),
        KeyCodeSpec::Backspace => "Backspace".to_string(),
        KeyCodeSpec::Up => "Up".to_string(),
        KeyCodeSpec::Down => "Down".to_string(),
        KeyCodeSpec::Left => "Left".to_string(),
        KeyCodeSpec::Right => "Right".to_string(),
        KeyCodeSpec::PageUp => "PgUp".to_string(),
        KeyCodeSpec::PageDown => "PgDn".to_string(),
        KeyCodeSpec::F(n) => format!("F{n}"),
    }
}

fn parse_single_char(trimmed: &str) -> Option<KeySpec> {
    let ch = trimmed.chars().next()?;
    Some(if ch == ' ' {
        KeySpec::new(KeyCodeSpec::Space)
    } else {
        KeySpec::char(ch).normalized()
    })
}

fn split_modifiers_and_key(trimmed: &str) -> Option<(&str, bool, bool, bool)> {
    let segments: Vec<&str> = if let Some(prefix) = trimmed.strip_suffix("++") {
        let mut parts: Vec<&str> = if prefix.is_empty() {
            Vec::new()
        } else {
            prefix.split('+').collect()
        };
        parts.push("+");
        parts
    } else {
        trimmed.split('+').collect()
    };

    let (key_str, mod_parts) = segments.split_last()?;
    let (mut ctrl, mut alt, mut shift) = (false, false, false);
    for modifier in mod_parts {
        match modifier.trim().to_ascii_lowercase().as_str() {
            "ctrl" | "control" => ctrl = true,
            "alt" => alt = true,
            "shift" => shift = true,
            // Reject unrecognized modifier tokens.
            _ => return None,
        }
    }
    Some((key_str.trim(), ctrl, alt, shift))
}

fn parse_key_code(raw_key: &str, shift: &mut bool) -> Option<KeyCodeSpec> {
    let lower = raw_key.to_ascii_lowercase();
    let code = match lower.as_str() {
        "space" => KeyCodeSpec::Space,
        "enter" | "return" => KeyCodeSpec::Enter,
        "tab" if *shift => {
            *shift = false;
            KeyCodeSpec::BackTab
        }
        "tab" => KeyCodeSpec::Tab,
        "backtab" => KeyCodeSpec::BackTab,
        "esc" | "escape" => KeyCodeSpec::Esc,
        "backspace" | "bs" => KeyCodeSpec::Backspace,
        "up" => KeyCodeSpec::Up,
        "down" => KeyCodeSpec::Down,
        "left" => KeyCodeSpec::Left,
        "right" => KeyCodeSpec::Right,
        "pgup" | "pageup" => KeyCodeSpec::PageUp,
        "pgdn" | "pagedown" => KeyCodeSpec::PageDown,
        other if other.starts_with('f') && other.len() >= 2 => parse_fn_key(other)?,
        _ if raw_key.chars().count() == 1 => KeyCodeSpec::Char(raw_key.chars().next()?),
        // Reject unknown multi-character key names.
        _ => return None,
    };
    Some(code)
}

fn parse_fn_key(other: &str) -> Option<KeyCodeSpec> {
    let key_num = other.get(1..)?.parse::<u8>().ok()?;
    (1..=MAX_FN_KEY)
        .contains(&key_num)
        .then_some(KeyCodeSpec::F(key_num))
}

impl Serialize for KeySpec {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.display())
    }
}

impl<'de> Deserialize<'de> for KeySpec {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Self::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("invalid key spec: {s}")))
    }
}
