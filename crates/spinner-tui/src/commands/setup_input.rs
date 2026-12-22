use std::io::{self, BufRead, IsTerminal, Write};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};
use spinner_core::model::ApiError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptAction {
    Submit(String),
    OpenLink,
    CopyText,
    Cancel,
}

#[derive(Debug, Clone, Copy)]
pub struct PromptOptions<'a> {
    pub label: &'a str,
    pub default_value: Option<&'a str>,
    pub mask: bool,
    pub allow_open_link: bool,
    pub allow_copy: bool,
}

struct RawModeGuard;

impl RawModeGuard {
    fn enter() -> Result<Self, ApiError> {
        enable_raw_mode()
            .map_err(|e| ApiError::Config(format!("failed to enter raw mode: {e}")))?;
        Ok(Self)
    }
}

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        // Best-effort restore of terminal cooked mode on drop.
        let _ = disable_raw_mode();
    }
}

#[derive(Debug, Clone)]
pub struct InputBuffer {
    chars: Vec<char>,
    mask: bool,
    revealed: bool,
}

impl InputBuffer {
    pub fn new(mask: bool) -> Self {
        Self {
            chars: Vec::new(),
            mask,
            revealed: false,
        }
    }

    pub fn display_value(&self) -> String {
        if self.mask && !self.revealed {
            "*".repeat(self.chars.len())
        } else {
            self.chars.iter().collect()
        }
    }

    pub fn is_revealed(&self) -> bool {
        self.revealed
    }

    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "crossterm KeyCode is a large external enum"
    )]
    pub fn handle_key(&mut self, key: KeyEvent, opts: &PromptOptions<'_>) -> Option<PromptAction> {
        if !key.is_press() {
            return None;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        if let Some(act) = self.handle_ctrl_key((key.code, ctrl), opts) {
            return Some(act);
        }
        match key.code {
            KeyCode::Backspace => {
                self.chars.pop();
                None
            }
            KeyCode::Enter if !ctrl => Some(PromptAction::Submit(if self.chars.is_empty() {
                opts.default_value.unwrap_or_default().to_string()
            } else {
                self.chars.iter().collect()
            })),
            KeyCode::Char(c) if !ctrl && !alt => {
                self.chars.push(c);
                None
            }
            _ => None,
        }
    }

    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "crossterm KeyCode is a large external enum"
    )]
    fn handle_ctrl_key(
        &mut self,
        key: (KeyCode, bool),
        opts: &PromptOptions<'_>,
    ) -> Option<PromptAction> {
        let (code, ctrl) = key;
        match code {
            KeyCode::Char('c' | 'C') if ctrl => Some(PromptAction::Cancel),
            KeyCode::Esc => Some(PromptAction::Cancel),
            KeyCode::Enter | KeyCode::Char('o' | 'O') if ctrl && opts.allow_open_link => {
                Some(PromptAction::OpenLink)
            }
            KeyCode::Char('y' | 'Y') if ctrl && opts.allow_copy => Some(PromptAction::CopyText),
            KeyCode::Char('r' | 'R') if ctrl && self.mask => {
                self.revealed = !self.revealed;
                None
            }
            KeyCode::Char('u' | 'U') if ctrl => {
                self.chars.clear();
                None
            }
            _ => None,
        }
    }
}

fn render_raw_line(label: &str, buf: &InputBuffer) -> Result<(), ApiError> {
    let mut stdout = io::stdout();
    write!(stdout, "\r\x1b[2K{label}{}", buf.display_value())
        .map_err(|e| ApiError::Config(format!("stdout write failed: {e}")))?;
    stdout
        .flush()
        .map_err(|e| ApiError::Config(format!("stdout flush failed: {e}")))
}

pub fn read_prompt_raw(opts: &PromptOptions<'_>) -> Result<PromptAction, ApiError> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        print!("{}", opts.label);
        io::stdout()
            .flush()
            .map_err(|e| ApiError::Config(format!("stdout flush failed: {e}")))?;
        let mut line = String::new();
        io::stdin()
            .lock()
            .read_line(&mut line)
            .map_err(|e| ApiError::Config(format!("stdin read failed: {e}")))?;
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty()
            && let Some(default) = opts.default_value
        {
            return Ok(PromptAction::Submit(default.to_string()));
        }
        return Ok(PromptAction::Submit(trimmed.to_string()));
    }

    let _guard = RawModeGuard::enter()?;
    let mut buf = InputBuffer::new(opts.mask);
    render_raw_line(opts.label, &buf)?;

    loop {
        let ev =
            event::read().map_err(|e| ApiError::Config(format!("terminal read failed: {e}")))?;
        if let Event::Key(key) = ev {
            if let Some(action) = buf.handle_key(key, opts) {
                let mut stdout = io::stdout();
                // Best-effort newline after submitting raw prompt.
                let _ = write!(stdout, "\r\n");
                // Best-effort flush after newline.
                let _ = stdout.flush();
                return Ok(action);
            }
            render_raw_line(opts.label, &buf)?;
        }
    }
}

/// Redact a secret for safe display (e.g. `spak_••••1a2b` or `••••••••`).
pub fn mask_secret_preview(secret: &str) -> String {
    let trimmed = secret.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 8 {
        return "••••••••".to_string();
    }
    let tail: String = chars[chars.len() - 4..].iter().collect();
    if trimmed.starts_with("spak_") && chars.len() >= 12 {
        format!("spak_••••{tail}")
    } else {
        let head: String = chars[..2].iter().collect();
        format!("{head}••••{tail}")
    }
}

/// Validate a user-supplied Spotify Soloist API key.
/// Returns `Ok((trimmed, optional_warning))` or `Err(reason)`.
pub fn validate_soloist_api_key(raw: &str) -> Result<(String, Option<&'static str>), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Soloist API key cannot be empty.".to_string());
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return Err(
            "Enter your Soloist API key (usually starts with spak_...), not a URL.".to_string(),
        );
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err("Soloist API key must not contain whitespace.".to_string());
    }
    let is_32_hex = trimmed.len() == 32 && trimmed.bytes().all(|b| b.is_ascii_hexdigit());
    if is_32_hex {
        return Err(
            "That looks like a 32-character Spotify Client ID, not a Soloist API key (spak_...)."
                .to_string(),
        );
    }
    let warning = if trimmed.starts_with("spak_") {
        None
    } else {
        Some(
            "Soloist API keys usually start with `spak_` — double-check that you pasted the right key.",
        )
    };
    Ok((trimmed.to_string(), warning))
}
