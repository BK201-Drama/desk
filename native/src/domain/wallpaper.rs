//! 读当前 Windows 壁纸路径并采样平均色（供左侧 wallpaper-tint 插件）。

use image::{Rgba, RgbaImage};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct WallpaperSampleDto {
    pub ok: bool,
    pub path: String,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub hint: String,
}

fn fail(hint: impl Into<String>) -> WallpaperSampleDto {
    WallpaperSampleDto {
        ok: false,
        path: String::new(),
        r: 0,
        g: 0,
        b: 0,
        hint: hint.into(),
    }
}

#[cfg(windows)]
fn path_from_spi() -> Option<String> {
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };

    let mut buf = vec![0u16; 2048];
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr() as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    if ok.is_err() {
        return None;
    }
    let nul = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let path = String::from_utf16_lossy(&buf[..nul]);
    let path = path.trim();
    if path.is_empty() {
        None
    } else {
        Some(path.to_string())
    }
}

#[cfg(windows)]
fn path_from_registry() -> Option<String> {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY_CURRENT_USER, KEY_READ, REG_SZ,
        REG_VALUE_TYPE,
    };

    unsafe {
        let mut hkey = Default::default();
        let sub = windows::core::w!("Control Panel\\Desktop");
        if RegOpenKeyExW(HKEY_CURRENT_USER, sub, 0, KEY_READ, &mut hkey).is_err() {
            return None;
        }
        let name = windows::core::w!("WallPaper");
        let mut ty = REG_VALUE_TYPE::default();
        let mut size = 0u32;
        let _ = RegQueryValueExW(hkey, name, None, Some(&mut ty), None, Some(&mut size));
        if size == 0 || ty != REG_SZ {
            let _ = RegCloseKey(hkey);
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let q = RegQueryValueExW(
            hkey,
            name,
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        );
        let _ = RegCloseKey(hkey);
        if q != ERROR_SUCCESS {
            return None;
        }
        let u16s: Vec<u16> = buf
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&c| c != 0)
            .collect();
        let path = String::from_utf16_lossy(&u16s);
        let path = path.trim();
        if path.is_empty() {
            None
        } else {
            Some(path.to_string())
        }
    }
}

#[cfg(windows)]
fn transcoded_wallpaper() -> Option<PathBuf> {
    let base = dirs::config_dir()?.join("Microsoft\\Windows\\Themes\\TranscodedWallpaper");
    if base.is_file() {
        Some(base)
    } else {
        None
    }
}

/// 候选路径：SPI → 注册表 → TranscodedWallpaper；过滤不存在的。
fn candidate_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(windows)]
    {
        for s in [path_from_spi(), path_from_registry()]
            .into_iter()
            .flatten()
        {
            let p = PathBuf::from(s);
            if p.is_file() {
                out.push(p);
            }
        }
        if let Some(t) = transcoded_wallpaper() {
            if !out.iter().any(|p| p == &t) {
                out.push(t);
            }
        }
    }
    out
}

fn sample_average(path: &Path) -> Result<(u8, u8, u8), String> {
    // 无扩展名的 TranscodedWallpaper 也要能猜格式
    let img = image::ImageReader::open(path)
        .map_err(|e| format!("open wallpaper: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("guess wallpaper format: {e}"))?
        .decode()
        .map_err(|e| format!("decode wallpaper: {e}"))?;
    let small = img.thumbnail(48, 48).to_rgb8();
    let (w, h) = small.dimensions();
    if w == 0 || h == 0 {
        return Err("wallpaper thumbnail empty".into());
    }
    let mut sum_r: u64 = 0;
    let mut sum_g: u64 = 0;
    let mut sum_b: u64 = 0;
    let n = (w as u64) * (h as u64);
    for p in small.pixels() {
        sum_r += u64::from(p[0]);
        sum_g += u64::from(p[1]);
        sum_b += u64::from(p[2]);
    }
    Ok(((sum_r / n) as u8, (sum_g / n) as u8, (sum_b / n) as u8))
}

/// PrintWindow the wallpaper WorkerW (behind desktop icons), then crop.
/// BitBlt on this HWND is all black on Win10; PW_RENDERFULLCONTENT is required.
/// Never capture the interactive desktop — that would bake the live board into the glass.
#[cfg(windows)]
pub fn capture_desktop_rect(x: i32, y: i32, w: i32, h: i32) -> Option<RgbaImage> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::HDC;
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
        ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

    let w = w.max(1);
    let h = h.max(1);
    unsafe {
        let hwnd = find_wallpaper_hwnd()?;
        let mut rc = RECT::default();
        GetWindowRect(hwnd, &mut rc).ok()?;
        let ww = (rc.right - rc.left).max(1);
        let hh = (rc.bottom - rc.top).max(1);
        let hdc = GetDC(hwnd);
        if hdc.is_invalid() {
            return None;
        }
        let mem = CreateCompatibleDC(hdc);
        if mem.is_invalid() {
            ReleaseDC(hwnd, hdc);
            return None;
        }
        let hbmp = CreateCompatibleBitmap(hdc, ww, hh);
        let old = SelectObject(mem, hbmp);
        #[link(name = "user32")]
        extern "system" {
            fn PrintWindow(hwnd: windows::Win32::Foundation::HWND, hdc: HDC, flags: u32) -> i32;
        }
        let printed = PrintWindow(hwnd, mem, 2) != 0;
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: ww,
            biHeight: -hh,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut buf = vec![0u8; (ww as usize) * (hh as usize) * 4];
        let got = GetDIBits(
            mem,
            hbmp,
            0,
            hh as u32,
            Some(buf.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        );
        let _ = SelectObject(mem, old);
        let _ = DeleteObject(hbmp);
        let _ = DeleteDC(mem);
        ReleaseDC(hwnd, hdc);
        if !printed || got == 0 {
            return None;
        }
        let cx = x.clamp(0, ww - 1) as u32;
        let cy = y.clamp(0, hh - 1) as u32;
        let cw = (w as u32).min((ww as u32).saturating_sub(cx)).max(1);
        let ch = (h as u32).min((hh as u32).saturating_sub(cy)).max(1);
        let mut img = image::RgbaImage::new(cw, ch);
        let stride = (ww as usize) * 4;
        for row in 0..ch {
            let src = ((cy + row) as usize) * stride + (cx as usize) * 4;
            for col in 0..cw {
                let o = src + (col as usize) * 4;
                img.put_pixel(col, row, Rgba([buf[o + 2], buf[o + 1], buf[o], 255]));
            }
        }
        if cw != w as u32 || ch != h as u32 {
            let img = image::imageops::resize(
                &img,
                w as u32,
                h as u32,
                image::imageops::FilterType::Triangle,
            );
            return usable_capture(img);
        }
        usable_capture(img)
    }
}

/// PrintWindow can return success with an uninitialized white/black DIB.
/// That bakes into opaque #f8fafc frost and the board looks like plastic.
fn usable_capture(img: RgbaImage) -> Option<RgbaImage> {
    if is_usable_capture(&img) {
        Some(img)
    } else {
        None
    }
}

fn is_usable_capture(img: &RgbaImage) -> bool {
    if img.width() == 0 || img.height() == 0 {
        return false;
    }
    let n = (img.width() as usize).saturating_mul(img.height() as usize);
    if n == 0 {
        return false;
    }
    let step = (n / 512).max(1);
    let mut min_l = 765u32;
    let mut max_l = 0u32;
    for (i, p) in img.pixels().enumerate() {
        if i % step != 0 {
            continue;
        }
        let l = p.0[0] as u32 + p.0[1] as u32 + p.0[2] as u32;
        min_l = min_l.min(l);
        max_l = max_l.max(l);
    }
    max_l.saturating_sub(min_l) >= 30
}

#[cfg(windows)]
fn find_wallpaper_hwnd() -> Option<windows::Win32::Foundation::HWND> {
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, FindWindowW, SendMessageTimeoutW, SMTO_NORMAL,
    };
    unsafe {
        if let Ok(progman) = FindWindowW(w!("Progman"), PCWSTR::null()) {
            let mut result = 0usize;
            let _ = SendMessageTimeoutW(
                progman,
                0x052C,
                WPARAM(0),
                LPARAM(0),
                SMTO_NORMAL,
                1000,
                Some(&mut result),
            );
        }
        let mut found = HWND::default();
        let _ = EnumWindows(
            Some(enum_wallpaper_worker),
            LPARAM(&mut found as *mut HWND as isize),
        );
        if found.is_invalid() {
            None
        } else {
            Some(found)
        }
    }
}

#[cfg(windows)]
unsafe extern "system" fn enum_wallpaper_worker(
    hwnd: windows::Win32::Foundation::HWND,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::BOOL {
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{BOOL, HWND};
    use windows::Win32::UI::WindowsAndMessaging::FindWindowExW;
    let Ok(defview) = FindWindowExW(
        hwnd,
        HWND::default(),
        w!("SHELLDLL_DefView"),
        PCWSTR::null(),
    ) else {
        return BOOL(1);
    };
    if defview.is_invalid() {
        return BOOL(1);
    }
    if let Ok(worker) = FindWindowExW(HWND::default(), hwnd, w!("WorkerW"), PCWSTR::null()) {
        if !worker.is_invalid() {
            let slot = lparam.0 as *mut HWND;
            *slot = worker;
            return BOOL(0);
        }
    }
    BOOL(1)
}

#[cfg(not(windows))]
pub fn capture_desktop_rect(_x: i32, _y: i32, _w: i32, _h: i32) -> Option<RgbaImage> {
    None
}

/// Full wallpaper pixels for glass crop. None if SPI/registry/transcoded all fail.
pub fn wallpaper_rgba() -> Option<RgbaImage> {
    for path in candidate_paths() {
        let Ok(reader) = image::ImageReader::open(&path) else {
            continue;
        };
        let Ok(reader) = reader.with_guessed_format() else {
            continue;
        };
        let Ok(img) = reader.decode() else {
            continue;
        };
        return Some(img.to_rgba8());
    }
    None
}

pub fn wallpaper_sample() -> WallpaperSampleDto {
    let candidates = candidate_paths();
    if candidates.is_empty() {
        return fail("找不到可用的壁纸文件（SPI/注册表/TranscodedWallpaper）");
    }
    let mut last_err = String::new();
    for path in &candidates {
        match sample_average(path) {
            Ok((r, g, b)) => {
                return WallpaperSampleDto {
                    ok: true,
                    path: path.display().to_string(),
                    r,
                    g,
                    b,
                    hint: String::new(),
                };
            }
            Err(e) => last_err = format!("{}: {e}", path.display()),
        }
    }
    fail(last_err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fail_shape() {
        let d = fail("x");
        assert!(!d.ok);
        assert_eq!(d.hint, "x");
    }

    #[test]
    fn flat_white_capture_is_not_usable() {
        let white = RgbaImage::from_pixel(8, 8, Rgba([255, 255, 255, 255]));
        assert!(!is_usable_capture(&white));
        let black = RgbaImage::from_pixel(8, 8, Rgba([0, 0, 0, 255]));
        assert!(!is_usable_capture(&black));
        let chroma = RgbaImage::from_fn(8, 8, |x, _| {
            Rgba([if x < 4 { 40 } else { 200 }, 80, 160, 255])
        });
        assert!(is_usable_capture(&chroma));
    }
}
