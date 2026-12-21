#![cfg(windows)]
use super::*;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::{Buffer, InputStreamOptions};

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

fn now_playing_blocking() -> QqmusicNowPlaying {
    // Worker thread needs COM; without it RequestAsync can hang or fail oddly.
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        );
    }
    let install = find_install();
    let manager = match GlobalSystemMediaTransportControlsSessionManager::RequestAsync() {
        Ok(op) => match op.get() {
            Ok(m) => m,
            Err(_) => return empty_np("无法访问系统媒体会话"),
        },
        Err(_) => return empty_np("无法访问系统媒体会话"),
    };

    let session = match pick_session(&manager) {
        Ok(Some(s)) => s,
        Ok(None) => {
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
        }
        Err(_) => return empty_np("读取播放会话失败"),
    };

    let app_id = session
        .SourceAppUserModelId()
        .map(|s| s.to_string())
        .unwrap_or_default();

    let props = match session.TryGetMediaPropertiesAsync().and_then(|op| op.get()) {
        Ok(p) => p,
        Err(_) => return empty_np("读取曲目信息失败"),
    };

    let title = props.Title().map(|s| s.to_string()).unwrap_or_default();
    let artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
    let album = props
        .AlbumTitle()
        .map(|s| s.to_string())
        .unwrap_or_default();

    let status = match session.GetPlaybackInfo() {
        Ok(info) => info
            .PlaybackStatus()
            .map(status_label)
            .unwrap_or("unknown")
            .to_string(),
        Err(_) => "unknown".into(),
    };

    let artwork_path = save_thumbnail(&session, &title, &artist);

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

pub fn now_playing() -> QqmusicNowPlaying {
    // Timeout + single-flight (`on_worker`): hung WinRT must not pile threads every 2.5s poll.
    on_worker(now_playing_blocking, Duration::from_millis(1200))
        .unwrap_or_else(|| empty_np("读取超时（已跳过，避免卡死）"))
}

fn with_qq_session<F>(f: F) -> Result<(), String>
where
    F: FnOnce(&GlobalSystemMediaTransportControlsSession) -> Result<(), String>,
{
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        );
    }
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|e| e.to_string())?
        .get()
        .map_err(|e| e.to_string())?;
    let session = pick_session(&manager)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "无 QQ 音乐媒体会话".to_string())?;
    f(&session)
}

fn ensure_playing_blocking() -> Result<(), String> {
    with_qq_session(|session| {
        let playing = session
            .GetPlaybackInfo()
            .ok()
            .and_then(|info| info.PlaybackStatus().ok())
            .map(|st| {
                matches!(
                    st,
                    GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing
                )
            })
            .unwrap_or(false);
        if playing {
            return Ok(());
        }
        let _ = session
            .TryPlayAsync()
            .map_err(|e| e.to_string())?
            .get()
            .map_err(|e| e.to_string())?;
        Ok(())
    })
}

fn skip_next_blocking() -> Result<(), String> {
    with_qq_session(|session| {
        let _ = session
            .TrySkipNextAsync()
            .map_err(|e| e.to_string())?
            .get()
            .map_err(|e| e.to_string())?;
        Ok(())
    })
}

fn skip_previous_blocking() -> Result<(), String> {
    with_qq_session(|session| {
        let _ = session
            .TrySkipPreviousAsync()
            .map_err(|e| e.to_string())?
            .get()
            .map_err(|e| e.to_string())?;
        Ok(())
    })
}

fn toggle_play_pause_blocking() -> Result<(), String> {
    with_qq_session(|session| {
        let _ = session
            .TryTogglePlayPauseAsync()
            .map_err(|e| e.to_string())?
            .get()
            .map_err(|e| e.to_string())?;
        Ok(())
    })
}

/// 仅在未播放时 TryPlay，避免把「下一首」误做成暂停。
pub fn ensure_playing() -> Result<(), String> {
    on_worker(ensure_playing_blocking, Duration::from_secs(2))
        .unwrap_or_else(|| Err("SMTC 超时".into()))
}

pub fn skip_next() -> Result<(), String> {
    on_worker(skip_next_blocking, Duration::from_secs(2)).unwrap_or_else(|| Err("SMTC 超时".into()))
}

pub fn skip_previous() -> Result<(), String> {
    on_worker(skip_previous_blocking, Duration::from_secs(2))
        .unwrap_or_else(|| Err("SMTC 超时".into()))
}

pub fn toggle_play_pause() -> Result<(), String> {
    on_worker(toggle_play_pause_blocking, Duration::from_secs(2))
        .unwrap_or_else(|| Err("SMTC 超时".into()))
}
