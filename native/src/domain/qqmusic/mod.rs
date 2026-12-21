use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

/// SMTC / WinRT `.get()` 可能挂死。超时后**绝不能再开一条新线程** ——
/// 旧实现每次 `on_worker` 都 `thread::spawn`，超时线程继续跑、2.5s 轮询再开一条，
/// 真机曾把 desk（连带 explorer 的 COM）堆到一万三千+ 线程。
static SMTC_WORKER_BUSY: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct QqmusicNowPlaying {
    pub active: bool,
    pub app_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// playing | paused | stopped | unknown
    pub status: String,
    pub artwork_path: Option<String>,
    pub can_play_pause: bool,
    pub can_next: bool,
    pub can_prev: bool,
    pub installed: bool,
    pub install_path: Option<String>,
    pub hint: String,
}

fn candidate_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut push = |p: PathBuf| {
        if p.exists() {
            out.push(p);
        }
    };
    if let Ok(pf) = std::env::var("ProgramFiles") {
        push(PathBuf::from(&pf).join(r"Tencent\QQMusic\QQMusic.exe"));
        push(PathBuf::from(&pf).join(r"Tencent\QQMusic\QQMusicApp.exe"));
    }
    if let Ok(pf86) = std::env::var("ProgramFiles(x86)") {
        push(PathBuf::from(&pf86).join(r"Tencent\QQMusic\QQMusic.exe"));
        push(PathBuf::from(&pf86).join(r"Tencent\QQMusic\QQMusicApp.exe"));
    }
    if let Some(local) = dirs::data_local_dir() {
        push(local.join(r"Programs\QQMusic\QQMusic.exe"));
        push(local.join(r"Tencent\QQMusic\QQMusic.exe"));
    }
    out
}

fn find_install() -> Option<PathBuf> {
    candidate_paths().into_iter().next()
}

fn artwork_cache_path() -> Result<PathBuf, String> {
    Ok(crate::paths::app_data_dir()?.join("qqmusic-art.bin"))
}

fn empty_np(hint: &str) -> QqmusicNowPlaying {
    let path = find_install();
    QqmusicNowPlaying {
        active: false,
        app_id: String::new(),
        title: String::new(),
        artist: String::new(),
        album: String::new(),
        status: "stopped".into(),
        artwork_path: None,
        can_play_pause: true,
        can_next: true,
        can_prev: true,
        installed: path.is_some(),
        install_path: path.map(|p| p.to_string_lossy().to_string()),
        hint: hint.into(),
    }
}

/// Never call WinRT `.get()` on the UI/IPC thread — it deadlocks and freezes the window.
///
/// Single-flight: at most one worker. On timeout the worker keeps running until
/// finished, but new callers get `None` instead of stacking abandoned threads.
fn on_worker<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
    timeout: Duration,
) -> Option<T> {
    if SMTC_WORKER_BUSY
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return None;
    }

    struct ClearBusy;
    impl Drop for ClearBusy {
        fn drop(&mut self) {
            SMTC_WORKER_BUSY.store(false, Ordering::SeqCst);
        }
    }

    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _clear = ClearBusy;
        let _ = tx.send(f());
    });
    rx.recv_timeout(timeout).ok()
}

#[cfg(windows)]
mod mediakey;
#[cfg(windows)]
#[cfg(windows)]
mod smtc;
#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::*;

pub async fn qqmusic_now_playing() -> QqmusicNowPlaying {
    #[cfg(windows)]
    {
        crate::compat::spawn_blocking(smtc::now_playing)
            .await
            .unwrap_or_else(|_| empty_np("读取失败"))
    }
    #[cfg(not(windows))]
    {
        empty_np("仅 Windows 支持")
    }
}

#[cfg(test)]
mod tests;
