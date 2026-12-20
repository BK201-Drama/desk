#![cfg(windows)]

use super::board::{Board, OverlayKey, BOARD_H, BOARD_W};
use super::draw::to_premultiplied_bgra;
use super::zorder;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Mutex;
use windows::core::w;
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EndPaint, HDC,
    SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION,
    DIB_RGB_COLORS, PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, MsgWaitForMultipleObjects, PeekMessageW,
    PostQuitMessage, RegisterClassW, ShowWindow, SystemParametersInfoW, TranslateMessage,
    CS_HREDRAW, CS_VREDRAW, MSG, PM_REMOVE, QS_ALLINPUT, SPI_GETWORKAREA, SW_SHOWNOACTIVATE,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, ULW_ALPHA, UpdateLayeredWindow, WM_CHAR, WM_DESTROY,
    WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONUP, WM_PAINT, WM_RBUTTONUP, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, HOT_KEY_MODIFIERS, MOD_CONTROL, MOD_SHIFT, MOD_WIN, VK_BACK, VK_DOWN, VK_ESCAPE,
    VK_K, VK_RETURN, VK_UP,
};

static DIRTY: AtomicBool = AtomicBool::new(true);
static HWND_RAW: AtomicIsize = AtomicIsize::new(0);
static BOARD: Mutex<Option<Board>> = Mutex::new(None);

pub struct DeskWindow {
    pub hwnd: HWND,
}

impl DeskWindow {
    pub fn create(mut board: Board) -> Result<Self, String> {
        unsafe {
            let hinstance: windows::Win32::Foundation::HINSTANCE =
                GetModuleHandleW(None).map_err(|e| e.to_string())?.into();
            let class = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wndproc),
                hInstance: hinstance,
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
            present_board(&mut board, hwnd)?;
            *BOARD.lock().map_err(|e| e.to_string())? = Some(board);

            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            zorder::hide_from_taskbar(hwnd.0 as isize);
            zorder::sink_if_needed(hwnd.0 as isize);
            register_hotkeys(hwnd);
            DIRTY.store(false, Ordering::SeqCst);
            Ok(Self { hwnd })
        }
    }

    pub fn mark_dirty(&self) {
        request_repaint();
    }

    pub fn is_dirty() -> bool {
        DIRTY.load(Ordering::SeqCst)
    }

    pub fn hwnd_isize(&self) -> isize {
        self.hwnd.0 as isize
    }

    pub fn present_if_dirty(&self) {
        if !DIRTY.swap(false, Ordering::SeqCst) {
            return;
        }
        if let Ok(mut g) = BOARD.lock() {
            if let Some(board) = g.as_mut() {
                let _ = present_board(board, self.hwnd);
            }
        }
    }
}

pub fn request_repaint() {
    DIRTY.store(true, Ordering::SeqCst);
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
    let img = board.compose();
    let bgra = to_premultiplied_bgra(&img);
    unsafe { update_layered(hwnd, board.x, board.y, board.w, board.h, &bgra) }
}

unsafe fn update_layered(
    hwnd: HWND,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    bgra: &[u8],
) -> Result<(), String> {
    let hdc = CreateCompatibleDC(None);
    if hdc.is_invalid() {
        return Err("CreateCompatibleDC failed".into());
    }
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w,
        biHeight: -h,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    };
    let hbmp = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, HANDLE::default(), 0)
        .map_err(|e| e.to_string())?;
    if !bits.is_null() {
        let n = (w as usize) * (h as usize) * 4;
        std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, n.min(bgra.len()));
    }
    let old = SelectObject(hdc, hbmp);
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
        hdc,
        Some(&src as *const POINT),
        windows::Win32::Foundation::COLORREF(0),
        Some(&blend as *const BLENDFUNCTION),
        ULW_ALPHA,
    );
    let _ = SelectObject(hdc, old);
    let _ = DeleteObject(hbmp);
    let _ = DeleteDC(hdc);
    ok.map_err(|e| e.to_string())
}

fn register_hotkeys(hwnd: HWND) {
    unsafe {
        let ctrl_shift = HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_SHIFT.0);
        let win_shift = HOT_KEY_MODIFIERS(MOD_WIN.0 | MOD_SHIFT.0);
        let _ = RegisterHotKey(hwnd, 1, ctrl_shift, VK_K.0 as u32);
        let _ = RegisterHotKey(hwnd, 2, win_shift, VK_K.0 as u32);
    }
}

fn handle_click(x: i32, y: i32) {
    let cx = super::board::to_css(x);
    let cy = super::board::to_css(y);
    if let Ok(mut g) = BOARD.lock() {
        if let Some(b) = g.as_mut() {
            if let Some(action) = b.hit(cx, cy) {
                b.run(action);
                request_repaint();
            } else if b.overlay_open() {
                b.close_overlay();
                request_repaint();
            }
        }
    }
}

fn handle_right_click(x: i32, y: i32) {
    let cx = super::board::to_css(x);
    let cy = super::board::to_css(y);
    if let Ok(mut g) = BOARD.lock() {
        if let Some(b) = g.as_mut() {
            if let Some((path, id)) = b.hit_item(cx, cy) {
                b.open_menu(cx, cy, path, id);
                request_repaint();
            }
        }
    }
}

fn handle_hotkey() {
    if let Ok(mut g) = BOARD.lock() {
        if let Some(b) = g.as_mut() {
            if b.overlay_open() {
                b.close_overlay();
            } else {
                b.open_cmdk();
            }
            request_repaint();
        }
    }
}

fn handle_overlay_key(key: OverlayKey) {
    if let Ok(mut g) = BOARD.lock() {
        if let Some(b) = g.as_mut() {
            if b.overlay_open() {
                b.overlay_key(key);
                request_repaint();
            }
        }
    }
}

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
        WM_LBUTTONUP => {
            let x = (lparam.0 as u32 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 as u32 >> 16) & 0xFFFF) as i16 as i32;
            handle_click(x, y);
            LRESULT(0)
        }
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
