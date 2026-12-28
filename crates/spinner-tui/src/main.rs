use std::io::IsTerminal;
use std::sync::Arc;

use clap::Parser;
use spinner_core::model::ApiError;
use spinner_tui::cli::{Cli, Commands};
use spinner_tui::spotify::auth::SpotifyAuth;
use spinner_tui::store::config::AppConfig;
use spinner_tui::store::keyring::KeyringTokenStore;

fn init_file_logging() {
    let Some(cache_dir) = AppConfig::default_cache_dir() else {
        return;
    };
    let log_dir = cache_dir.join("logs");
    if std::fs::create_dir_all(&log_dir).is_err() {
        return;
    }
    let log_path = log_dir.join("spinner.log");
    let Ok(file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
    else {
        return;
    };
    // Global subscriber may already be initialized in tests or nested invocations.
    let _ = tracing_subscriber::fmt()
        .with_writer(file)
        .with_ansi(false)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .try_init();
}

#[tokio::main]
async fn main() {
    if let Err(err) = run().await {
        eprintln!("spinner: {err}");
        std::process::exit(1);
    }
}

#[expect(
    clippy::cognitive_complexity,
    reason = "flat exhaustive CLI subcommand dispatch"
)]
async fn run() -> Result<(), ApiError> {
    let cli = Cli::parse();
    let mut config = AppConfig::load_or_default()?;

    match cli.command {
        Some(Commands::Setup { reauth }) => {
            spinner_tui::commands::setup::run_setup(&mut config, reauth).await
        }
        Some(Commands::Login) => spinner_tui::commands::setup::run_setup(&mut config, true).await,
        Some(Commands::Doctor) => {
            let ok = spinner_tui::commands::doctor::run_doctor(&config).await?;
            if !ok {
                std::process::exit(1);
            }
            Ok(())
        }
        Some(Commands::Logout { all, yes }) => {
            spinner_tui::commands::logout::run_logout(all, yes).await
        }
        Some(Commands::Now { json }) => spinner_tui::commands::status::run_now(&config, json).await,
        Some(Commands::Devices { json }) => {
            spinner_tui::commands::status::run_devices(&config, json).await
        }
        Some(Commands::Shortcut { action, host }) => {
            spinner_tui::commands::shortcut::run_shortcut(&action, &host)
        }
        Some(Commands::Update { check, version }) => {
            spinner_tui::commands::update::run_update(&config, check, version.as_deref()).await
        }
        None => run_tui(&mut config).await,
    }
}

async fn run_tui(config: &mut AppConfig) -> Result<(), ApiError> {
    if spinner_tui::commands::setup::is_initial_setup_needed(config)
        && std::io::stdin().is_terminal()
        && std::io::stdout().is_terminal()
    {
        println!("Welcome to spinner! Let's complete the guided first-time setup.");
        println!("(You can re-run this anytime with `spinner setup`.)\n");
        spinner_tui::commands::setup::run_setup(config, false).await?;
    }
    init_file_logging();
    let keyring_store = KeyringTokenStore::from_platform().ok().map(Arc::new);
    let auth = match (config.resolve_client_id(), keyring_store.clone()) {
        (Some(client_id), Some(store)) => Some(Arc::new(SpotifyAuth::try_new(
            client_id,
            config.auth.redirect_port,
            store,
        )?)),
        // Missing client ID or unavailable keyring store starts TUI in signed-out gate.
        _ => None,
    };
    spinner_tui::app::run_live(config, auth, keyring_store).await
}
