use super::*;
#[cfg(windows)]
use super::{mediakey, smtc};

#[cfg(windows)]
const QQ_EXES: &[&str] = &["QQMusic.exe", "QQMusicApp.exe"];

/// 点播控前：若已退出则后台拉起并等到进程就绪。返回是否刚冷启动。
#[cfg(windows)]
fn ensure_ready_for_control() -> Result<bool, String> {
    if process_running(QQ_EXES) {
        return Ok(false);
    }
    launch_quiet(false)?;
    let deadline = std::time::Instant::now() + Duration::from_secs(12);
    while std::time::Instant::now() < deadline {
        if process_running(QQ_EXES) {
            // 给客户端初始化，同时持续藏窗
            for _ in 0..12 {
                hide_qq_main_windows();
                std::thread::sleep(Duration::from_millis(180));
            }
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err("QQ 音乐启动超时，请确认已安装".into())
}

#[derive(Debug, Clone, Serialize)]
pub struct QqmusicControlResult {
    /// 本次是否先冷启动了客户端
    pub cold_started: bool,
}

pub fn qqmusic_toggle() -> Result<QqmusicControlResult, String> {
    #[cfg(windows)]
    {
        let cold = ensure_ready_for_control()?;
        // 优先打 QQ 自己的 SMTC，避免全局媒体键打到别的 App
        if smtc::toggle_play_pause().is_err() {
            mediakey::toggle()?;
        }
        Ok(QqmusicControlResult { cold_started: cold })
    }
    #[cfg(not(windows))]
    {
        Err("仅 Windows".into())
    }
}

pub fn qqmusic_next() -> Result<QqmusicControlResult, String> {
    #[cfg(windows)]
    {
        let cold = ensure_ready_for_control()?;
        if cold {
            // 只 TryPlay，绝不用 PlayPause（已在播时 toggle = 暂停）
            std::thread::sleep(Duration::from_millis(500));
            let _ = smtc::ensure_playing();
            std::thread::sleep(Duration::from_millis(300));
        }
        if smtc::skip_next().is_err() {
            mediakey::next()?;
        }
        Ok(QqmusicControlResult { cold_started: cold })
    }
    #[cfg(not(windows))]
    {
        Err("仅 Windows".into())
    }
}

pub fn qqmusic_prev() -> Result<QqmusicControlResult, String> {
    #[cfg(windows)]
    {
        let cold = ensure_ready_for_control()?;
        if cold {
            std::thread::sleep(Duration::from_millis(500));
            let _ = smtc::ensure_playing();
            std::thread::sleep(Duration::from_millis(300));
        }
        if smtc::skip_previous().is_err() {
            mediakey::prev()?;
        }
        Ok(QqmusicControlResult { cold_started: cold })
    }
    #[cfg(not(windows))]
    {
        Err("仅 Windows".into())
    }
}

#[cfg(windows)]
fn qq_pids() -> Vec<u32> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let end = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..end]).to_lowercase();
                if is_qq_process_name(&name) {
                    out.push(entry.th32ProcessID);
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    out
}

#[cfg(windows)]
fn process_running(names: &[&str]) -> bool {
    let _ = names;
    !qq_pids().is_empty()
}

#[cfg(windows)]
fn is_qq_process_name(name: &str) -> bool {
    let n = name.to_lowercase();
    // 精确名 + 宽松匹配，避免新版本改进程名导致误判「未运行」→ 冷启动路径乱 toggle
    QQ_EXES.iter().any(|x| n == x.to_lowercase()) || (n.contains("qqmusic") && n.ends_with(".exe"))
}

/// 把 QQ 主窗口藏到后台（无官方静默参数，只能启动后强藏）。
#[cfg(windows)]
fn hide_qq_main_windows() {
    use std::sync::Mutex;
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible, ShowWindow, SW_HIDE,
    };

    static PIDS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
    {
        let mut g = PIDS.lock().unwrap_or_else(|e| e.into_inner());
        *g = qq_pids();
        if g.is_empty() {
            return;
        }
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, _: LPARAM) -> BOOL {
        unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let hit = PIDS.lock().map(|g| g.contains(&pid)).unwrap_or(false);
            if !hit || !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect).is_err() {
                return BOOL(1);
            }
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            // 只藏主界面；托盘/桌面歌词等小窗放过
            if w >= 320 && h >= 240 {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            BOOL(1)
        }
    }

    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(0));
    }
}

/// 冷启动后几秒内反复藏窗，挡住 QQ 异步弹出的主界面。
#[cfg(windows)]
fn spawn_background_hider() {
    std::thread::spawn(|| {
        for _ in 0..25 {
            hide_qq_main_windows();
            std::thread::sleep(Duration::from_millis(200));
        }
    });
}

#[cfg(windows)]
fn restore_qq_windows() {
    use std::sync::Mutex;
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowRect, GetWindowThreadProcessId, SetForegroundWindow, ShowWindow,
        SW_RESTORE,
    };

    static PIDS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
    {
        let mut g = PIDS.lock().unwrap_or_else(|e| e.into_inner());
        *g = qq_pids();
        if g.is_empty() {
            return;
        }
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, _: LPARAM) -> BOOL {
        unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let hit = PIDS.lock().map(|g| g.contains(&pid)).unwrap_or(false);
            if !hit {
                return BOOL(1);
            }
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect).is_ok() {
                let w = rect.right - rect.left;
                let h = rect.bottom - rect.top;
                if w >= 320 && h >= 240 {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetForegroundWindow(hwnd);
                }
            }
            BOOL(1)
        }
    }

    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(0));
    }
}

#[cfg(windows)]
fn launch_quiet(foreground: bool) -> Result<&'static str, String> {
    use windows::core::{w, HSTRING};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::{SW_SHOWMINNOACTIVE, SW_SHOWNORMAL};

    if process_running(QQ_EXES) {
        if !foreground {
            hide_qq_main_windows();
        }
        return Ok("already");
    }
    let show = if foreground {
        SW_SHOWNORMAL
    } else {
        // QQ 会无视 show 参数自己弹窗，后面靠 hide 循环压下去
        SW_SHOWMINNOACTIVE
    };
    if let Some(exe) = find_install() {
        let path = HSTRING::from(exe.to_string_lossy().as_ref());
        let rc = unsafe { ShellExecuteW(HWND::default(), w!("open"), &path, None, None, show) };
        if (rc.0 as usize) <= 32 {
            return Err(format!("ShellExecute 失败: {}", rc.0 as usize));
        }
        if !foreground {
            spawn_background_hider();
        }
        return Ok("started");
    }
    crate::domain::proc::detached("cmd")
        .args(["/C", "start", "", "qqmusic://"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    if !foreground {
        spawn_background_hider();
    }
    Ok("protocol")
}

/// 兼容保留：主动后台拉起 QQ。面板挂载不再调用（会弹窗/拖慢开机）。
pub fn qqmusic_ensure_running() -> Result<String, String> {
    #[cfg(windows)]
    {
        launch_quiet(false).map(|s| s.into())
    }
    #[cfg(not(windows))]
    {
        Err("仅 Windows".into())
    }
}

/// 用户点「前台」：未跑则正常启动；已跑时再调一次让单实例拉前台。
pub fn qqmusic_launch() -> Result<String, String> {
    #[cfg(windows)]
    {
        if process_running(QQ_EXES) {
            // 进程在但窗被我们藏了：恢复前台
            restore_qq_windows();
            return Ok("focus".into());
        }
        launch_quiet(true).map(|s| s.into())
    }
    #[cfg(not(windows))]
    {
        Err("仅 Windows".into())
    }
}

pub async fn qqmusic_status() -> QqmusicNowPlaying {
    qqmusic_now_playing().await
}
