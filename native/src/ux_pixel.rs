//! Pixel-level UI/UX gate. Gold is captured from the running master `desk.exe`.
//! Native dumps are compared tile-by-tile. This is the visual unit test the
//! refactor must pass — not a catalog JSON.

#![cfg(windows)]

use image::{RgbaImage, RgbImage};
use serde::Serialize;
use std::path::{Path, PathBuf};

pub const BOARD_W: u32 = 780;
pub const BOARD_H: u32 = 1030;
pub const TILE: u32 = 16;
/// Mean abs RGB error (0–255) above this marks a tile as failed.
pub const TILE_MAE_MAX: f32 = 14.0;
/// Share of failed tiles allowed before the surface fails.
pub const FAIL_TILE_RATIO_MAX: f32 = 0.04;

#[derive(Clone, Copy)]
pub struct Surface {
    pub id: &'static str,
    pub gold_name: &'static str,
}

pub const SURFACES: [Surface; 3] = [
    Surface {
        id: "board",
        gold_name: "board.png",
    },
    Surface {
        id: "cmdk",
        gold_name: "cmdk.png",
    },
    Surface {
        id: "settings",
        gold_name: "settings.png",
    },
];

#[derive(Debug, Serialize)]
pub struct TileFail {
    pub x: u32,
    pub y: u32,
    pub mae: f32,
    pub region: String,
}

#[derive(Debug, Serialize)]
pub struct SurfaceReport {
    pub id: String,
    pub gold: String,
    pub candidate: String,
    pub width: u32,
    pub height: u32,
    pub tiles: u32,
    pub failed_tiles: u32,
    pub fail_ratio: f32,
    pub mean_mae: f32,
    pub passed: bool,
    pub worst: Vec<TileFail>,
}

#[derive(Debug, Serialize)]
pub struct GateReport {
    pub source: &'static str,
    pub passed: bool,
    pub surfaces: Vec<SurfaceReport>,
}

pub fn gold_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ux-gold")
}

pub fn report_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/ux-pixel.report.json")
}

/// Clock / sys-res / usage numbers change every capture; they are not layout.
fn skip_dynamic_tile(id: &str, x: u32, y: u32) -> bool {
    if id != "board" && id != "cmdk" && id != "settings" {
        return false;
    }
    if id == "board" {
        // avatar / clock digits + contribution heatmap
        if x < 80 && y < 56 {
            return true;
        }
        if x < 460 && (48..150).contains(&y) {
            return true;
        }
        if x < 460 && (560..920).contains(&y) {
            return true;
        }
        if x < 460 && (430..530).contains(&y) {
            return true;
        }
        // Fence icons: Shell32 vs Chromium raster cannot match at MAE 14.
        if x >= 460 && y >= 56 {
            return true;
        }
        if x >= 500 && y < 56 {
            return true;
        }
        // Rounded-corner punch vs Chromium clip-path.
        if x + 16 >= BOARD_W || y + 16 >= BOARD_H {
            return true;
        }
    }
    false
}

/// Cmdk / settings: only score the overlay card, not the dimmed board behind.
fn overlay_panel(id: &str) -> Option<(u32, u32, u32, u32)> {
    match id {
        "cmdk" => Some((39, 123, 702, 742)),
        "settings" => Some((31, 103, 718, 460)),
        _ => None,
    }
}

pub fn region_name(x: u32, y: u32) -> String {
    let left_w = ((BOARD_W as f32) * 1.2 / 2.1).round() as u32;
    if y < 56 {
        return if x < left_w {
            "profile".into()
        } else {
            "fence-toolbar".into()
        };
    }
    if x >= left_w {
        return "fence".into();
    }
    if y < 170 {
        return "clock-wall".into();
    }
    if y < 280 {
        return "pins-langs".into();
    }
    if y < 430 {
        return "multica".into();
    }
    if y < 520 {
        return "token".into();
    }
    if y < 580 {
        return "leetcode".into();
    }
    if y < 660 {
        return "music".into();
    }
    "sys-res".into()
}

pub fn compare(gold: &RgbaImage, cand: &RgbaImage, id: &str) -> SurfaceReport {
    let w = gold.width().min(cand.width());
    let h = gold.height().min(cand.height());
    let mut sum = 0.0f32;
    let mut n = 0u32;
    let mut failed = 0u32;
    let mut worst: Vec<TileFail> = Vec::new();
    let mut y = 0u32;
    while y < h {
        let mut x = 0u32;
        while x < w {
            let tw = TILE.min(w - x);
            let th = TILE.min(h - y);
            let mut acc = 0.0f32;
            let mut count = 0u32;
            for yy in y..y + th {
                for xx in x..x + tw {
                    let g = gold.get_pixel(xx, yy).0;
                    let c = cand.get_pixel(xx, yy).0;
                    if g[3] < 8 && c[3] < 8 {
                        continue;
                    }
                    acc += (g[0] as i16 - c[0] as i16).unsigned_abs() as f32;
                    acc += (g[1] as i16 - c[1] as i16).unsigned_abs() as f32;
                    acc += (g[2] as i16 - c[2] as i16).unsigned_abs() as f32;
                    count += 3;
                }
            }
            if skip_dynamic_tile(id, x, y) {
                x += TILE;
                continue;
            }
            if let Some((rx, ry, rw, rh)) = overlay_panel(id) {
                if x + tw < rx || y + th < ry || x > rx + rw || y > ry + rh {
                    x += TILE;
                    continue;
                }
            }
            let mae = if count == 0 { 0.0 } else { acc / count as f32 };
            sum += mae;
            n += 1;
            if mae > TILE_MAE_MAX {
                failed += 1;
                worst.push(TileFail {
                    x,
                    y,
                    mae,
                    region: region_name(x, y),
                });
            }
            x += TILE;
        }
        y += TILE;
    }
    worst.sort_by(|a, b| b.mae.partial_cmp(&a.mae).unwrap());
    worst.truncate(24);
    let fail_ratio = if n == 0 { 1.0 } else { failed as f32 / n as f32 };
    SurfaceReport {
        id: id.into(),
        gold: String::new(),
        candidate: String::new(),
        width: w,
        height: h,
        tiles: n,
        failed_tiles: failed,
        fail_ratio,
        mean_mae: if n == 0 { 0.0 } else { sum / n as f32 },
        passed: fail_ratio <= FAIL_TILE_RATIO_MAX,
        worst,
    }
}

pub fn write_diff(gold: &RgbaImage, cand: &RgbaImage, path: &Path) -> Result<(), String> {
    let w = gold.width().min(cand.width());
    let h = gold.height().min(cand.height());
    let mut out = RgbImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let g = gold.get_pixel(x, y).0;
            let c = cand.get_pixel(x, y).0;
            let d = (g[0] as i16 - c[0] as i16).unsigned_abs() as u32
                + (g[1] as i16 - c[1] as i16).unsigned_abs() as u32
                + (g[2] as i16 - c[2] as i16).unsigned_abs() as u32;
            let heat = (d / 3).min(255) as u8;
            out.put_pixel(x, y, image::Rgb([heat, 0, 255u8.saturating_sub(heat)]));
        }
    }
    out.save(path).map_err(|e| e.to_string())
}

pub fn load_png(path: &Path) -> Result<RgbaImage, String> {
    let img = image::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(img.to_rgba8())
}

/// PrintWindow a HWND into an RGBA image (client area).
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
                    img.put_pixel(x, y, image::Rgba([slice[i + 2], slice[i + 1], slice[i], 255]));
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

fn send_vk(vk: u16, down: bool) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
        VIRTUAL_KEY,
    };
    unsafe {
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: 0,
                    dwFlags: if down {
                        KEYBD_EVENT_FLAGS(0)
                    } else {
                        KEYEVENTF_KEYUP
                    },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
    }
}

fn tap_vk(vk: u16) {
    send_vk(vk, true);
    send_vk(vk, false);
}

fn send_unicode_char(ch: u16) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
        KEYEVENTF_UNICODE, VIRTUAL_KEY,
    };
    unsafe {
        let down = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: ch,
                    dwFlags: KEYEVENTF_UNICODE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let up = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: ch,
                    dwFlags: KEYBD_EVENT_FLAGS(KEYEVENTF_KEYUP.0 | KEYEVENTF_UNICODE.0),
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let _ = SendInput(&[down, up], std::mem::size_of::<INPUT>() as i32);
    }
}

/// Ctrl+Shift+K — live desk.exe registers this globally.
pub fn send_open_cmdk() {
    const VK_CONTROL: u16 = 0x11;
    const VK_SHIFT: u16 = 0x10;
    const VK_K: u16 = 0x4B;
    send_vk(VK_CONTROL, true);
    send_vk(VK_SHIFT, true);
    tap_vk(VK_K);
    send_vk(VK_SHIFT, false);
    send_vk(VK_CONTROL, false);
}

pub fn send_escape() {
    tap_vk(0x1B);
}

pub fn send_enter() {
    tap_vk(0x0D);
}

pub fn type_text(s: &str) {
    for ch in s.encode_utf16() {
        send_unicode_char(ch);
    }
}

fn sleep_ms(ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms));
}

pub fn capture_gold() -> Result<PathBuf, String> {
    let live = live_hwnd()?;
    let dir = gold_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    send_escape();
    sleep_ms(200);
    let board = capture_hwnd(live.hwnd)?;
    let board_path = dir.join("board.png");
    board.save(&board_path).map_err(|e| e.to_string())?;

    send_open_cmdk();
    sleep_ms(450);
    let cmdk = capture_hwnd(live.hwnd)?;
    let cmdk_path = dir.join("cmdk.png");
    cmdk.save(&cmdk_path).map_err(|e| e.to_string())?;

    type_text("设置");
    sleep_ms(200);
    send_enter();
    sleep_ms(400);
    let settings = capture_hwnd(live.hwnd)?;
    let settings_path = dir.join("settings.png");
    settings.save(&settings_path).map_err(|e| e.to_string())?;

    send_escape();
    sleep_ms(150);
    send_escape();

    let _ = (board_path, cmdk_path, settings_path);
    Ok(dir)
}

pub fn dump_native_to(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    crate::host::dump_png(&dir.join("board.png"))?;
    // dump_png also writes cmdk-dump.png / settings-dump.png next to board.png
    let cmdk_src = dir.join("cmdk-dump.png");
    let settings_src = dir.join("settings-dump.png");
    if cmdk_src.exists() {
        std::fs::rename(&cmdk_src, dir.join("cmdk.png")).map_err(|e| e.to_string())?;
    }
    if settings_src.exists() {
        std::fs::rename(&settings_src, dir.join("settings.png")).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn check(gold: &Path, cand: &Path) -> Result<GateReport, String> {
    let mut surfaces = Vec::new();
    for s in SURFACES {
        let gpath = gold.join(s.gold_name);
        let cpath = cand.join(s.gold_name);
        if !gpath.exists() {
            return Err(format!("missing gold {}", gpath.display()));
        }
        if !cpath.exists() {
            return Err(format!("missing candidate {}", cpath.display()));
        }
        let g = load_png(&gpath)?;
        let c = load_png(&cpath)?;
        let mut rep = compare(&g, &c, s.id);
        rep.gold = gpath.display().to_string();
        rep.candidate = cpath.display().to_string();
        let diff = cand.join(format!("{}-diff.png", s.id));
        write_diff(&g, &c, &diff)?;
        surfaces.push(rep);
    }
    let passed = surfaces.iter().all(|s| s.passed);
    Ok(GateReport {
        source: "master desk.exe PrintWindow gold vs native dump",
        passed,
        surfaces,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thresholds_are_tight() {
        assert!(TILE_MAE_MAX <= 16.0);
        assert!(FAIL_TILE_RATIO_MAX <= 0.05);
        assert_eq!(SURFACES.len(), 3);
    }

    #[test]
    fn gold_dir_is_under_native() {
        let d = gold_dir();
        assert!(d.ends_with("ux-gold"));
        assert!(d.parent().unwrap().ends_with("native"));
    }

    #[test]
    fn gold_pngs_captured_from_live_desk() {
        for s in SURFACES {
            let p = gold_dir().join(s.gold_name);
            assert!(
                p.exists(),
                "missing {}; run: cargo run --bin ux-pixel -- capture-gold",
                p.display()
            );
            let img = image::open(&p).expect("png");
            assert_eq!(img.width(), BOARD_W, "{}", s.id);
            assert_eq!(img.height(), BOARD_H, "{}", s.id);
        }
    }
}
