use std::process::{Child, Command};
use std::time::{Duration, Instant};

const TERM_GRACE_MS: u64 = 500;
const TERM_POLL_MS: u64 = 25;

pub fn is_pid_alive(pid: u32) -> bool {
    let Ok(pid_i32) = i32::try_from(pid) else {
        return false;
    };
    if pid_i32 <= 0 {
        return false;
    }
    #[expect(unsafe_code, reason = "POSIX kill(pid, 0) liveness probe")]
    // SAFETY: Signal 0 performs no delivery and `pid_i32` is strictly positive.
    unsafe {
        libc::kill(pid_i32, 0) == 0
    }
}

pub fn terminate_graceful(child: &mut Child) {
    if let Ok(pid_i32) = i32::try_from(child.id())
        && pid_i32 > 0
    {
        #[expect(unsafe_code, reason = "Send SIGTERM to managed Soloist child on macOS")]
        // SAFETY: `pid_i32` is our own spawned child process and strictly positive.
        unsafe {
            libc::kill(pid_i32, libc::SIGTERM);
        }
    }
    let deadline = Instant::now() + Duration::from_millis(TERM_GRACE_MS);
    while Instant::now() < deadline {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        std::thread::sleep(Duration::from_millis(TERM_POLL_MS));
    }
    // Child ignored SIGTERM past 500 ms; force-kill and reap to prevent orphans.
    let _ = child.kill();
    // Reap exit status after SIGKILL; ignore if already reaped.
    let _ = child.wait();
}

#[cfg(target_os = "linux")]
pub fn configure_linux_parent_death(cmd: &mut Command) {
    use std::os::unix::process::CommandExt;
    #[expect(
        unsafe_code,
        reason = "Set process group and PR_SET_PDEATHSIG on Linux"
    )]
    // SAFETY: Only async-signal-safe libc calls are executed in `pre_exec`.
    unsafe {
        cmd.pre_exec(|| {
            libc::setpgid(0, 0);
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
}
