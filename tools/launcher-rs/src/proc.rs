//! Runs an executable with an argument list (no shell), hidden console, captured output, timeout.

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Set when the launcher is closing: running operations stop at the next check.
pub static CANCEL: AtomicBool = AtomicBool::new(false);

#[derive(Debug)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(tr!("취소됨", "cancelled"))
    }
}

pub fn cancelled() -> bool {
    CANCEL.load(Ordering::Relaxed)
}

/// Sleeps in small steps; returns Err when the launcher is closing.
pub fn sleep(d: Duration) -> Result<(), Cancelled> {
    let end = Instant::now() + d;
    loop {
        if cancelled() {
            return Err(Cancelled);
        }
        let now = Instant::now();
        if now >= end {
            return Ok(());
        }
        std::thread::sleep((end - now).min(Duration::from_millis(100)));
    }
}

#[derive(Debug, Clone, Default)]
pub struct ProcResult {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

impl ProcResult {
    pub fn out(&self) -> &str {
        self.stdout.trim()
    }
    pub fn all(&self) -> String {
        format!("{}{}", self.stdout, self.stderr).trim().to_string()
    }
}

fn reader<R: Read + Send + 'static>(mut r: R) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = r.read_to_end(&mut buf);
        let _ = tx.send(buf);
    });
    rx
}

/// Runs `exe args...`. `kill_on_timeout = false` leaves the process running after the timeout.
pub fn run(exe: &Path, args: &[&str], timeout: Duration, kill_on_timeout: bool) -> Result<ProcResult, String> {
    if cancelled() {
        return Err(Cancelled.to_string());
    }
    let mut child = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| trf!("{} 실행 실패: {e}", "could not run {}: {e}", exe.display()))?;
    let out_rx = reader(child.stdout.take().unwrap());
    let err_rx = reader(child.stderr.take().unwrap());

    let start = Instant::now();
    let mut timed_out = false;
    let mut code = -1;
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                code = st.code().unwrap_or(-1);
                break;
            }
            Ok(None) => {}
            Err(_) => break,
        }
        if cancelled() {
            let _ = child.kill();
            return Err(Cancelled.to_string());
        }
        if start.elapsed() >= timeout {
            timed_out = true;
            if kill_on_timeout {
                let _ = child.kill();
                let _ = child.wait();
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    // A child that inherited the pipes (e.g. the adb server daemon) can keep them open:
    // give the readers a short grace period instead of waiting for EOF forever.
    let grace = if timed_out { Duration::from_millis(200) } else { Duration::from_millis(1500) };
    let deadline = Instant::now() + grace;
    let take = |rx: &mpsc::Receiver<Vec<u8>>| {
        let left = deadline.saturating_duration_since(Instant::now());
        rx.recv_timeout(left).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
    };
    let stdout = take(&out_rx);
    let stderr = take(&err_rx);
    Ok(ProcResult { code, stdout, stderr, timed_out })
}

/// Starts a program without waiting (explorer, browser hand-off).
pub fn spawn_detached(exe: &str, args: &[&str]) {
    let _ = Command::new(exe).args(args).creation_flags(CREATE_NO_WINDOW).spawn();
}
