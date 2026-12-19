//! Give the audio thread real-time scheduling on Linux, through the system's RealtimeKit service.
//! Without it the audio callback is an ordinary desktop thread and any busy program can delay it (clicks).
//! No extra crates: the thread is found by name under /proc and the request is made with `prlimit` and `busctl`.
use std::sync::atomic::AtomicBool;

/// The audio thread overran its real-time allowance and was put back to ordinary scheduling.
pub static DEMOTED: AtomicBool = AtomicBool::new(false);

/// Linux only: elsewhere the sound system gives the audio thread its priority itself, and `promote` does nothing.
#[cfg(target_os = "linux")]
mod linux {
    use super::DEMOTED;
    use std::process::Command;
    use std::sync::atomic::{AtomicI32, Ordering};

    static AUDIO_TID: AtomicI32 = AtomicI32::new(0);

    /// SIGXCPU: the audio thread has run for 100 ms without a pause (it cannot keep up: the machine is saturated, or a
    /// horn is too heavy for it). It goes back to ordinary scheduling and the sound may click; before, with the hard limit
    /// equal to the soft one, the kernel killed the whole program at that point without a word (2026-12-18).
    extern "C" fn on_xcpu(_: libc::c_int) {
        let p = libc::sched_param { sched_priority: 0 };
        // RealtimeKit sets the reset-on-fork flag and the kernel refuses (EPERM) a request that drops it
        let r = unsafe { libc::sched_setscheduler(AUDIO_TID.load(Ordering::Relaxed), libc::SCHED_OTHER | libc::SCHED_RESET_ON_FORK, &p) };
        if r != 0 {
            let e = unsafe { *libc::__errno_location() };
            let m = [b'a', b'u', b'd', b'i', b'o', b':', b' ', b'e', b'r', b'r', b'n', b'o', b' ', b'0' + (e / 10) as u8, b'0' + (e % 10) as u8, b'\n'];
            unsafe { libc::write(2, m.as_ptr() as *const libc::c_void, m.len()) };
        }
        DEMOTED.store(true, Ordering::Relaxed);
        let m = b"audio: thread overran its real-time allowance; back to ordinary scheduling\n";
        unsafe { libc::write(2, m.as_ptr() as *const libc::c_void, m.len()) };
    }

    /// Promote the thread named `thread_name` (cpal's ALSA thread is "cpal_alsa_out"). Returns a line for the status bar.
    pub fn promote(thread_name: &str, priority: u32) -> String {
        let pid = std::process::id();
        // RealtimeKit refuses a process that has no CPU-time limit for its real-time threads.
        // (soft 100 ms: SIGXCPU, handled above; hard 200 ms, the most RealtimeKit allows: the kernel kills)
        unsafe { libc::signal(libc::SIGXCPU, on_xcpu as extern "C" fn(libc::c_int) as libc::sighandler_t) };
        let _ = Command::new("prlimit").arg(format!("--pid={pid}")).arg("--rttime=100000:200000").status();
        for _ in 0..40 {
            if let Some(tid) = find_thread(thread_name) {
                AUDIO_TID.store(tid as i32, Ordering::Relaxed);
                let out = Command::new("busctl")
                    .args(["call", "--system", "org.freedesktop.RealtimeKit1", "/org/freedesktop/RealtimeKit1",
                           "org.freedesktop.RealtimeKit1", "MakeThreadRealtimeWithPID", "ttu"])
                    .arg(pid.to_string()).arg(tid.to_string()).arg(priority.to_string()).output();
                return match out {
                    Ok(o) if o.status.success() => format!("audio thread real-time (priority {priority})"),
                    Ok(o) => format!("audio thread NOT real-time: {}", String::from_utf8_lossy(&o.stderr).trim()),
                    Err(e) => format!("audio thread NOT real-time: {e}"),
                };
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        format!("audio thread NOT real-time: no thread named {thread_name}")
    }

    fn find_thread(name: &str) -> Option<u32> {
        for e in std::fs::read_dir("/proc/self/task").ok()?.flatten() {
            if std::fs::read_to_string(e.path().join("comm")).map(|c| c.trim() == name).unwrap_or(false) {
                return e.file_name().to_str()?.parse().ok();
            }
        }
        None
    }
}
#[cfg(target_os = "linux")]
pub use linux::promote;

/// Not Linux: nothing to do.
#[cfg(not(target_os = "linux"))]
pub fn promote(_thread_name: &str, _priority: u32) -> String { String::new() }
