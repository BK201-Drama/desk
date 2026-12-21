#![cfg(windows)]

use super::*;

pub fn capture_hwnd(hwnd: isize) -> Result<RgbaImage, String> {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
        SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
    };
    use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
    use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

    unsafe {
        let hwnd = HWND(hwnd as *mut _);
        let mut rc = RECT::default();
        GetClientRect(hwnd, &mut rc).map_err(|e| e.to_string())?;
        let w = (rc.right - rc.left).max(1);
        let h = (rc.bottom - rc.top).max(1);
        let hdc = GetDC(hwnd);
        if hdc.is_invalid() {
            return Err("GetDC failed".into());
        }
        let mem = CreateCompatibleDC(hdc);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let hbmp = CreateDIBSection(
            mem,
            &bmi,
            DIB_RGB_COLORS,
            &mut bits,
            windows::Win32::Foundation::HANDLE::default(),
            0,
        )
        .map_err(|e| e.to_string())?;
        let old = SelectObject(mem, hbmp);
        let ok = PrintWindow(hwnd, mem, PRINT_WINDOW_FLAGS(2)).as_bool();
        SelectObject(mem, old);
        let img = if bits.is_null() || !ok {
            let _ = DeleteObject(hbmp);
            let _ = DeleteDC(mem);
            ReleaseDC(hwnd, hdc);
            return Err("PrintWindow failed".into());
        } else {
            let stride = (w as usize) * 4;
            let slice = std::slice::from_raw_parts(bits as *const u8, stride * h as usize);
            let mut img = RgbaImage::new(w as u32, h as u32);
            for y in 0..h as u32 {
                for x in 0..w as u32 {
                    let i = (y as usize * stride) + (x as usize * 4);
                    // DIB is BGRA
                    img.put_pixel(
                        x,
                        y,
                        image::Rgba([slice[i + 2], slice[i + 1], slice[i], 255]),
                    );
                }
            }
            img
        };
        let _ = DeleteObject(HBITMAP(hbmp.0));
        let _ = DeleteDC(mem);
        ReleaseDC(hwnd, hdc);
        Ok(img)
    }
}

#[derive(Clone, Debug)]
pub struct FoundHwnd {
    pub hwnd: isize,
    pub title: String,
    pub w: i32,
    pub h: i32,
}

pub fn find_board_windows() -> Vec<FoundHwnd> {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClientRect, GetWindowTextW, IsWindowVisible,
    };

    let mut out: Vec<FoundHwnd> = Vec::new();
    struct Ctx {
        out: *mut Vec<FoundHwnd>,
    }
    let mut ctx = Ctx {
        out: &mut out as *mut _,
    };

    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut buf = [0u16; 64];
        let n = GetWindowTextW(hwnd, &mut buf);
        if n <= 0 {
            return BOOL(1);
        }
        let title = String::from_utf16_lossy(&buf[..n as usize]);
        if title != "desk" && title != "desk-native" {
            return BOOL(1);
        }
        let mut rc = RECT::default();
        if GetClientRect(hwnd, &mut rc).is_err() {
            return BOOL(1);
        }
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        if (w - BOARD_W as i32).abs() > 4 || (h - BOARD_H as i32).abs() > 4 {
            return BOOL(1);
        }
        (*ctx.out).push(FoundHwnd {
            hwnd: hwnd.0 as isize,
            title,
            w,
            h,
        });
        BOOL(1)
    }

    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    out
}

pub fn live_hwnd() -> Result<FoundHwnd, String> {
    find_board_windows()
        .into_iter()
        .find(|w| w.title == "desk")
        .ok_or_else(|| "live desk.exe window not found (title desk, 780×1030)".into())
}

pub fn native_hwnd() -> Option<FoundHwnd> {
    find_board_windows()
        .into_iter()
        .find(|w| w.title == "desk-native")
}
