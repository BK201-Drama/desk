//! Software framebuffer helpers + GDI text (CJK). Used only on the UI thread.

#![cfg(windows)]

use image::RgbaImage;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HANDLE, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, DrawTextW,
    FillRect, GetStockObject, SelectObject, SetBkMode, SetTextColor, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    DIB_RGB_COLORS, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FW_MEDIUM,
    FW_SEMIBOLD, HBITMAP, HBRUSH, HDC, HFONT, OUT_DEFAULT_PRECIS, TRANSPARENT, WHITE_BRUSH,
};

pub const INK: [u8; 4] = [0x1a, 0x23, 0x32, 255];
pub const INK_SOFT: [u8; 4] = [0x3d, 0x4a, 0x5c, 255];
pub const ACCENT: [u8; 4] = [0x2d, 0x6a, 0x4f, 255];
pub const GLASS: [u8; 4] = [248, 250, 252, 184];
pub const MIST: [u8; 4] = [255, 255, 255, 102];
pub const CARD: [u8; 4] = [255, 255, 255, 107];
pub const RIGHT_BG: [u8; 4] = [255, 255, 255, 56];

pub fn fill_rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, c: [u8; 4]) {
    let (iw, ih) = (img.width() as i32, img.height() as i32);
    let x1 = x.max(0);
    let y1 = y.max(0);
    let x2 = (x + w).min(iw);
    let y2 = (y + h).min(ih);
    if x2 <= x1 || y2 <= y1 {
        return;
    }
    for yy in y1..y2 {
        for xx in x1..x2 {
            blend(img, xx as u32, yy as u32, c);
        }
    }
}

pub fn fill_round_rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, r: i32, c: [u8; 4]) {
    let (iw, ih) = (img.width() as i32, img.height() as i32);
    let x1 = x.max(0);
    let y1 = y.max(0);
    let x2 = (x + w).min(iw);
    let y2 = (y + h).min(ih);
    let r = r.max(0);
    for yy in y1..y2 {
        for xx in x1..x2 {
            if round_cover(xx - x, yy - y, w, h, r) > 0.5 {
                blend(img, xx as u32, yy as u32, c);
            }
        }
    }
}

pub fn stroke_round_rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, r: i32, c: [u8; 4]) {
    let (iw, ih) = (img.width() as i32, img.height() as i32);
    let x1 = x.max(0);
    let y1 = y.max(0);
    let x2 = (x + w).min(iw);
    let y2 = (y + h).min(ih);
    for yy in y1..y2 {
        for xx in x1..x2 {
            let lx = xx - x;
            let ly = yy - y;
            let outer = round_cover(lx, ly, w, h, r);
            let inner = round_cover(lx - 1, ly - 1, w - 2, h - 2, (r - 1).max(0));
            if outer > 0.5 && inner < 0.5 {
                blend(img, xx as u32, yy as u32, c);
            }
        }
    }
}

pub fn punch_round_alpha(img: &mut RgbaImage, r: i32) {
    let w = img.width() as i32;
    let h = img.height() as i32;
    for y in 0..h {
        for x in 0..w {
            let cover = round_cover(x, y, w, h, r);
            let p = img.get_pixel_mut(x as u32, y as u32);
            let a = ((p.0[3] as f32) * cover).round() as u8;
            p.0[3] = a;
        }
    }
}

fn round_cover(x: i32, y: i32, w: i32, h: i32, r: i32) -> f32 {
    if r <= 0 {
        return 1.0;
    }
    let r = r as f32;
    let fx = x as f32 + 0.5;
    let fy = y as f32 + 0.5;
    let cx = if fx < r {
        r - fx
    } else if fx > w as f32 - r {
        fx - (w as f32 - r)
    } else {
        0.0
    };
    let cy = if fy < r {
        r - fy
    } else if fy > h as f32 - r {
        fy - (h as f32 - r)
    } else {
        0.0
    };
    if cx == 0.0 || cy == 0.0 {
        return 1.0;
    }
    let d = (cx * cx + cy * cy).sqrt();
    (r + 0.5 - d).clamp(0.0, 1.0)
}

pub fn blend(img: &mut RgbaImage, x: u32, y: u32, c: [u8; 4]) {
    if x >= img.width() || y >= img.height() {
        return;
    }
    let a = c[3] as f32 / 255.0;
    if a <= 0.0 {
        return;
    }
    let p = img.get_pixel_mut(x, y);
    let ia = 1.0 - a;
    p.0[0] = (p.0[0] as f32 * ia + c[0] as f32 * a).round() as u8;
    p.0[1] = (p.0[1] as f32 * ia + c[1] as f32 * a).round() as u8;
    p.0[2] = (p.0[2] as f32 * ia + c[2] as f32 * a).round() as u8;
    p.0[3] = p.0[3].max(c[3]);
}

pub fn blit_round(dst: &mut RgbaImage, src: &RgbaImage, x: i32, y: i32, r: i32) {
    let (iw, ih) = (dst.width() as i32, dst.height() as i32);
    let sw = src.width() as i32;
    let sh = src.height() as i32;
    for sy in 0..sh {
        for sx in 0..sw {
            let dx = x + sx;
            let dy = y + sy;
            if dx < 0 || dy < 0 || dx >= iw || dy >= ih {
                continue;
            }
            let cover = round_cover(sx, sy, sw, sh, r);
            if cover < 0.02 {
                continue;
            }
            let p = src.get_pixel(sx as u32, sy as u32).0;
            let mut c = p;
            c[3] = ((c[3] as f32) * cover).round() as u8;
            blend(dst, dx as u32, dy as u32, c);
        }
    }
}

/// `start`/`sweep` in turns, 0 = 12 o'clock, clockwise. 1.0 = full ring.
pub fn fill_ring(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    r_outer: i32,
    r_inner: i32,
    start: f32,
    sweep: f32,
    c: [u8; 4],
) {
    if r_outer <= 0 || sweep <= 0.0 {
        return;
    }
    let (iw, ih) = (img.width() as i32, img.height() as i32);
    let ro = r_outer as f32;
    let ri = r_inner.max(0) as f32;
    let a0 = -std::f32::consts::FRAC_PI_2 + start * std::f32::consts::TAU;
    let sweep = sweep.clamp(0.0, 1.0);
    let a1 = a0 + sweep * std::f32::consts::TAU;
    let x1 = (cx - r_outer).max(0);
    let y1 = (cy - r_outer).max(0);
    let x2 = (cx + r_outer + 1).min(iw);
    let y2 = (cy + r_outer + 1).min(ih);
    for yy in y1..y2 {
        for xx in x1..x2 {
            let dx = xx as f32 + 0.5 - cx as f32;
            let dy = yy as f32 + 0.5 - cy as f32;
            let d = (dx * dx + dy * dy).sqrt();
            if d > ro + 0.45 || d < ri - 0.45 {
                continue;
            }
            let mut ang = dy.atan2(dx);
            while ang < a0 {
                ang += std::f32::consts::TAU;
            }
            if ang > a1 + 0.02 {
                continue;
            }
            let edge = (ro + 0.5 - d).clamp(0.0, 1.0) * (d - (ri - 0.5)).clamp(0.0, 1.0);
            if edge < 0.02 {
                continue;
            }
            let mut col = c;
            col[3] = ((col[3] as f32) * edge).round() as u8;
            blend(img, xx as u32, yy as u32, col);
        }
    }
}

pub fn blit(dst: &mut RgbaImage, src: &RgbaImage, x: i32, y: i32) {
    for (sy, row) in src.enumerate_rows() {
        for (sx, _, p) in row {
            let dx = x + sx as i32;
            let dy = y + sy as i32;
            if dx < 0 || dy < 0 {
                continue;
            }
            blend(dst, dx as u32, dy as u32, p.0);
        }
    }
}

pub fn overlay_rgba(img: &mut RgbaImage, c: [u8; 4]) {
    let a = c[3] as f32 / 255.0;
    if a <= 0.0 {
        return;
    }
    for p in img.pixels_mut() {
        let ia = 1.0 - a;
        p.0[0] = (p.0[0] as f32 * ia + c[0] as f32 * a).round() as u8;
        p.0[1] = (p.0[1] as f32 * ia + c[1] as f32 * a).round() as u8;
        p.0[2] = (p.0[2] as f32 * ia + c[2] as f32 * a).round() as u8;
        p.0[3] = 255;
    }
}

pub fn text(
    img: &mut RgbaImage,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    s: &str,
    color: [u8; 4],
    px: i32,
    semibold: bool,
) {
    text_face(img, x, y, w, h, s, color, px, semibold, false);
}

pub fn text_mono(
    img: &mut RgbaImage,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    s: &str,
    color: [u8; 4],
    px: i32,
    semibold: bool,
) {
    text_face(img, x, y, w, h, s, color, px, semibold, true);
}

fn text_face(
    img: &mut RgbaImage,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    s: &str,
    color: [u8; 4],
    px: i32,
    semibold: bool,
    mono: bool,
) {
    if w <= 0 || h <= 0 || s.is_empty() {
        return;
    }
    let Some(mask) = gdi_text_mask(w, h, s, px, semibold, mono) else {
        return;
    };
    let (iw, ih) = (img.width() as i32, img.height() as i32);
    for yy in 0..h {
        for xx in 0..w {
            let dx = x + xx;
            let dy = y + yy;
            if dx < 0 || dy < 0 || dx >= iw || dy >= ih {
                continue;
            }
            let cover = mask[(yy * w + xx) as usize] as f32 / 255.0;
            if cover < 0.02 {
                continue;
            }
            let mut c = color;
            c[3] = ((c[3] as f32) * cover).round() as u8;
            blend(img, dx as u32, dy as u32, c);
        }
    }
}

fn gdi_text_mask(w: i32, h: i32, s: &str, px: i32, semibold: bool, mono: bool) -> Option<Vec<u8>> {
    unsafe {
        let hdc = CreateCompatibleDC(None);
        if hdc.is_invalid() {
            return None;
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
        let hbmp = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, HANDLE::default(), 0);
        let Ok(hbmp) = hbmp else {
            let _ = DeleteDC(hdc);
            return None;
        };
        let old = SelectObject(hdc, hbmp);
        // White background, black glyphs → coverage = 1 - luma
        fill_white(hdc, w, h);
        let weight = if semibold { FW_SEMIBOLD } else { FW_MEDIUM };
        let face = if mono {
            w!("Cascadia Mono")
        } else {
            w!("Segoe UI")
        };
        let font = CreateFontW(
            px,
            0,
            0,
            0,
            weight.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            CLEARTYPE_QUALITY.0 as u32,
            DEFAULT_PITCH.0 as u32,
            face,
        );
        let old_font = if font.is_invalid() {
            None
        } else {
            Some(SelectObject(hdc, font))
        };
        let _ = SetBkMode(hdc, TRANSPARENT);
        let _ = SetTextColor(hdc, COLORREF(0x000000));
        let mut buf: Vec<u16> = s.encode_utf16().collect();
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        let flags = if mono {
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX
        } else {
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS
        };
        let _ = DrawTextW(hdc, &mut buf, &mut rc, flags);
        if let Some(of) = old_font {
            let _ = SelectObject(hdc, of);
        }
        if !font.is_invalid() {
            let _ = DeleteObject(font);
        }
        let mut mask = vec![0u8; (w * h) as usize];
        if !bits.is_null() {
            let src = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
            for i in 0..(w * h) as usize {
                let b = src[i * 4] as u32;
                let g = src[i * 4 + 1] as u32;
                let r = src[i * 4 + 2] as u32;
                let luma = (r + g + b) / 3;
                mask[i] = 255u8.saturating_sub(luma as u8);
            }
        }
        let _ = SelectObject(hdc, old);
        let _ = DeleteObject(hbmp);
        let _ = DeleteDC(hdc);
        Some(mask)
    }
}

unsafe fn fill_white(hdc: HDC, w: i32, h: i32) {
    let rc = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };
    let brush = GetStockObject(WHITE_BRUSH);
    let _ = FillRect(hdc, &rc, HBRUSH(brush.0));
}

pub fn to_premultiplied_bgra(img: &RgbaImage) -> Vec<u8> {
    let mut out = Vec::with_capacity((img.width() * img.height() * 4) as usize);
    for p in img.pixels() {
        let a = p.0[3] as u16;
        out.push(((p.0[2] as u16 * a) / 255) as u8);
        out.push(((p.0[1] as u16 * a) / 255) as u8);
        out.push(((p.0[0] as u16 * a) / 255) as u8);
        out.push(p.0[3]);
    }
    out
}

#[allow(dead_code)]
pub fn _keep_gdi_types(h: (HBITMAP, HFONT, HBRUSH)) {
    let _ = h;
}
