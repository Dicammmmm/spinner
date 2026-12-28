use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const SHELL_EXECUTE_SUCCESS_MIN: usize = 33;

pub fn open_url(url: &str) -> Result<(), String> {
    let op: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
    let target: Vec<u16> = OsStr::new(url).encode_wide().chain(Some(0)).collect();
    #[expect(
        unsafe_code,
        reason = "Launch validated browser URL via Win32 ShellExecuteW"
    )]
    // SAFETY: Both `op` and `target` are null-terminated UTF-16 buffers that outlive the call.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    let code = result.addr();
    if code < SHELL_EXECUTE_SUCCESS_MIN {
        return Err(format!("ShellExecuteW failed with code {code}"));
    }
    Ok(())
}
