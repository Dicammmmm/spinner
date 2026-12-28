mod bridges;
mod effect_spawners;
mod effects;
mod effects_catalog;
mod input;
mod mouse;

use std::sync::Arc;
use std::time::Duration;

use crossterm::event::EventStream;
use futures::StreamExt;
use spinner_core::keybindings::BindableAction;
use spinner_core::model::ApiError;
use spinner_core::reducer::{Action, reduce};
use spinner_core::state::{
    AppState, AuthStatus, Banner, LayoutOrientationMode, RecordStyle, SoloistStatus, ThemeKind,
};
use tokio::sync::{mpsc, watch};
use tokio::task::{JoinHandle, JoinSet};

use crate::app::bridges::{spawn_smtc_bridge, spawn_soloist_bridge, spawn_soloist_startup};
use crate::app::effects::{EffectContext, dispatch_effects};
use crate::app::input::translate_terminal_event;
use crate::media_controls::{MediaControlEvent, OsMediaControls};
use crate::platform::{detect_monitor_orientation, system_prefers_animations};
use crate::soloist::player::{SoloistNotification, SoloistPlayer, now_unix_ms};
use crate::spotify::auth::{REFRESH_WARN_DAYS, SpotifyAuth, now_unix_secs};
use crate::spotify::client::WebApiClient;
use crate::store::config::AppConfig;
use crate::store::keyring::KeyringTokenStore;
use crate::ui::hitmap::HitMap;
use crate::ui::terminal::TerminalGuard;
use crate::ui::theme::is_no_color_env;

const APP_EVENT_CAP: usize = 256;
const BRIDGE_EVENT_CAP: usize = 64;

pub(crate) enum AppEvent {
    Action(Box<Action>),
    SoloistConnected(Arc<SoloistPlayer>),
}

impl AppEvent {
    pub(crate) fn action(action: Action) -> Self {
        Self::Action(Box::new(action))
    }
}

pub async fn run_live(
    config: &AppConfig,
    auth: Option<Arc<SpotifyAuth>>,
    keyring_store: Option<Arc<KeyringTokenStore>>,
) -> Result<(), ApiError> {
    let mut live_config = config.clone();
    let mut state = build_initial_state(&live_config);
    let (event_tx, mut event_rx) = mpsc::channel::<AppEvent>(APP_EVENT_CAP);
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let mut tasks = JoinSet::new();

    let web_client = build_web_client(auth.as_ref(), &mut state)?;
    seed_auth_state(auth.as_ref(), &mut state, &event_tx);
    let mut media_controls = start_bridges(
        &mut tasks,
        (config, keyring_store, web_client.clone()),
        (&event_tx, &shutdown_rx),
    );
    let mut guard = init_terminal(config.ui.mouse, &mut state)?;

    let mut ctx = EffectContext {
        web_client: web_client.as_ref(),
        player: None,
        last_soloist_err: None,
        auth: auth.as_ref(),
        live_config: &mut live_config,
        event_tx: &event_tx,
        login_cancel: None,
        search_task: None,
        drill_task: None,
        tasks: &mut tasks,
    };
    run_event_loop(
        (&mut guard, &mut media_controls),
        (&mut state, &mut event_rx),
        &mut ctx,
    )
    .await?;

    // Best-effort shutdown signal; background bridges may already have exited.
    let _ = shutdown_tx.send(true);
    abort_opt_task(&mut ctx.search_task);
    abort_opt_task(&mut ctx.drill_task);
    tasks.abort_all();
    drop(media_controls);
    drop(guard);
    Ok(())
}

fn start_bridges(
    tasks: &mut JoinSet<()>,
    deps: (
        &AppConfig,
        Option<Arc<KeyringTokenStore>>,
        Option<Arc<WebApiClient>>,
    ),
    bus: (&mpsc::Sender<AppEvent>, &watch::Receiver<bool>),
) -> OsMediaControls {
    let (config, keyring_store, web_client) = deps;
    let (event_tx, shutdown_rx) = bus;
    let (smtc_tx, smtc_rx) = mpsc::channel::<MediaControlEvent>(BRIDGE_EVENT_CAP);
    let media_controls = OsMediaControls::start(config.ui.media_controls, smtc_tx);
    spawn_smtc_bridge(tasks, smtc_rx, (event_tx.clone(), shutdown_rx.clone()));
    let (notify_tx, notify_rx) = mpsc::channel::<SoloistNotification>(BRIDGE_EVENT_CAP);
    spawn_soloist_bridge(
        tasks,
        (notify_rx, config.playback.soloist_device_name.clone()),
        (event_tx.clone(), shutdown_rx.clone()),
    );
    spawn_soloist_startup(
        tasks,
        (config, keyring_store),
        (web_client, notify_tx, event_tx.clone(), shutdown_rx.clone()),
    );
    media_controls
}

fn init_terminal(mouse: bool, state: &mut AppState) -> Result<TerminalGuard, ApiError> {
    let mut guard = TerminalGuard::init(mouse)
        .map_err(|e| ApiError::PlayerUnavailable(format!("failed to initialize terminal: {e}")))?;
    if let Ok(size) = guard.terminal_mut().size() {
        state.viewport_width = size.width;
        state.viewport_height = size.height;
        state.detected_orientation = detect_monitor_orientation(size.width, size.height);
    }
    Ok(guard)
}

fn build_web_client(
    auth: Option<&Arc<SpotifyAuth>>,
    state: &mut AppState,
) -> Result<Option<Arc<WebApiClient>>, ApiError> {
    let Some(auth_ref) = auth else {
        state.auth_status = AuthStatus::LoggedOut;
        state.banner = Some(Banner {
            message: "Missing SPINNER_CLIENT_ID — run `spinner setup` or set SPINNER_CLIENT_ID."
                .to_string(),
            bucket: None,
            remaining_secs: None,
            is_error: true,
        });
        return Ok(None);
    };
    Ok(Some(Arc::new(WebApiClient::try_new(Arc::clone(auth_ref))?)))
}

fn seed_auth_state(
    auth: Option<&Arc<SpotifyAuth>>,
    state: &mut AppState,
    event_tx: &mpsc::Sender<AppEvent>,
) {
    let Some(auth_ref) = auth else {
        return;
    };
    match auth_ref.load_stored() {
        Ok(Some(tokens)) => {
            let days = tokens.days_since_authorized(now_unix_secs());
            if days >= REFRESH_WARN_DAYS {
                let key = state.prefs.keybindings.get(BindableAction::Login).display();
                state.refresh_warning = Some(format!(
                    "6-month login expires in {}d — press [{key}] to re-auth",
                    (180 - days).max(0)
                ));
            }
            // Initial startup event; channel is newly created with capacity 256.
            let _ = event_tx.try_send(AppEvent::action(Action::AuthResolved(
                AuthStatus::Authenticated {
                    days_since_authorized: days,
                },
            )));
        }
        Ok(None) => state.auth_status = AuthStatus::LoggedOut,
        Err(err) => {
            state.auth_status = AuthStatus::LoggedOut;
            // Initial startup error event; channel is newly created with capacity 256.
            let _ = event_tx.try_send(AppEvent::action(Action::ErrorOccurred(err)));
        }
    }
}

async fn run_event_loop(
    io: (&mut TerminalGuard, &mut OsMediaControls),
    app: (&mut AppState, &mut mpsc::Receiver<AppEvent>),
    ctx: &mut EffectContext<'_>,
) -> Result<(), ApiError> {
    let (guard, media_controls) = io;
    let (state, event_rx) = app;
    let mut events = EventStream::new();
    let mut tick = tokio::time::interval(Duration::from_millis(125));
    let mut hit = HitMap::default();
    loop {
        guard
            .terminal_mut()
            .draw(|f| hit = crate::ui::draw(f, state))
            .map_err(|e| ApiError::PlayerUnavailable(format!("terminal draw failed: {e}")))?;
        media_controls.sync(&state.playback, state.now_ms);
        if state.should_quit {
            return Ok(());
        }
        tokio::select! {
            maybe_ev = events.next() => {
                if let Some(Ok(ev)) = maybe_ev && let Some(action) = translate_terminal_event(ev, state, &hit) {
                    if let Action::Resize { width, height } = action {
                        state.detected_orientation = detect_monitor_orientation(width, height);
                    }
                    dispatch_effects(reduce(state, action), ctx);
                }
            }
            _ = tick.tick() => {
                state.now_ms = now_unix_ms();
                dispatch_effects(reduce(state, Action::Tick { elapsed_ms: 0 }), ctx);
            }
            Some(app_ev) = event_rx.recv() => handle_app_event(app_ev, state, ctx),
        }
    }
}

fn handle_app_event(app_ev: AppEvent, state: &mut AppState, ctx: &mut EffectContext<'_>) {
    match app_ev {
        AppEvent::SoloistConnected(sp) => {
            ctx.player = Some(sp);
            ctx.last_soloist_err = None;
        }
        AppEvent::Action(action) => {
            if let Action::SoloistStatusUpdated(
                SoloistStatus::Error(ref msg) | SoloistStatus::Expired(ref msg),
            ) = *action
                && ctx.player.is_none()
            {
                ctx.last_soloist_err = Some(msg.clone());
            }
            dispatch_effects(reduce(state, *action), ctx);
        }
    }
}

fn abort_opt_task(slot: &mut Option<JoinHandle<()>>) {
    if let Some(handle) = slot.take() {
        handle.abort();
    }
}

fn detect_os_reduced_motion() -> bool {
    if let Ok(val) = std::env::var("REDUCED_MOTION") {
        let lower = val.trim().to_ascii_lowercase();
        if matches!(lower.as_str(), "1" | "true" | "yes" | "on") {
            return true;
        }
    }
    !system_prefers_animations()
}

fn build_initial_state(config: &AppConfig) -> AppState {
    let mut state = AppState {
        now_ms: now_unix_ms(),
        ..AppState::default()
    };
    let os_animated = !detect_os_reduced_motion();
    state.prefs.theme = ThemeKind::from_config(&config.ui.theme);
    state.prefs.no_color_locked = is_no_color_env();
    state.prefs.ascii_only = config.ui.ascii_only;
    state.prefs.record_style =
        RecordStyle::from_config(&config.ui.record_style, config.ui.ascii_only);
    state.prefs.toggles.os_default_animated = os_animated;
    state.prefs.animations = config.ui.animations.unwrap_or(os_animated);
    state.prefs.marquee = config.ui.marquee;
    state.prefs.show_queue_pane = config.ui.show_queue_pane;
    state.prefs.layout_orientation_mode =
        LayoutOrientationMode::from_config(&config.ui.layout_orientation);
    state.detected_orientation =
        detect_monitor_orientation(state.viewport_width, state.viewport_height);
    state.prefs.narrow_threshold = config.ui.narrow_threshold.max(72);
    state.prefs.toggles.mouse = config.ui.mouse;
    state.prefs.toggles.media_controls = config.ui.media_controls;
    state
        .prefs
        .soloist_mode
        .clone_from(&config.playback.soloist_mode);
    state.prefs.keybindings = config.keybindings.clone();
    state
}
