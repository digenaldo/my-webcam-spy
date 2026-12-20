//! Make spawned helper processes die together with this one, so the webcam is
//! never left on by an orphaned ffmpeg after the parent exits or is killed.

use std::process::Command;

/// Arrange for `cmd`'s child to be killed if this process dies.
///
/// On Linux this uses `PR_SET_PDEATHSIG`, which covers even `SIGKILL` of the
/// parent (which no signal handler can catch). On other platforms the signal
/// handler installed in `main` performs the cleanup on normal termination.
pub fn die_with_parent(cmd: &mut Command) {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        // Safety: the closure runs in the forked child before exec and only
        // calls the async-signal-safe `prctl`.
        unsafe {
            cmd.pre_exec(|| {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = cmd;
    }
}

/// Whether a process with the given pid currently exists. Used to decide
/// whether a leftover temp directory belongs to a dead instance. On non-unix
/// platforms it conservatively returns `true` (never sweep another dir).
#[cfg(unix)]
pub fn process_alive(pid: i32) -> bool {
    // kill(pid, 0) performs error checking without sending a signal.
    let rc = unsafe { libc::kill(pid, 0) };
    rc == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(not(unix))]
pub fn process_alive(_pid: i32) -> bool {
    true
}
