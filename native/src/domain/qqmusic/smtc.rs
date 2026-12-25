#![cfg(windows)]
use super::*;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Foundation::{EventRegistrationToken, TypedEventHandler};
use windows::Media::Control::{
    CurrentSessionChangedEventArgs, GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus, MediaPropertiesChangedEventArgs,
    PlaybackInfoChangedEventArgs, SessionsChangedEventArgs,
};
use windows::Storage::Streams::{Buffer, InputStreamOptions};

/// After a transport click or a metadata event, re-read a couple of times:
/// QQ Music publishes the new title before the cover thumbnail is ready.
const EVENT_REFRESH_GAPS_MS: &[u64] = &[350, 900, 1800];
const CONTROL_REFRESH_GAPS_MS: &[u64] = &[250, 600, 1200];

#[derive(Clone, Copy)]
enum Cmd {
    /// An SMTC event fired (coalesced by `EVENTS`).
    Event,
    /// Ensure the listener/manager exists; retries a failed startup. No read
    /// when already subscribed.
    Ensure,
    Control(MusicControl),
}

/// Event callbacks can fire in bursts. Keep at most one queued wake-up: the
/// worker clears the flag before reading, so an event during a read queues one
/// more.
struct EventCoalescer {
    queued: AtomicBool,
}

impl EventCoalescer {
    const fn new() -> Self {
        Self {
            queued: AtomicBool::new(false),
        }
    }

    /// True when the caller should enqueue one `Cmd::Event`.
    fn trigger(&self) -> bool {
        !self.queued.swap(true, Ordering::SeqCst)
    }

    fn drain(&self) {
        self.queued.store(false, Ordering::SeqCst);
    }
}

static EVENTS: EventCoalescer = EventCoalescer::new();
static LISTENER_READY: AtomicBool = AtomicBool::new(false);
static WORKER: Mutex<Option<Sender<Cmd>>> = Mutex::new(None);

fn signal_event() {
    if !EVENTS.trigger() {
        return;
    }
    if !send_cmd(Cmd::Event) {
        EVENTS.drain();
    }
}

fn send_cmd(cmd: Cmd) -> bool {
    let mut g = WORKER.lock().unwrap_or_else(|e| e.into_inner());
    for _ in 0..2 {
        if g.is_none() {
            let (tx, rx) = mpsc::channel();
            match std::thread::Builder::new()
                .name("smtc-worker".into())
                .spawn(move || worker_main(rx))
            {
                Ok(_) => *g = Some(tx),
                Err(_) => return false,
            }
        }
        if let Some(tx) = g.as_ref() {
            if tx.send(cmd).is_ok() {
                return true;
            }
        }
        *g = None;
    }
    false
}

pub fn ensure_listener() {
    // Healthy listener: no wake at all. Only start it, or retry a startup
    // that failed to obtain the SMTC manager.
    if LISTENER_READY.load(Ordering::SeqCst) {
        return;
    }
    let _ = send_cmd(Cmd::Ensure);
}

pub fn submit_control(cmd: MusicControl) -> Result<(), String> {
    if send_cmd(Cmd::Control(cmd)) {
        Ok(())
    } else {
        Err("SMTC 线程不可用".into())
    }
}

fn schedule_followups(queue: &mut VecDeque<Instant>, now: Instant, gaps: &[u64]) {
    queue.clear();
    for &gap in gaps {
        queue.push_back(now + Duration::from_millis(gap));
    }
}

struct WorkerAlive;

impl Drop for WorkerAlive {
    fn drop(&mut self) {
        // If the worker ever dies (panic), let the next lifecycle tick restart it.
        LISTENER_READY.store(false, Ordering::SeqCst);
    }
}

fn worker_main(rx: Receiver<Cmd>) {
    // Single long-lived worker: all `.get()`, event subscription, and control
    // calls stay on this MTA thread. No per-refresh / per-click threads.
    let _alive = WorkerAlive;
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        );
    }
    let mut state = SmtcState::default();
    state.ensure_manager();
    state.sync_session();
    state.refresh_and_emit();
    let mut followups: VecDeque<Instant> = VecDeque::new();

    loop {
        let cmd = match followups.front().copied() {
            Some(deadline) => {
                let wait = deadline.saturating_duration_since(Instant::now());
                match rx.recv_timeout(wait) {
                    Ok(cmd) => Some(cmd),
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        followups.pop_front();
                        None
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
            }
            None => match rx.recv() {
                Ok(cmd) => Some(cmd),
                Err(_) => return,
            },
        };
        match cmd {
            Some(Cmd::Event) => {
                EVENTS.drain();
                state.ensure_manager();
                state.sync_session();
                if state.refresh_and_emit() {
                    schedule_followups(&mut followups, Instant::now(), EVENT_REFRESH_GAPS_MS);
                }
            }
            Some(Cmd::Ensure) => {
                if state.manager.is_none() {
                    state.ensure_manager();
                    state.sync_session();
                    state.refresh_and_emit();
                }
            }
            Some(Cmd::Control(cmd)) => {
                state.ensure_manager();
                state.run_control(cmd);
                state.sync_session();
                state.refresh_and_emit();
                schedule_followups(&mut followups, Instant::now(), CONTROL_REFRESH_GAPS_MS);
            }
            None => {
                state.sync_session();
                state.refresh_and_emit();
            }
        }
    }
}

#[derive(Default)]
struct SmtcState {
    manager: Option<GlobalSystemMediaTransportControlsSessionManager>,
    /// Manager-level tokens live for the worker's lifetime; the manager object
    /// is also kept alive in `manager` so the callbacks stay registered.
    _manager_tokens: Vec<EventRegistrationToken>,
    sub: Option<SessionSub>,
}

struct SessionSub {
    session: GlobalSystemMediaTransportControlsSession,
    media: EventRegistrationToken,
    playback: EventRegistrationToken,
}

impl Drop for SessionSub {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.media);
        let _ = self.session.RemovePlaybackInfoChanged(self.playback);
    }
}

impl SmtcState {
    fn ensure_manager(&mut self) {
        if self.manager.is_some() {
            return;
        }
        let manager = match GlobalSystemMediaTransportControlsSessionManager::RequestAsync() {
            Ok(op) => match op.get() {
                Ok(m) => m,
                Err(_) => return,
            },
            Err(_) => return,
        };
        let mut tokens = Vec::new();
        let sessions_h = TypedEventHandler::<
            GlobalSystemMediaTransportControlsSessionManager,
            SessionsChangedEventArgs,
        >::new(|_, _| {
            signal_event();
            Ok(())
        });
        if let Ok(t) = manager.SessionsChanged(&sessions_h) {
            tokens.push(t);
        }
        let current_h = TypedEventHandler::<
            GlobalSystemMediaTransportControlsSessionManager,
            CurrentSessionChangedEventArgs,
        >::new(|_, _| {
            signal_event();
            Ok(())
        });
        if let Ok(t) = manager.CurrentSessionChanged(&current_h) {
            tokens.push(t);
        }
        self._manager_tokens = tokens;
        self.manager = Some(manager);
        LISTENER_READY.store(true, Ordering::SeqCst);
    }

    /// Re-pick the QQ session and move event subscriptions when it changes.
    fn sync_session(&mut self) {
        let picked = self
            .manager
            .as_ref()
            .and_then(|m| pick_session(m).ok().flatten());
        let same = match (&self.sub, &picked) {
            (Some(s), Some(p)) => s.session == *p,
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        // Drop unsubscribes the old session's handlers (see `Drop for SessionSub`).
        self.sub = None;
        if let Some(session) = picked {
            self.sub = subscribe_session(session);
        }
    }

    fn ensure_playing(&self) -> Result<(), String> {
        let Some(sub) = self.sub.as_ref() else {
            return Err("无 QQ 音乐媒体会话".into());
        };
        let playing = sub
            .session
            .GetPlaybackInfo()
            .ok()
            .and_then(|info| info.PlaybackStatus().ok())
            .is_some_and(|st| {
                matches!(
                    st,
                    GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing
                )
            });
        if playing {
            return Ok(());
        }
        let _ = sub
            .session
            .TryPlayAsync()
            .map_err(|e| e.to_string())?
            .get()
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn run_control(&mut self, cmd: MusicControl) {
        let cold = match super::win::ensure_ready_for_control() {
            Ok(c) => c,
            Err(_) => {
                let _ = fallback_mediakey(cmd);
                return;
            }
        };
        if cold {
            std::thread::sleep(Duration::from_millis(500));
        }
        self.ensure_manager();
        self.sync_session();
        if cold && matches!(cmd, MusicControl::Next | MusicControl::Prev) {
            let _ = self.ensure_playing();
            std::thread::sleep(Duration::from_millis(300));
            self.sync_session();
        }
        let res = match self.sub.as_ref() {
            Some(sub) => smtc_control(&sub.session, cmd),
            None => Err("无 QQ 音乐媒体会话".into()),
        };
        if res.is_err() {
            let _ = fallback_mediakey(cmd);
        }
    }

    fn refresh_and_emit(&self) -> bool {
        emit_snapshot(self.read_snapshot())
    }

    fn read_snapshot(&self) -> QqmusicNowPlaying {
        if self.manager.is_none() {
            return empty_np("无法访问系统媒体会话");
        }
        let Some(sub) = self.sub.as_ref() else {
            let install = find_install();
            let installed = install.is_some();
            return QqmusicNowPlaying {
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
                installed,
                install_path: install.map(|p| p.to_string_lossy().to_string()),
                hint: if installed {
                    "在 QQ 音乐里点播放，这里会显示曲目"
                } else {
                    "未安装 QQ 音乐客户端"
                }
                .into(),
            };
        };
        let app_id = sub
            .session
            .SourceAppUserModelId()
            .map(|s| s.to_string())
            .unwrap_or_default();
        let props = match sub
            .session
            .TryGetMediaPropertiesAsync()
            .and_then(|op| op.get())
        {
            Ok(p) => p,
            Err(_) => return empty_np("读取曲目信息失败"),
        };
        let title = props.Title().map(|s| s.to_string()).unwrap_or_default();
        let artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
        let album = props
            .AlbumTitle()
            .map(|s| s.to_string())
            .unwrap_or_default();
        let status = match sub.session.GetPlaybackInfo() {
            Ok(info) => info
                .PlaybackStatus()
                .map(status_label)
                .unwrap_or("unknown")
                .to_string(),
            Err(_) => "unknown".into(),
        };
        let artwork_path = save_thumbnail(&sub.session, &title, &artist);
        let install = find_install();
        QqmusicNowPlaying {
            active: !title.is_empty() || status == "playing" || status == "paused",
            app_id,
            title: if title.is_empty() {
                "未知曲目".into()
            } else {
                title
            },
            artist,
            album,
            status,
            artwork_path,
            can_play_pause: true,
            can_next: true,
            can_prev: true,
            installed: install.is_some(),
            install_path: install.map(|p| p.to_string_lossy().to_string()),
            hint: String::new(),
        }
    }
}

fn subscribe_session(session: GlobalSystemMediaTransportControlsSession) -> Option<SessionSub> {
    let media_h = TypedEventHandler::<
        GlobalSystemMediaTransportControlsSession,
        MediaPropertiesChangedEventArgs,
    >::new(|_, _| {
        signal_event();
        Ok(())
    });
    let playback_h = TypedEventHandler::<
        GlobalSystemMediaTransportControlsSession,
        PlaybackInfoChangedEventArgs,
    >::new(|_, _| {
        signal_event();
        Ok(())
    });
    let media = session.MediaPropertiesChanged(&media_h).ok()?;
    let playback = match session.PlaybackInfoChanged(&playback_h) {
        Ok(t) => t,
        Err(_) => {
            let _ = session.RemoveMediaPropertiesChanged(media);
            return None;
        }
    };
    Some(SessionSub {
        session,
        media,
        playback,
    })
}

fn smtc_control(
    session: &GlobalSystemMediaTransportControlsSession,
    cmd: MusicControl,
) -> Result<(), String> {
    let op = match cmd {
        MusicControl::Toggle => session.TryTogglePlayPauseAsync(),
        MusicControl::Next => session.TrySkipNextAsync(),
        MusicControl::Prev => session.TrySkipPreviousAsync(),
    }
    .map_err(|e| e.to_string())?;
    let _ = op.get().map_err(|e| e.to_string())?;
    Ok(())
}

fn fallback_mediakey(cmd: MusicControl) -> Result<(), String> {
    match cmd {
        MusicControl::Toggle => super::mediakey::toggle(),
        MusicControl::Next => super::mediakey::next(),
        MusicControl::Prev => super::mediakey::prev(),
    }
}

fn is_qqmusic_app(id: &str) -> bool {
    let s = id.to_lowercase();
    s.contains("qqmusic") || s.contains("qq音乐") || s.contains("tencent.qqmusic")
}

fn pick_session(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
) -> windows::core::Result<Option<GlobalSystemMediaTransportControlsSession>> {
    if let Ok(sessions) = manager.GetSessions() {
        let len = sessions.Size().unwrap_or(0);
        for i in 0..len {
            if let Ok(s) = sessions.GetAt(i) {
                if let Ok(id) = s.SourceAppUserModelId() {
                    if is_qqmusic_app(&id.to_string()) {
                        return Ok(Some(s));
                    }
                }
            }
        }
    }
    if let Ok(cur) = manager.GetCurrentSession() {
        if let Ok(id) = cur.SourceAppUserModelId() {
            if is_qqmusic_app(&id.to_string()) {
                return Ok(Some(cur));
            }
        }
    }
    Ok(None)
}

fn status_label(st: GlobalSystemMediaTransportControlsSessionPlaybackStatus) -> &'static str {
    match st {
        GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing => "playing",
        GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused => "paused",
        GlobalSystemMediaTransportControlsSessionPlaybackStatus::Stopped => "stopped",
        GlobalSystemMediaTransportControlsSessionPlaybackStatus::Opened => "opened",
        GlobalSystemMediaTransportControlsSessionPlaybackStatus::Closed => "closed",
        GlobalSystemMediaTransportControlsSessionPlaybackStatus::Changing => "changing",
        _ => "unknown",
    }
}

fn save_thumbnail(
    session: &GlobalSystemMediaTransportControlsSession,
    title: &str,
    artist: &str,
) -> Option<String> {
    let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let thumb_ref = props.Thumbnail().ok()?;
    let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 8_000_000 {
        return None;
    }
    let buffer = Buffer::Create(size).ok()?;
    let _ = stream
        .ReadAsync(&buffer, size, InputStreamOptions::None)
        .ok()?
        .get()
        .ok()?;
    use windows::Storage::Streams::DataReader;
    let reader = DataReader::FromBuffer(&buffer).ok()?;
    let mut bytes = vec![0u8; size as usize];
    reader.ReadBytes(&mut bytes).ok()?;

    let base = artwork_cache_path().ok()?;
    if let Some(parent) = base.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let ext = if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        "png"
    } else {
        "jpg"
    };
    // 固定路径会让前端/WebView 缓存旧封面；按曲目身份分文件。
    let mut hash: u64 = 5381;
    for b in title
        .bytes()
        .chain(artist.bytes())
        .chain(bytes.iter().take(64).copied())
    {
        hash = hash.wrapping_mul(33).wrapping_add(b as u64);
    }
    let out = base.with_file_name(format!("qqmusic-art-{hash:x}.{ext}"));
    std::fs::write(&out, &bytes).ok()?;
    Some(out.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_storm_coalesces_to_one_signal() {
        let c = EventCoalescer::new();
        assert!(c.trigger());
        assert!(!c.trigger());
        assert!(!c.trigger());
        c.drain();
        assert!(c.trigger(), "a new event after drain must signal again");
    }

    #[test]
    fn followups_are_bounded_and_refresh_schedule() {
        let mut q = VecDeque::new();
        let t0 = Instant::now();
        schedule_followups(&mut q, t0, CONTROL_REFRESH_GAPS_MS);
        assert_eq!(q.len(), CONTROL_REFRESH_GAPS_MS.len());
        let later = t0 + Duration::from_secs(5);
        schedule_followups(&mut q, later, EVENT_REFRESH_GAPS_MS);
        assert_eq!(
            q.len(),
            EVENT_REFRESH_GAPS_MS.len(),
            "new schedule replaces old timers instead of growing"
        );
        assert_eq!(q.front().copied(), Some(later + Duration::from_millis(350)));
    }
}
