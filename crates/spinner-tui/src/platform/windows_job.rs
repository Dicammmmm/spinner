use std::mem::size_of;
use std::os::windows::io::AsRawHandle;
use std::process::Child;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, STILL_ACTIVE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

pub struct JobObjectHandle(HANDLE);

#[expect(
    unsafe_code,
    reason = "Win32 Job Object handles are kernel-reference-counted and thread-safe"
)]
// SAFETY: A Win32 Job Object HANDLE may be transferred across threads.
unsafe impl Send for JobObjectHandle {}

#[expect(
    unsafe_code,
    reason = "Win32 Job Object handles are kernel-reference-counted and thread-safe"
)]
// SAFETY: The HANDLE is never mutated except on Drop with exclusive `&mut self`.
unsafe impl Sync for JobObjectHandle {}

impl Drop for JobObjectHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            #[expect(unsafe_code, reason = "Close owned Win32 Job Object handle on Drop")]
            // SAFETY: `self.0` is a valid owned handle returned by CreateJobObjectW.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

pub fn bind_child_to_kill_on_close_job(child: &Child) -> Option<JobObjectHandle> {
    let Ok(info_len) = u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>()) else {
        return None;
    };
    #[expect(
        unsafe_code,
        reason = "Create and configure Win32 kill-on-close Job Object"
    )]
    // SAFETY: Standard Win32 Job Object setup with zeroed struct and verified byte length.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return None;
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let info_ptr: *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION = &info;
        let set_ok = SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            info_ptr.cast(),
            info_len,
        );
        if set_ok == 0 {
            CloseHandle(job);
            return None;
        }
        if AssignProcessToJobObject(job, child.as_raw_handle()) == 0 {
            CloseHandle(job);
            return None;
        }
        Some(JobObjectHandle(job))
    }
}

pub fn is_pid_alive(pid: u32) -> bool {
    #[expect(unsafe_code, reason = "Query Win32 process exit code for PID liveness")]
    // SAFETY: OpenProcess handle is checked for null and always closed before return.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut exit_code: u32 = 0;
        let ok = GetExitCodeProcess(handle, &mut exit_code);
        CloseHandle(handle);
        ok != 0 && u32::try_from(STILL_ACTIVE).is_ok_and(|active| exit_code == active)
    }
}
