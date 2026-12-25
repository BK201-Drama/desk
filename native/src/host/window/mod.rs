#![cfg(windows)]

use super::board::{Board, OverlayKey, BOARD_H, BOARD_W};
use super::zorder;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
pub(crate) use windows::core::w;
pub(crate) use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
pub(crate) use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, ScreenToClient, AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, HDC,
    PAINTSTRUCT,
};
pub(crate) use windows::Win32::System::LibraryLoader::GetModuleHandleW;
pub(crate) use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, TrackMouseEvent, HOT_KEY_MODIFIERS, MOD_CONTROL, MOD_SHIFT, MOD_WIN, TME_LEAVE,
    TRACKMOUSEEVENT, VK_BACK, VK_DOWN, VK_ESCAPE, VK_K, VK_RETURN, VK_UP,
};
pub(crate) use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos, LoadCursorW,
    MsgWaitForMultipleObjects, PeekMessageW, PostMessageW, PostQuitMessage, RegisterClassW,
    SetCursor,
    ShowWindow, SystemParametersInfoW, TranslateMessage, UnregisterClassW, UpdateLayeredWindow,
    CS_HREDRAW, CS_VREDRAW, HTCLIENT, IDC_ARROW, IDC_HAND, MSG, PM_REMOVE, QS_ALLINPUT,
    SPI_GETWHEELSCROLLLINES, SPI_GETWORKAREA, SW_SHOWNOACTIVATE,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, ULW_ALPHA, WM_CHAR, WM_DESTROY, WM_HOTKEY, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NULL, WM_PAINT,
    WM_RBUTTONUP, WM_SETCURSOR, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_POPUP,
};

static DIRTY: AtomicBool = AtomicBool::new(true);
static FULL_DIRTY: AtomicBool = AtomicBool::new(true);
static HWND_RAW: AtomicIsize = AtomicIsize::new(0);
static TRACKING: AtomicBool = AtomicBool::new(false);
static BOARD: Mutex<Option<Board>> = Mutex::new(None);

pub struct DeskWindow {
    pub hwnd: HWND,
}

impl DeskWindow {
    pub fn create(mut board: Board) -> Result<Self, String> {
        unsafe {
            let hinstance: windows::Win32::Foundation::HINSTANCE =
                GetModuleHandleW(None).map_err(|e| e.to_string())?.into();
            let _ = UnregisterClassW(w!("com.opc.desk.native"), hinstance);
            let arrow = LoadCursorW(None, IDC_ARROW).map_err(|e| e.to_string())?;
            let class = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wndproc),
                hInstance: hinstance,
                hCursor: arrow,
                lpszClassName: w!("com.opc.desk.native"),
                ..Default::default()
            };
            let atom = RegisterClassW(&class);
            if atom == 0 {
                let err = windows::Win32::Foundation::GetLastError();
                if err != windows::Win32::Foundation::WIN32_ERROR(1410) {
                    return Err(format!("RegisterClassW failed: {err:?}"));
                }
            }

            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
                w!("com.opc.desk.native"),
                w!("desk-native"),
                WS_POPUP,
                board.x,
                board.y,
                board.w,
                board.h,
                None,
                None,
                hinstance,
                None,
            )
            .map_err(|e| e.to_string())?;

            HWND_RAW.store(hwnd.0 as isize, Ordering::SeqCst);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            zorder::hide_from_taskbar(hwnd.0 as isize);
            if board.compare {
                use windows::Win32::UI::WindowsAndMessaging::{
                    SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
                };
                let _ = SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            } else {
                zorder::sink_if_needed(hwnd.0 as isize);
            }
            present_board(&mut board, hwnd)?;
            *BOARD.lock().map_err(|e| e.to_string())? = Some(board);
            register_hotkeys(hwnd);
            DIRTY.store(false, Ordering::SeqCst);
            FULL_DIRTY.store(false, Ordering::SeqCst);
            Ok(Self { hwnd })
        }
    }

    pub fn mark_dirty(&self) {
        request_repaint();
    }

    pub fn hwnd_isize(&self) -> isize {
        self.hwnd.0 as isize
    }

    pub fn present_if_dirty(&self) {
        if let Ok(mut g) = BOARD.lock() {
            if let Some(board) = g.as_mut() {
                let now = Instant::now();
                let mut dirty = DIRTY.swap(false, Ordering::SeqCst);
                let full_flag = FULL_DIRTY.swap(false, Ordering::SeqCst);
                if crate::host::board::icon_load::take_drain() {
                    board.drain_ready_icons();
                    let _ = board.dirty_plugin("fence");
                    dirty = true;
                }
                let overlay_anim = board.overlay_animating();
                let anim_due = board.anim_due(now);
                if !dirty && !anim_due && !overlay_anim {
                    return;
                }
                let full = full_flag || overlay_anim || !board.has_partial_frame();
                let t0 = Instant::now();
                let res = if full {
                    board.compose()
                } else {
                    match board.take_present_rect(anim_due) {
                        Some(r) => board.compose_partial(r),
                        None => board.compose(),
                    }
                };
                let t1 = Instant::now();
                if anim_due {
                    board.advance_anim(now);
                }
                if res.is_ok() {
                    let _ = present_current(board, self.hwnd);
                }
                if profile_enabled() {
                    let t2 = Instant::now();
                    eprintln!(
                        "frame full={} anim={} compose={:.2}ms present={:.2}ms",
                        full,
                        anim_due,
                        t1.duration_since(t0).as_secs_f64() * 1000.0,
                        t2.duration_since(t1).as_secs_f64() * 1000.0
                    );
                }
                if overlay_anim {
                    DIRTY.store(true, Ordering::SeqCst);
                } else if board.anim_pending() {
                    // next frame is timed by anim_delay(); no busy loop.
                }
            }
        }
    }
}

pub fn is_dirty() -> bool {
    DIRTY.load(Ordering::SeqCst)
}

/// Background workers mark DIRTY from other threads; wake `MsgWaitForMultipleObjects`
/// so the frame lands immediately instead of waiting for the next tick.
fn wake_message_loop() {
    let raw = HWND_RAW.load(Ordering::SeqCst);
    if raw == 0 {
        return;
    }
    unsafe {
        let _ = PostMessageW(HWND(raw as *mut _), WM_NULL, WPARAM(0), LPARAM(0));
    }
}

/// Full-board redraw: slot / glass / overlay / fence structure / theme.
pub fn request_repaint() {
    DIRTY.store(true, Ordering::SeqCst);
    FULL_DIRTY.store(true, Ordering::SeqCst);
    wake_message_loop();
}

/// Partial: union of `Board.partial_rect`. Does not set `FULL_DIRTY`.
pub fn request_partial() {
    DIRTY.store(true, Ordering::SeqCst);
    wake_message_loop();
}

pub(crate) fn profile_enabled() -> bool {
    static P: OnceLock<bool> = OnceLock::new();
    *P.get_or_init(|| std::env::var("DESK_NATIVE_PROFILE").is_ok())
}

pub fn next_anim_delay() -> Option<Duration> {
    let g = BOARD.lock().ok()?;
    g.as_ref()?.anim_delay(Instant::now())
}

pub fn hwnd_raw() -> isize {
    HWND_RAW.load(Ordering::SeqCst)
}

pub fn with_board<R>(f: impl FnOnce(&mut Board) -> R) -> Option<R> {
    let mut g = BOARD.lock().ok()?;
    g.as_mut().map(f)
}

pub fn place_rect() -> Result<(i32, i32, i32, i32), String> {
    unsafe {
        let mut wa = RECT::default();
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut wa as *mut RECT as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .map_err(|e| e.to_string())?;
        let wa_w = (wa.right - wa.left).max(200);
        let wa_h = (wa.bottom - wa.top).max(200);
        let width = BOARD_W.min(wa_w);
        let height = BOARD_H.min(wa_h);
        let anchor = ((wa_w as f64) * 0.40).round() as i32;
        let x = wa.left + anchor - width;
        let y = wa.top + (wa_h - height).max(0) / 2;
        Ok((x, y, width, height))
    }
}

fn present_board(board: &mut Board, hwnd: HWND) -> Result<(), String> {
    crate::host::board::dlog("present: compose");
    board.compose()?;
    present_current(board, hwnd)
}

fn present_current(board: &Board, hwnd: HWND) -> Result<(), String> {
    let hdc = board
        .frame_hdc()
        .ok_or_else(|| "compose produced no frame".to_string())?;
    unsafe { update_layered(hwnd, board.x, board.y, board.w, board.h, hdc) }
}

unsafe fn update_layered(
    hwnd: HWND,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    src_hdc: HDC,
) -> Result<(), String> {
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let dst = POINT { x, y };
    let size = SIZE { cx: w, cy: h };
    let src = POINT { x: 0, y: 0 };
    let ok = UpdateLayeredWindow(
        hwnd,
        HDC::default(),
        Some(&dst as *const POINT),
        Some(&size as *const SIZE),
        src_hdc,
        Some(&src as *const POINT),
        windows::Win32::Foundation::COLORREF(0),
        Some(&blend as *const BLENDFUNCTION),
        ULW_ALPHA,
    );
    ok.map_err(|e| e.to_string())
}

mod input;
use input::*;

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            unsafe {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(hwnd, &mut ps);
                let _ = EndPaint(hwnd, &ps);
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if (lparam.0 as u16) as u32 == HTCLIENT {
                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                let _ = ScreenToClient(hwnd, &mut pt);
                let cx = super::board::to_css(pt.x);
                let cy = super::board::to_css(pt.y);
                apply_cursor(cx, cy);
                LRESULT(1)
            } else {
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 as u32 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 as u32 >> 16) & 0xFFFF) as i16 as i32;
            track_leave(hwnd);
            handle_hover(x, y);
            LRESULT(0)
        }
        0x02A3 => {
            handle_hover_leave();
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 as u32 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 as u32 >> 16) & 0xFFFF) as i16 as i32;
            handle_mouse_down(x, y);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 as u32 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 as u32 >> 16) & 0xFFFF) as i16 as i32;
            handle_click(x, y);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            handle_wheel(hwnd, wparam, lparam);
            LRESULT(0)
        }
        WM_MOUSEHWHEEL => LRESULT(0),
        WM_RBUTTONUP => {
            let x = (lparam.0 as u32 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 as u32 >> 16) & 0xFFFF) as i16 as i32;
            handle_right_click(x, y);
            LRESULT(0)
        }
        WM_HOTKEY => {
            handle_hotkey();
            LRESULT(0)
        }
        WM_CHAR => {
            let ch = char::from_u32(wparam.0 as u32).unwrap_or('\0');
            if !ch.is_control() {
                handle_overlay_key(OverlayKey::Char(ch));
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_ESCAPE.0 {
                handle_overlay_key(OverlayKey::Esc);
            } else if vk == VK_RETURN.0 {
                handle_overlay_key(OverlayKey::Enter);
            } else if vk == VK_BACK.0 {
                handle_overlay_key(OverlayKey::Backspace);
            } else if vk == VK_UP.0 {
                handle_overlay_key(OverlayKey::Up);
            } else if vk == VK_DOWN.0 {
                handle_overlay_key(OverlayKey::Down);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_SETTINGCHANGE
        | windows::Win32::UI::WindowsAndMessaging::WM_DISPLAYCHANGE => {
            request_repaint();
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn pump_once(timeout_ms: u32) -> bool {
    unsafe {
        let _ = MsgWaitForMultipleObjects(None, false, timeout_ms, QS_ALLINPUT);
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_QUIT {
                return false;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        true
    }
}
