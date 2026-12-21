use super::*;
use super::{BOARD, DIRTY, FULL_DIRTY, HWND_RAW, TRACKING};

pub(crate) fn register_hotkeys(hwnd: HWND) {
    unsafe {
        let ctrl_shift = HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_SHIFT.0);
        let win_shift = HOT_KEY_MODIFIERS(MOD_WIN.0 | MOD_SHIFT.0);
        let _ = RegisterHotKey(hwnd, 1, ctrl_shift, VK_K.0 as u32);
        let _ = RegisterHotKey(hwnd, 2, win_shift, VK_K.0 as u32);
    }
}

pub(crate) fn apply_cursor(css_x: i32, css_y: i32) {
    let hand = with_board(|b| b.pointer_cursor_at(css_x, css_y)).unwrap_or(false);
    unsafe {
        let idc = if hand { IDC_HAND } else { IDC_ARROW };
        if let Ok(cur) = LoadCursorW(None, idc) {
            let _ = SetCursor(cur);
        }
    }
}

pub(crate) fn handle_hover(x: i32, y: i32) {
    let cx = crate::host::board::to_css(x);
    let cy = crate::host::board::to_css(y);
    apply_cursor(cx, cy);
    if let Ok(mut g) = BOARD.lock() {
        if let Some(b) = g.as_mut() {
            if b.set_hover_css(cx, cy) {
                request_partial();
            }
        }
    }
}

pub(crate) fn handle_hover_leave() {
    TRACKING.store(false, Ordering::SeqCst);
    apply_cursor(i32::MIN, i32::MIN);
    if let Ok(mut g) = BOARD.lock() {
        if let Some(b) = g.as_mut() {
            b.clear_all_pressed();
            if b.clear_hover() {
                request_partial();
            }
        }
    }
}

pub(crate) fn track_leave(hwnd: HWND) {
    if TRACKING.swap(true, Ordering::SeqCst) {
        return;
    }
    let mut tme = TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    let _ = unsafe { TrackMouseEvent(&mut tme) };
}

pub(crate) fn handle_click(x: i32, y: i32) {
    let cx = crate::host::board::to_css(x);
    let cy = crate::host::board::to_css(y);
    if let Ok(mut g) = BOARD.lock() {
        if let Some(b) = g.as_mut() {
            let had_press = b.clear_pressed();
            if let Some(action) = b.hit(cx, cy) {
                b.run(action);
                request_repaint();
            } else if b.overlay_open() {
                b.close_overlay();
                request_repaint();
            } else if had_press {
                request_partial();
            }
        }
    }
}

pub(crate) fn handle_mouse_down(x: i32, y: i32) {
    let cx = crate::host::board::to_css(x);
    let cy = crate::host::board::to_css(y);
    if let Ok(mut g) = BOARD.lock() {
        if let Some(b) = g.as_mut() {
            if b.set_pressed_css(cx, cy) {
                request_partial();
            }
        }
    }
}

pub(crate) fn wheel_scroll_lines() -> f32 {
    let mut lines: u32 = 3;
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETWHEELSCROLLLINES,
            0,
            Some(&mut lines as *mut u32 as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    if lines == u32::MAX {
        -1.0
    } else {
        lines as f32
    }
}

pub(crate) fn handle_wheel(hwnd: HWND, wparam: WPARAM, lparam: LPARAM) {
    let delta = (((wparam.0 as u64 >> 16) & 0xFFFF) as i16) as i32;
    if delta == 0 {
        return;
    }
    let sx = (lparam.0 as u32 & 0xFFFF) as i16 as i32;
    let sy = ((lparam.0 as u32 >> 16) & 0xFFFF) as i16 as i32;
    let mut pt = POINT { x: sx, y: sy };
    unsafe {
        let _ = ScreenToClient(hwnd, &mut pt);
    }
    let cx = crate::host::board::to_css(pt.x);
    let cy = crate::host::board::to_css(pt.y);
    let lines = wheel_scroll_lines();
    if let Ok(mut g) = BOARD.lock() {
        if let Some(b) = g.as_mut() {
            if b.wheel(cx, cy, delta, lines) {
                request_partial();
            }
        }
    }
}

pub(crate) fn handle_right_click(x: i32, y: i32) {
    let cx = crate::host::board::to_css(x);
    let cy = crate::host::board::to_css(y);
    if let Ok(mut g) = BOARD.lock() {
        if let Some(b) = g.as_mut() {
            if let Some((path, id)) = b.hit_item(cx, cy) {
                b.open_menu(cx, cy, path, id);
                request_repaint();
            }
        }
    }
}

pub(crate) fn handle_hotkey() {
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

pub(crate) fn handle_overlay_key(key: OverlayKey) {
    if let Ok(mut g) = BOARD.lock() {
        if let Some(b) = g.as_mut() {
            if b.overlay_open() {
                b.overlay_key(key);
                request_repaint();
            }
        }
    }
}
