use std::io::{Stdout, stdout};

use crossterm::event::{
    DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
};
use crossterm::execute;
use ratatui::DefaultTerminal;

pub struct TerminalGuard {
    terminal: DefaultTerminal,
    mouse_enabled: bool,
}

impl TerminalGuard {
    pub fn init(enable_mouse: bool) -> std::io::Result<Self> {
        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            restore_terminal_safety();
            default_hook(info);
        }));

        let terminal = ratatui::init();
        if enable_mouse {
            execute!(stdout(), EnableMouseCapture, EnableBracketedPaste)?;
        } else {
            execute!(stdout(), EnableBracketedPaste)?;
        }
        Ok(Self {
            terminal,
            mouse_enabled: enable_mouse,
        })
    }

    pub fn terminal_mut(&mut self) -> &mut DefaultTerminal {
        &mut self.terminal
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        if self.mouse_enabled {
            // Best-effort terminal mode restoration during Drop.
            let _ = execute!(stdout(), DisableMouseCapture, DisableBracketedPaste);
        } else {
            // Best-effort terminal mode restoration during Drop.
            let _ = execute!(stdout(), DisableBracketedPaste);
        }
        ratatui::restore();
    }
}

pub fn restore_terminal_safety() {
    let mut out: Stdout = stdout();
    // Best-effort terminal mode restoration inside panic hook.
    let _ = execute!(out, DisableMouseCapture, DisableBracketedPaste);
    ratatui::restore();
}
