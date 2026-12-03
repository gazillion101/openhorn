//! Give the audio thread real-time scheduling on Linux, through the system's RealtimeKit service.
//! Without it the audio callback is an ordinary desktop thread and any busy program can delay it (clicks).
//! No extra crates: the thread is found by name under /proc and the request is made with `prlimit` and `busctl`.
use std::process::Command;

/// Promote the thread named `thread_name` (cpal's ALSA thread is "cpal_alsa_out"). Returns a line for the status bar.
pub fn promote(thread_name: &str, priority: u32) -> String {
    let pid = std::process::id();
    // RealtimeKit refuses a process that has no CPU-time limit for its real-time threads.
    let _ = Command::new("prlimit").arg(format!("--pid={pid}")).arg("--rttime=150000:150000").status();
    for _ in 0..40 {
        if let Some(tid) = find_thread(thread_name) {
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
