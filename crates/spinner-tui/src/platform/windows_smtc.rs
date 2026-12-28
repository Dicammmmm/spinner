use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use tokio::sync::mpsc;
use windows::Media::Playback::MediaPlayer;
use windows::Media::SystemMediaTransportControls;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::{
    ISystemMediaTransportControlsInterop, RO_INIT_SINGLETHREADED, RoInitialize, RoUninitialize,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, MSG,
    PostMessageW, RegisterClassW, TranslateMessage, WM_APP, WM_QUIT, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};
use windows::core::{HSTRING, PCWSTR};

use crate::media_controls::{MediaControlEvent, MediaControlSnapshot};
use crate::platform::windows_smtc_events::{
    apply_snapshot, enable_smtc_controls, register_smtc_handlers, unregister_smtc_handlers,
};

const WM_SYNC_SMTC: u32 = WM_APP + 1;
const SMTC_STARTUP_TIMEOUT: Duration = Duration::from_secs(2);

pub struct WindowsSmtcHandle {
    hwnd: usize,
    pending: Arc<Mutex<Option<MediaControlSnapshot>>>,
    thread: Option<JoinHandle<()>>,
}

impl WindowsSmtcHandle {
    pub fn spawn(event_tx: mpsc::Sender<MediaControlEvent>) -> Result<Self, String> {
        let pending: Arc<Mutex<Option<MediaControlSnapshot>>> = Arc::new(Mutex::new(None));
        let pending_thread = Arc::clone(&pending);
        let (init_tx, init_rx) = std::sync::mpsc::channel::<Result<usize, String>>();
        let thread = thread::Builder::new()
            .name("spinner-smtc".to_string())
            .spawn(move || {
                if let Err(err) = run_smtc_thread(event_tx, pending_thread, &init_tx) {
                    // Best-effort startup error handoff; receiver may have timed out.
                    let _ = init_tx.send(Err(err));
                }
            })
            .map_err(|e| format!("failed to spawn SMTC thread: {e}"))?;
        let hwnd = init_rx
            .recv_timeout(SMTC_STARTUP_TIMEOUT)
            .map_err(|_| "SMTC thread timed out or exited during startup".to_string())??;
        Ok(Self {
            hwnd,
            pending,
            thread: Some(thread),
        })
    }

    pub fn push(&self, snapshot: MediaControlSnapshot) {
        if let Ok(mut guard) = self.pending.lock() {
            *guard = Some(snapshot);
        }
        #[expect(unsafe_code, reason = "Notify hidden SMTC Win32 message loop")]
        // SAFETY: `self.hwnd` is owned by the live SMTC worker thread until Drop posts WM_QUIT.
        unsafe {
            // Wakeup notification is best-effort; latest snapshot remains in `pending`.
            let _ = PostMessageW(
                Some(HWND(std::ptr::without_provenance_mut(self.hwnd))),
                WM_SYNC_SMTC,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

impl Drop for WindowsSmtcHandle {
    fn drop(&mut self) {
        #[expect(unsafe_code, reason = "Post WM_QUIT to hidden SMTC Win32 message loop")]
        // SAFETY: Posting WM_QUIT to our own hidden window cleanly terminates its loop.
        unsafe {
            // Thread may already have exited; join below handles cleanup.
            let _ = PostMessageW(
                Some(HWND(std::ptr::without_provenance_mut(self.hwnd))),
                WM_QUIT,
                WPARAM(0),
                LPARAM(0),
            );
        }
        if let Some(handle) = self.thread.take() {
            // Ignore panic payload from exiting background media thread during teardown.
            let _ = handle.join();
        }
    }
}

#[expect(unsafe_code, reason = "Win32 window procedure callback")]
unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Standard forwarding to DefWindowProcW for an inert hidden message window.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn create_hidden_hwnd() -> Result<HWND, String> {
    #[expect(unsafe_code, reason = "Create hidden Win32 HWND for SMTC interop")]
    // SAFETY: Class name and title HSTRINGs outlive RegisterClassW and CreateWindowExW calls.
    unsafe {
        let class_name = HSTRING::from("SpinnerSmtcHiddenWindow");
        let window_title = HSTRING::from("spinner");
        let hinstance =
            GetModuleHandleW(None).map_err(|e| format!("GetModuleHandleW failed: {e}"))?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        // Returns 0 if already registered in this process; reuse is safe.
        let _ = RegisterClassW(&wc);
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(window_title.as_ptr()),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinstance.into()),
            None,
        )
        .map_err(|e| format!("CreateWindowExW failed: {e}"))
    }
}

fn acquire_smtc(hwnd: HWND) -> Result<(SystemMediaTransportControls, Option<MediaPlayer>), String> {
    #[expect(
        unsafe_code,
        reason = "Query WinRT ISystemMediaTransportControlsInterop factory"
    )]
    // SAFETY: `hwnd` is a valid hidden window owned by this thread.
    let interop = unsafe {
        windows::core::factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()
            .and_then(|f| f.GetForWindow::<SystemMediaTransportControls>(hwnd))
    };
    if let Ok(smtc) = interop {
        return Ok((smtc, None));
    }
    let player = MediaPlayer::new().map_err(|e| format!("MediaPlayer::new failed: {e}"))?;
    if let Ok(cm) = player.CommandManager() {
        // Fallback player disables auto-commands; failure is non-fatal.
        let _ = cm.SetIsEnabled(false);
    }
    let smtc = player
        .SystemMediaTransportControls()
        .map_err(|e| format!("SystemMediaTransportControls failed: {e}"))?;
    Ok((smtc, Some(player)))
}

fn run_smtc_thread(
    event_tx: mpsc::Sender<MediaControlEvent>,
    pending: Arc<Mutex<Option<MediaControlSnapshot>>>,
    init_tx: &std::sync::mpsc::Sender<Result<usize, String>>,
) -> Result<(), String> {
    #[expect(unsafe_code, reason = "Initialize WinRT STA apartment for SMTC thread")]
    // SAFETY: Paired with RoUninitialize on every exit path of this thread.
    unsafe {
        // S_FALSE (already initialized) is benign on WinRT apartment startup.
        let _ = RoInitialize(RO_INIT_SINGLETHREADED);
    }
    let hwnd = create_hidden_hwnd().inspect_err(|_| {
        #[expect(unsafe_code, reason = "Uninitialize WinRT STA apartment on error")]
        // SAFETY: Balances RoInitialize above.
        unsafe {
            RoUninitialize()
        };
    })?;
    let (smtc, _keep_alive) = acquire_smtc(hwnd).inspect_err(|_| {
        #[expect(
            unsafe_code,
            reason = "Clean up hidden HWND and WinRT apartment on error"
        )]
        // SAFETY: Balances CreateWindowExW and RoInitialize above.
        unsafe {
            // Best-effort destroy during error cleanup.
            let _ = DestroyWindow(hwnd);
            RoUninitialize();
        }
    })?;
    enable_smtc_controls(&smtc);
    let tokens = register_smtc_handlers(&smtc, event_tx);
    // Receiver may have timed out; ignore send failure and exit cleanly if so.
    let _ = init_tx.send(Ok(hwnd.0.addr()));
    pump_messages(&smtc, &pending);
    unregister_smtc_handlers(&smtc, tokens);
    // Disable SMTC controls during teardown.
    let _ = smtc.SetIsEnabled(false);
    #[expect(unsafe_code, reason = "Destroy hidden HWND and uninitialize WinRT STA")]
    // SAFETY: Balances CreateWindowExW and RoInitialize on normal exit.
    unsafe {
        // Best-effort destroy during thread exit.
        let _ = DestroyWindow(hwnd);
        RoUninitialize();
    }
    Ok(())
}

fn pump_messages(
    smtc: &SystemMediaTransportControls,
    pending: &Arc<Mutex<Option<MediaControlSnapshot>>>,
) {
    let mut msg = MSG::default();
    loop {
        #[expect(unsafe_code, reason = "Pump Win32 message queue on SMTC thread")]
        // SAFETY: `msg` is a valid mutable stack MSG owned by this thread.
        let ret = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if ret.0 <= 0 {
            break;
        }
        if msg.message == WM_SYNC_SMTC {
            if let Some(snap) = pending.lock().ok().and_then(|mut g| g.take()) {
                apply_snapshot(smtc, &snap);
            }
        } else {
            #[expect(
                unsafe_code,
                reason = "Dispatch standard Win32 messages on SMTC thread"
            )]
            // SAFETY: `msg` was just populated by GetMessageW.
            unsafe {
                // Standard message translation; return value indicates char mapping only.
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
