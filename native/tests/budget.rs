//! S0 budget probes against the isolated `desk-native` bin, never the user's desk.exe.

#![cfg(windows)]

use desk_native::host::budget::{
    cpu_one_core_pct, sample_pid, CPU_BUDGET_ONE_CORE_PCT, IDLE_PRIVATE_WS_BYTES,
};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};
use tempfile::TempDir;

fn exclusive() -> MutexGuard<'static, ()> {
    static M: Mutex<()> = Mutex::new(());
    M.lock().unwrap()
}

struct Preview {
    child: Child,
    _dir: TempDir,
}

impl Preview {
    fn spawn() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let child = Command::new(env!("CARGO_BIN_EXE_desk-native"))
            .arg("--data-dir")
            .arg(dir.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn desk-native");
        thread::sleep(Duration::from_millis(400));
        Self { child, _dir: dir }
    }

    fn pid(&self) -> u32 {
        self.child.id()
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn no_msedgewebview2_children() {
    let _g = exclusive();
    let preview = Preview::spawn();
    thread::sleep(Duration::from_secs(2));
    let sample = sample_pid(preview.pid()).expect("sample");
    assert_eq!(
        sample.webview2_children, 0,
        "native shell must not start WebView2"
    );
}

#[test]
fn idle_private_ws_under_40mb() {
    let _g = exclusive();
    if cfg!(debug_assertions) {
        eprintln!("skip WS budget in debug; run `cargo test --release --test budget`");
        return;
    }
    let preview = Preview::spawn();
    thread::sleep(Duration::from_secs(10));
    let sample = sample_pid(preview.pid()).expect("sample");
    assert!(
        sample.private_ws <= IDLE_PRIVATE_WS_BYTES,
        "private WS {} > 40MB",
        sample.private_ws
    );
}

#[test]
fn idle_cpu_under_one_tenth_baseline() {
    let _g = exclusive();
    if cfg!(debug_assertions) {
        eprintln!("skip CPU budget in debug; run `cargo test --release --test budget`");
        return;
    }
    let preview = Preview::spawn();
    thread::sleep(Duration::from_secs(2));
    let a = sample_pid(preview.pid()).expect("sample a");
    let wall = Instant::now();
    thread::sleep(Duration::from_secs(4));
    let b = sample_pid(preview.pid()).expect("sample b");
    let pct = cpu_one_core_pct(b.cpu_100ns.saturating_sub(a.cpu_100ns), wall.elapsed());
    assert!(
        pct <= CPU_BUDGET_ONE_CORE_PCT + 0.05,
        "idle CPU {pct:.3}% of one core > budget {CPU_BUDGET_ONE_CORE_PCT:.3}%"
    );
}
