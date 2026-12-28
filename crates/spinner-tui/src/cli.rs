use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "spinner",
    version,
    about = "Lightweight standalone Spotify terminal client (TUI)"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Guided first-run setup wizard (use --reauth to refresh your 6-month OAuth login).
    Setup {
        #[arg(long)]
        reauth: bool,
    },
    /// Convenience alias for `spinner setup --reauth`.
    Login,
    /// Run 7 ordered checks for keyring, config, OAuth, API quota, devices, TTY, and Soloist.
    Doctor,
    /// Delete locally stored tokens and temporary caches (--all also deletes config.toml).
    Logout {
        #[arg(long)]
        all: bool,
        /// Skip the interactive confirmation prompt (for scripts).
        #[arg(short = 'y', long)]
        yes: bool,
    },
    /// Print currently playing track/episode from Soloist (--json for tmux/Waybar/scripts).
    Now {
        #[arg(long)]
        json: bool,
    },
    /// List Spotify Connect devices and local Soloist status (--json for scripts).
    Devices {
        #[arg(long)]
        json: bool,
    },
    /// Install or remove the Windows Start Menu shortcut (defaults to Windows Terminal).
    Shortcut {
        /// Action to perform: `install` or `remove`.
        action: String,
        /// Terminal host for `install`: `wt` (Windows Terminal, default) or `conhost`.
        #[arg(long, default_value = "wt")]
        host: String,
    },
    /// Check for and install the latest spinner release from GitHub Releases.
    Update {
        /// Check for updates without downloading or replacing spinner.exe.
        #[arg(long)]
        check: bool,
        /// Install a specific release tag (e.g. `v0.0.2`).
        #[arg(long)]
        version: Option<String>,
    },
}
