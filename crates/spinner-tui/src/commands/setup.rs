use std::path::Path;
use std::sync::Arc;

use spinner_core::model::ApiError;
use spinner_core::ports::Catalog;

use crate::commands::setup_steps::{
    keyring_store_label, prompt_line, step_soloist_api_key, step_soloist_binary,
    step_soloist_pairing, step_spotify_client_id,
};
use crate::soloist::discovery::default_data_dir;
use crate::soloist::version::resolve_soloist_binary;
use crate::spotify::auth::SpotifyAuth;
use crate::spotify::client::WebApiClient;
use crate::store::config::AppConfig;
use crate::store::keyring::KeyringTokenStore;

pub use crate::commands::setup_steps::{DASHBOARD_URL, SOLOIST_AUTH_URL, check_terms_accepted};

pub const LEGAL_BOILERPLATE: &str = "\
spinner — Unofficial Terminal Client for Spotify
Notice, End-User License Terms & Privacy
----------------------------------------------------------------------

1. Unofficial & Non-Commercial: spinner is an independent, unofficial,
   non-commercial open-source terminal client released under the 0BSD
   license. It is NOT affiliated with, sponsored by, endorsed by, or
   officially connected to Spotify AB. All Spotify trademarks, service
   marks, trade names, metadata, and audio content are the exclusive
   property of Spotify AB or its licensors.
2. Requirements: A Spotify Premium subscription is required for music
   playback (and for generating a Spotify Soloist API key, if used).
   Each user must register their own Personal-tier Spotify Developer
   application and provide their own Client ID. spinner ships with no
   embedded credentials, no backend server, and no monetization.
3. Responsibility & Disclaimer of Liability: The author of spinner—not
   Spotify—is solely responsible for spinner. To the maximum extent
   permitted by law, spinner is provided \"AS IS\" without warranty, and
   all liability on the part of third parties (including Spotify AB)
   arising from your use of spinner is expressly disclaimed.
4. Third-Party Beneficiary: Spotify AB is an express third-party
   beneficiary of these end-user terms and is entitled to directly
   enforce them against you.
5. Permitted Use: You agree to use spinner solely for personal,
   non-commercial listening in compliance with Spotify's Terms of Use
   and User Guidelines. You must not use spinner to download or rip
   content, bypass restrictions, broadcast commercially, or feed
   Spotify content into AI or machine learning models.
6. Local-Only Privacy & Data Handling: spinner requests only the
   minimum Spotify OAuth scopes required to display your library,
   playlists, artists, podcasts, queue, search results, and control
   playback. OAuth tokens (and optional Soloist API key) are stored
   locally in your operating system's native keyring (Windows
   Credential Manager, macOS Keychain, or Linux Secret Service).
   Metadata is held transiently in memory for active UI rendering and
   is never persisted as a long-term database or transmitted to any
   third-party server. spinner collects zero telemetry.
7. Disconnect & Deletion: Run `spinner logout` at any time to
   immediately delete all locally stored tokens, keys, and temporary
   caches (within Spotify's 5-day deletion requirement). To revoke
   OAuth access on Spotify's servers, remove your Personal app under
   Account -> Security and privacy -> Manage apps at:
   https://www.spotify.com/account/apps/
";

pub fn is_initial_setup_needed_with(has_client_id: bool, has_soloist: bool) -> bool {
    !has_client_id || !has_soloist
}

pub fn is_initial_setup_needed(config: &AppConfig) -> bool {
    is_initial_setup_needed_with(
        config.resolve_client_id().is_some(),
        resolve_soloist_binary(config.playback.soloist_path.as_deref()).is_some(),
    )
}

fn print_summary(soloist_bin: Option<&Path>) {
    let config_path = AppConfig::default_config_path()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "<unavailable>".to_string());
    let soloist_bin_str = soloist_bin
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "<not installed>".to_string());
    let soloist_data_str = default_data_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "<unavailable>".to_string());
    let log_path = AppConfig::default_cache_dir()
        .map(|d| d.join("logs").join("spinner.log").display().to_string())
        .unwrap_or_else(|| "<unavailable>".to_string());

    println!("\n━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!("Setup Summary — Exact File & Credential Locations");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!("  Config file:      {config_path}");
    println!(
        "  Secrets store:    {} (service: `spinner`)",
        keyring_store_label()
    );
    println!("  Soloist binary:   {soloist_bin_str}");
    println!("  Soloist data dir: {soloist_data_str}");
    println!("  Runtime logs:     {log_path}");
    println!("\nNext steps: run `spinner doctor` to verify all 7 checks, or `spinner` to launch.");
}

pub async fn run_setup(config: &mut AppConfig, reauth: bool) -> Result<(), ApiError> {
    if !reauth || config.resolve_client_id().is_none() {
        println!("{LEGAL_BOILERPLATE}");
        let ans = prompt_line("[C] Cancel (default)    [A] Accept & Continue: ")?;
        if !check_terms_accepted(&ans) {
            return Err(ApiError::AuthCancelled);
        }
        println!();
    }

    let store = Arc::new(KeyringTokenStore::from_platform()?);
    let redirect_uri = format!("http://127.0.0.1:{}/callback", config.auth.redirect_port);

    let soloist_bin = if !reauth {
        let bin = step_soloist_binary(config)?;
        let api_key = step_soloist_api_key(&store)?;
        step_soloist_pairing(config, bin.as_deref(), api_key.as_ref())?;
        bin
    } else {
        resolve_soloist_binary(config.playback.soloist_path.as_deref())
    };

    let client_id = if reauth && let Some(existing) = config.resolve_client_id() {
        existing
    } else {
        step_spotify_client_id(config, &redirect_uri)?
    };
    complete_oauth_login(client_id, config.auth.redirect_port, (store, &redirect_uri)).await?;
    print_summary(soloist_bin.as_deref());
    Ok(())
}

async fn complete_oauth_login(
    client_id: String,
    redirect_port: u16,
    ctx: (Arc<KeyringTokenStore>, &str),
) -> Result<(), ApiError> {
    let (store, redirect_uri) = ctx;
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!("Step 5/5: Spotify Account Sign-In (PKCE OAuth)");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!(
        "Opening Spotify sign-in in your browser using callback {redirect_uri}.\n\
         spinner requests 8 minimal read/playback scopes. Refresh tokens last 6 months\n\
         and are stored securely in {}.",
        keyring_store_label()
    );
    let auth = Arc::new(SpotifyAuth::try_new(client_id, redirect_port, store)?);
    auth.login_interactive(None).await?;
    let user = WebApiClient::try_new(auth)?.current_user().await?;
    println!("Signed in as {}!", user.display_name.unwrap_or(user.id));
    Ok(())
}
