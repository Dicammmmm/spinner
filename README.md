# spinner

A lightweight, standalone Spotify terminal client (TUI) written in **Rust (Edition 2024)** using Spotify's official Web API (PKCE) and a managed local [Spotify Soloist](https://developer.spotify.com/personal/documentation/soloist/reference/downloads-and-updates) playback sidecar, with native **Windows Media Controls (SMTC)** integration.

## Install (Windows)

Run one command in PowerShell to install the latest release (verifies SHA-256 checksum and adds `spinner` to your user `PATH`):

```powershell
powershell -ExecutionPolicy ByPass -c "irm https://github.com/dicammmmm/spinner/releases/latest/download/install.ps1 | iex"
```

Or in an interactive PowerShell session:

```powershell
irm https://github.com/dicammmmm/spinner/releases/latest/download/install.ps1 | iex
```

To build from source with Rust instead:

```powershell
cargo install --git https://github.com/dicammmmm/spinner spinner-tui
```

*(Spotify Soloist is downloaded separately during `spinner setup` and is never bundled.)*

## Quickstart

### Prerequisites
- **Spotify Premium** account
- Personal-tier Spotify Developer app with Redirect URI `http://127.0.0.1:8888/callback` (never `localhost`)
- Locally downloaded & paired `soloist.exe` (resolved via `config.toml`, `SOLOIST_PATH`, `PATH`, or `%USERPROFILE%\soloist.exe`). Do **not** bundle or redistribute Soloist.
- `SPINNER_CLIENT_ID` (env or `config.toml`) and `SOLOIST_API_KEY` (env or OS keyring via `spinner setup`). No Client Secret is used (official PKCE flow).

### Commands
```powershell
# Guided first-run setup (OS-detected Soloist download & extract, masked keys, pairing, Developer app, PKCE)
spinner setup

# Re-authenticate 6-month OAuth login (alias: `spinner login`)
spinner setup --reauth

# Run 7 ordered diagnostics (keyring, config, OAuth, API quota, devices, TTY/SMTC, Soloist)
spinner doctor

# Launch spinner TUI (auto-launches setup on first run if Client ID or Soloist is missing)
spinner

# Print currently playing item or Connect devices (scriptable JSON)
spinner now --json
spinner devices --json

# Remove locally stored tokens, Soloist API key, and temporary caches (--all also removes config.toml; --yes skips confirmation)
spinner logout
spinner logout --yes
spinner logout --all
```

### Controls
*(All action keys below can be customized and persisted in `[6] Settings` → `Keybindings`.)*

| Key | Action |
| :--- | :--- |
| `[1]`–`[6]` | Switch tabs: Liked, Playlists, Artists, Podcasts, Queue, Settings |
| `h` / `l` or `←` / `→` / `Tab` | Switch split pane focus (auto-switches horizontal vs. vertical by monitor orientation) |
| `j` / `k` or `↑` / `↓` | Move selection (`PgUp` / `PgDn` jump 10) |
| `Enter` / double-click | Play selected track/episode, drill in, or rebind key in Settings |
| `Space` | Play / Pause |
| `n` / `p` | Next / Previous item in active playback context |
| `,` / `.` | Seek -15s / +15s (tracks & podcasts when seekable; also clickable in Now Playing) |
| `q` / `Q` | Add selected item to queue / Local soft-dequeue (auto-skip) |
| `s` | Toggle shuffle |
| `r` / `R` | Repeat playlist (context) / Repeat selected track |
| `/` | Live multi-type search (`Esc` exits search mode) |
| `+` / `-` | Volume up / down (or click/scroll the volume meter) |
| `t` | Cycle 30 bundled themes (persisted to `config.toml`) |
| `[` / `]` | Previous / Next record style incl. `Hidden` (persisted to `config.toml`) |
| `a` | Toggle animations / freeze spinning record (persisted to `config.toml`) |
| `i` | Item info modal (full untruncated metadata) |
| `o` / `O` | Open selected item / Now Playing item on Spotify (`OPEN SPOTIFY`) |
| `L` | Start / retry Spotify PKCE sign-in |
| `?` | Toggle help overlay |
| `Ctrl+Q` / `Ctrl+C` | Quit and reap managed `soloist.exe` |

### Windows Media Controls (SMTC)
On Windows 10/11, `spinner` registers a native **System Media Transport Controls** session via a hidden non-activating helper window (`ui.media_controls = true`). Hardware media keys, Bluetooth headphone controls, Lock Screen controls, and the Windows 11 Quick Settings (`Win+A`) media flyout (title, artist/show, album, and timeline scrubber) stay synced bidirectionally with `spinner` and `soloist.exe`. Hold **Shift** (Windows Terminal/Kitty/WezTerm) or **Option** (iTerm2) to bypass mouse capture for native text selection.

---

## Legal, Licensing & Spotify Compliance Notice

### Unofficial Software & No Endorsement
`spinner` is an independent, unofficial, non-commercial open-source terminal client for Spotify released under the `0BSD` license (see `LICENSE`). It is **not** affiliated with, sponsored by, endorsed by, or officially connected to Spotify AB. All Spotify trademarks, service marks, trade names, metadata, and audio content are the exclusive property of Spotify AB or its licensors.

### Requirements
- A **Spotify Premium** subscription is required for music playback (and for generating a Spotify Soloist API key, if used).
- Each user must register their own Personal-tier Spotify Developer application (keep the linked Spotify account email actively monitored) and provide their own Client ID. `spinner` ships with no embedded credentials, no backend server, and no monetization.

### End-User License Terms & Third-Party Beneficiary Notice
While `spinner`'s source code is licensed under `0BSD` (see `LICENSE`), your use of `spinner` with the Spotify Platform is subject to these end-user terms:
1. **Responsibility & Disclaimer of Liability:** The author of `spinner`—not Spotify—is solely responsible for `spinner`. To the maximum extent permitted by law, `spinner` is provided "AS IS" without warranty, and **all liability on the part of third parties (including Spotify AB) arising from your use of `spinner` is expressly disclaimed**.
2. **Third-Party Beneficiary:** **Spotify AB is an express third-party beneficiary of these end-user terms and is entitled to directly enforce them against you.**
3. **Permitted Use:** You agree to use `spinner` solely for personal, non-commercial listening in compliance with Spotify's Terms of Use and User Guidelines. You must not use `spinner` to download/rip content, bypass restrictions, broadcast commercially, or feed Spotify content into AI/ML models.

### Privacy & Data Deletion
- **What data is accessed:** `spinner` requests only the minimum Spotify OAuth scopes required to display your library, playlists, artists, podcasts, queue, search results, and control playback.
- **Where data is stored:** OAuth tokens (and optional Soloist API key) are stored locally in your operating system's native keyring (Windows Credential Manager, macOS Keychain, or Linux Secret Service). Metadata is held temporarily in memory for active UI rendering and is never persisted as a long-term database or transmitted to any third-party server. `spinner` collects zero telemetry, analytics, or cookies (OAuth sign-in occurs directly in your browser on Spotify's domain).
- **How to disconnect and delete your data:** Run `spinner logout` at any time (with a default-`Cancel` confirmation prompt, or `--yes` for scripts) to immediately delete all locally stored tokens, keys, and temporary caches (well within Spotify's 5-day deletion requirement). To revoke OAuth access on Spotify's servers, remove your Personal app under **Account → Security and privacy → Manage apps** at <https://www.spotify.com/account/apps/>.

### Terminal UI Notes
- **Pure-text TUI (`v0.0.1`):** Because terminal screen real estate is limited, `spinner` omits album cover artwork in `v0.0.1` (consistent with Spotify's Design Guidelines limited-screen-real-estate concession) and displays plain-text `Spotify` attribution alongside `OPEN SPOTIFY` link-backs, `[E]` explicit badges, ±15s podcast seek controls, and untruncated metadata via the Item Info (`i`) modal.
