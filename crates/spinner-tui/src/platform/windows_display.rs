use std::mem::size_of;

use spinner_core::state::DetectedOrientation;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
};

pub fn system_prefers_animations() -> bool {
    let mut enabled: i32 = 1;
    let enabled_ptr: *mut i32 = &mut enabled;
    #[expect(unsafe_code, reason = "Query Windows client-area animation preference")]
    // SAFETY: `enabled_ptr` points to a valid stack `i32` for the duration of the call.
    let spi_result = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(enabled_ptr.cast()),
            Default::default(),
        )
    };
    if spi_result.is_ok() {
        enabled != 0
    } else {
        true
    }
}

pub fn detect_monitor_orientation() -> Option<DetectedOrientation> {
    let cb_size = u32::try_from(size_of::<MONITORINFO>()).ok()?;
    #[expect(
        unsafe_code,
        reason = "Read monitor geometry of foreground Win32 window"
    )]
    // SAFETY: Read-only Win32 queries with initialized `MONITORINFO` and verified `cbSize`.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            return None;
        }
        let hmonitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if hmonitor.is_invalid() {
            return None;
        }
        let mut info = MONITORINFO {
            cbSize: cb_size,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmonitor, &mut info).as_bool() {
            return None;
        }
        let width = info.rcMonitor.right - info.rcMonitor.left;
        let height = info.rcMonitor.bottom - info.rcMonitor.top;
        if width <= 0 || height <= 0 {
            return None;
        }
        Some(if height > width {
            DetectedOrientation::Vertical
        } else {
            DetectedOrientation::Horizontal
        })
    }
}
