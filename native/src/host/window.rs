#![cfg(windows)]

use super::zorder;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, DrawTextW, EndPaint, FillRect, GetStockObject, SetBkMode, SetTextColor,
    BLACK_BRUSH, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, HBRUSH, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::Foundation::COLORREF;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect,
    MsgWaitForMultipleObjects, PeekMessageW, PostQuitMessage, RegisterClassW, ShowWindow,
    SystemParametersInfoW, TranslateMessage, CS_HREDRAW, CS_VREDRAW, MSG, PM_REMOVE,
    QS_ALLINPUT, SPI_GETWORKAREA, SW_SHOWNOACTIVATE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    WM_DESTROY, WM_PAINT, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};

static DIRTY: AtomicBool = AtomicBool::new(true);

pub struct DeskWindow {
    pub hwnd: HWND,
}

impl DeskWindow {
    pub fn create() -> Result<Self, String> {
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
                return Err("RegisterClassW failed".into());
            }

            let mut wa = RECT::default();
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some(&mut wa as *mut RECT as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
            .map_err(|e| e.to_string())?;

            let width = 360i32;
            let height = (wa.bottom - wa.top).max(200);
            let x = wa.left;
            let y = wa.top;

            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                w!("com.opc.desk.native"),
                w!("desk-native"),
                WS_POPUP,
                x,
                y,
                width,
                height,
                None,
                None,
                hinstance,
                None,
            )
            .map_err(|e| e.to_string())?;

            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            zorder::hide_from_taskbar(hwnd.0 as isize);
            zorder::sink_if_needed(hwnd.0 as isize);
            DIRTY.store(true, Ordering::SeqCst);
            Ok(Self { hwnd })
        }
    }

    pub fn mark_dirty(&self) {
        DIRTY.store(true, Ordering::SeqCst);
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(self.hwnd, None, false);
        }
    }

    pub fn is_dirty() -> bool {
        DIRTY.load(Ordering::SeqCst)
    }

    pub fn hwnd_isize(&self) -> isize {
        self.hwnd.0 as isize
    }
}

fn paint_fence_preview(hdc: windows::Win32::Graphics::Gdi::HDC, rc: RECT) {
    let fences = crate::domain::fence::collect_fences().unwrap_or_default();
    unsafe {
        let _ = SetBkMode(hdc, TRANSPARENT);
        let _ = SetTextColor(hdc, COLORREF(0x00E8E8E8));
    }
    let mut y = rc.top + 10;
    for f in fences {
        let title = format!("{} · {}", f.name, f.items.len());
        y = draw_line(hdc, rc, y, 22, &title);
        for item in f.items.iter().take(10) {
            y = draw_line(hdc, rc, y, 18, &format!("  {}", item.label));
        }
        y += 6;
        if y > rc.bottom - 24 {
            break;
        }
    }
}

fn draw_line(hdc: windows::Win32::Graphics::Gdi::HDC, rc: RECT, y: i32, h: i32, text: &str) -> i32 {
    let mut buf: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let mut line = RECT {
        left: rc.left + 12,
        top: y,
        right: rc.right - 8,
        bottom: y + h,
    };
    unsafe {
        let _ = DrawTextW(hdc, &mut buf, &mut line, DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS);
    }
    y + h
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            unsafe {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                if DIRTY.swap(false, Ordering::SeqCst) {
                    let mut rc = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rc);
                    let brush = GetStockObject(BLACK_BRUSH);
                    let _ = FillRect(hdc, &rc, HBRUSH(brush.0));
                    paint_fence_preview(hdc, rc);
                }
                let _ = EndPaint(hwnd, &ps);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_SETTINGCHANGE
        | windows::Win32::UI::WindowsAndMessaging::WM_DISPLAYCHANGE
        | windows::Win32::UI::WindowsAndMessaging::WM_MOVE => {
            DIRTY.store(true, Ordering::SeqCst);
            unsafe {
                let _ = windows::Win32::Graphics::Gdi::InvalidateRect(hwnd, None, false);
            }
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
