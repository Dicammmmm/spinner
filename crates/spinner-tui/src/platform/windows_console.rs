use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::System::Console::{
    ENABLE_VIRTUAL_TERMINAL_PROCESSING, GetConsoleMode, GetStdHandle, STD_OUTPUT_HANDLE,
    SetConsoleCP, SetConsoleMode, SetConsoleOutputCP,
};
use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

pub const APP_USER_MODEL_ID: &str = "Spinner.SpotifyTui";
const CP_UTF8: u32 = 65001;

pub fn set_process_app_user_model_id() {
    let mut wide: Vec<u16> = APP_USER_MODEL_ID.encode_utf16().collect();
    wide.push(0);
    #[expect(
        unsafe_code,
        reason = "Assign explicit Windows AppUserModelID for separate taskbar grouping"
    )]
    // SAFETY: `wide` is a valid NUL-terminated UTF-16 string alive for the call.
    let _hr = unsafe { SetCurrentProcessExplicitAppUserModelID(wide.as_ptr()) };
}

pub fn init_console_vt_and_utf8() {
    #[expect(
        unsafe_code,
        reason = "Enable UTF-8 codepage and VT TrueColor processing on Windows console host"
    )]
    // SAFETY: Standard Win32 console API calls with validated stdout handle.
    unsafe {
        let _ = SetConsoleOutputCP(CP_UTF8);
        let _ = SetConsoleCP(CP_UTF8);
        let handle = GetStdHandle(STD_OUTPUT_HANDLE);
        if !handle.is_null() && handle != INVALID_HANDLE_VALUE {
            let mut mode: u32 = 0;
            if GetConsoleMode(handle, &mut mode) != 0 {
                let _ = SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
            }
        }
    }
}
