use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicControl {
    Toggle,
    Next,
    Prev,
}

type SnapshotSink = Arc<dyn Fn(QqmusicNowPlaying) + Send + Sync>;

static LATEST: Mutex<Option<QqmusicNowPlaying>> = Mutex::new(None);
static SINK: Mutex<Option<SnapshotSink>> = Mutex::new(None);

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

/// Register the one consumer of SMTC snapshots (plugin layer). Called once at startup.
pub fn set_snapshot_sink(sink: impl Fn(QqmusicNowPlaying) + Send + Sync + 'static) {
    *SINK.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(sink));
}

/// Called on the SMTC worker thread. Dedupes identical snapshots and fans out
/// to the sink outside all locks. Returns whether the snapshot changed.
pub(crate) fn emit_snapshot(np: QqmusicNowPlaying) -> bool {
    {
        let mut g = LATEST.lock().unwrap_or_else(|e| e.into_inner());
        if g.as_ref() == Some(&np) {
            return false;
        }
        *g = Some(np.clone());
    }
    let sink = SINK.lock().ok().and_then(|g| g.clone());
    if let Some(f) = sink {
        f(np);
    }
    true
}

pub fn latest_snapshot() -> Option<QqmusicNowPlaying> {
    LATEST.lock().ok().and_then(|g| g.clone())
}

/// Idempotent: starts the event-driven SMTC worker on first call; afterwards
/// only retries manager startup if it never came up. Does not poll metadata.
pub fn music_watch() {
    #[cfg(windows)]
    smtc::ensure_listener();
}

/// Queue a transport command on the SMTC worker. Non-blocking; falls back to
/// the media key if the worker is unavailable.
pub fn control_music(cmd: MusicControl) -> Result<(), String> {
    #[cfg(windows)]
    {
        if smtc::submit_control(cmd).is_ok() {
            return Ok(());
        }
        match cmd {
            MusicControl::Toggle => mediakey::toggle(),
            MusicControl::Next => mediakey::next(),
            MusicControl::Prev => mediakey::prev(),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
        Err("仅 Windows".into())
    }
}

#[cfg(windows)]
mod mediakey;
#[cfg(windows)]
mod smtc;
#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::*;

pub async fn qqmusic_now_playing() -> QqmusicNowPlaying {
    #[cfg(windows)]
    {
        latest_snapshot().unwrap_or_else(|| empty_np("连接 QQ 音乐中…"))
    }
    #[cfg(not(windows))]
    {
        empty_np("仅 Windows 支持")
    }
}

#[cfg(test)]
mod tests;
