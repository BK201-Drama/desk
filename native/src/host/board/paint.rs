//! Draw helpers over D2D. No plugin IO, no hit routing.
#![cfg(windows)]

use super::*;

pub(super) fn lh_of(img: &Frame, px: f32, face: u8) -> f32 {
    line_height_normal(img, px, face)
}

pub(super) fn base_of(img: &Frame, px: f32, face: u8, line_h: Option<f32>) -> f32 {
    baseline_offset(img, px, face, line_h)
}

/// Draw text with a CSS line-box top.
#[allow(clippy::too_many_arguments)]
pub(super) fn txt(
    img: &mut Frame,
    x: f32,
    y: f32,
    w: f32,
    s: &str,
    color: [u8; 4],
    px: f32,
    weight: i32,
    face: u8,
    align: u8,
    tracking_em: f32,
    line_h: Option<f32>,
) {
    text_ex(
        img,
        x,
        y,
        w.max(1.0),
        s,
        color,
        px,
        weight,
        face,
        align,
        tracking_em,
        line_h,
        None,
    );
}

/// Draw text at an explicit CSS baseline (for baseline-aligned inline runs).
#[allow(clippy::too_many_arguments)]
pub(super) fn txt_base(
    img: &mut Frame,
    x: f32,
    w: f32,
    baseline_y: f32,
    s: &str,
    color: [u8; 4],
    px: f32,
    weight: i32,
    face: u8,
    align: u8,
    tracking_em: f32,
) {
    text_ex(
        img,
        x,
        baseline_y,
        w.max(1.0),
        s,
        color,
        px,
        weight,
        face,
        align,
        tracking_em,
        None,
        Some(baseline_y),
    );
}

/// CSS 1-device-pixel border in CSS px (Chromium zoom snaps 1px borders to 1 device px).
pub(super) fn bp(img: &Frame) -> f32 {
    1.0 / img.zoom
}

/// Draw `s` vertically centered in the box `y..y+h` (CSS line-height normal).
#[allow(clippy::too_many_arguments)]
pub(super) fn txt_vc(
    img: &mut Frame,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    s: &str,
    color: [u8; 4],
    px: f32,
    weight: i32,
    face: u8,
    align: u8,
    tracking_em: f32,
) {
    let lh = lh_of(img, px, face);
    let top = y + (h - lh) * 0.5;
    txt(
        img,
        x,
        top,
        w,
        s,
        color,
        px,
        weight,
        face,
        align,
        tracking_em,
        None,
    );
}

/// Greedy single-line measure wrap for paragraph text (CJK breaks per char).
pub(super) fn wrap_lines(
    img: &mut Frame,
    s: &str,
    px: f32,
    weight: i32,
    face: u8,
    tracking_em: f32,
    max_w: f32,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for para in s.split('\n') {
        let mut line = String::new();
        for ch in para.chars() {
            let mut probe = line.clone();
            probe.push(ch);
            let w = measure_f(img, &probe, px, weight, face, tracking_em);
            if !line.is_empty() && w > max_w {
                out.push(line);
                line = ch.to_string();
            } else {
                line = probe;
            }
        }
        if !line.is_empty() || para.is_empty() {
            out.push(line);
        }
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

/// SVG elliptical-arc endpoint parameterization for a circular arc.
/// Returns `(cx, cy, start_angle, delta_angle)` in screen coords (y-down, +angle = clockwise).
pub(super) fn svg_arc(
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    r: f32,
    large_arc: bool,
    sweep: bool,
) -> (f32, f32, f32, f32) {
    let x1p = (x1 - x2) * 0.5;
    let y1p = (y1 - y2) * 0.5;
    let d2 = x1p * x1p + y1p * y1p;
    let r = if d2 > r * r { d2.sqrt() } else { r };
    let coef = ((r * r - d2) / d2.max(1e-6)).max(0.0).sqrt();
    let sign = if large_arc != sweep { 1.0 } else { -1.0 };
    let cxp = sign * coef * y1p;
    let cyp = -sign * coef * x1p;
    let cx = (x1 + x2) * 0.5 + cxp;
    let cy = (y1 + y2) * 0.5 + cyp;
    let a0 = (y1 - cy).atan2(x1 - cx);
    let a1 = (y2 - cy).atan2(x2 - cx);
    let tau = std::f32::consts::TAU;
    let mut delta = a1 - a0;
    if sweep {
        while delta <= 0.0 {
            delta += tau;
        }
    } else {
        while delta >= 0.0 {
            delta -= tau;
        }
    }
    (cx, cy, a0, delta)
}

/// Border-box inset stroke (1 device px unless `thickness` given).
pub(super) fn box_border(
    img: &mut Frame,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    color: [u8; 4],
    dashed: bool,
) {
    let t = bp(img);
    stroke_inside_round_rect_f(img, x, y, w, h, r, t, color, dashed);
}

pub(super) fn fill_box(img: &mut Frame, x: f32, y: f32, w: f32, h: f32, r: f32, color: [u8; 4]) {
    fill_round_rect_f(img, x, y, w, h, r, color);
}

pub(super) fn blit_fit_f_cached(
    img: &mut Frame,
    key: &str,
    src: &RgbaImage,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
) {
    img.blit_fit_cached(
        key,
        src,
        x.round() as i32,
        y.round() as i32,
        w.round() as i32,
        h.round() as i32,
        r.round() as i32,
    );
}

pub(super) fn blit_cached_dest_f(
    img: &mut Frame,
    key: &str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> bool {
    img.blit_cached_dest(
        key,
        x.round() as i32,
        y.round() as i32,
        w.round() as i32,
        h.round() as i32,
    )
}

pub(super) fn blend_rgba(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    let t = t.clamp(0.0, 1.0);
    let mut out = [0u8; 4];
    for i in 0..4 {
        out[i] = ((a[i] as f32) + ((b[i] as f32) - (a[i] as f32)) * t).round() as u8;
    }
    out
}

pub(super) fn sample_hash(img: &RgbaImage) -> u64 {
    let raw = img.as_raw();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let step = (raw.len() / 64).max(1);
    let mut i = 0;
    while i < raw.len() {
        h ^= raw[i] as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
        i += step;
    }
    h
}

pub(super) fn load_icon_image(path: &str) -> Option<RgbaImage> {
    let Ok(raw) = image::open(path) else {
        return None;
    };
    let px = (24.0 * crate::ux_css::zoom()).round().max(24.0) as u32;
    Some(imageops::resize(
        &raw.to_rgba8(),
        px,
        px,
        imageops::FilterType::CatmullRom,
    ))
}

pub(super) fn fence_block_box_h(
    b: f32,
    row_h: f32,
    items_len: usize,
    rows: u32,
    collapsed: bool,
) -> f32 {
    let visible = if collapsed { 0 } else { (rows as usize) * 4 };
    let shown = items_len.min(visible);
    let used_rows = if collapsed || shown == 0 {
        0
    } else {
        ((shown as i32) + 3) / 4
    };
    let grid_h = if collapsed {
        0.0
    } else {
        6.0 + used_rows as f32 * row_h + (used_rows.saturating_sub(1)) as f32 * 3.0
    };
    let title_h = 15.0f32;
    b * 2.0 + 2.0 + 3.0 + title_h + grid_h
}

pub(super) fn paint_bar_row(img: &mut Frame, x: f32, y: f32, w: f32, title: &str, used: f64) {
    let pct = if used.is_finite() {
        used.clamp(0.0, 100.0)
    } else {
        0.0
    };
    let lh10 = lh_of(img, 10.0, FACE_UI);
    let pct_s = format!("{}% used", pct.round() as i32);
    let pct_w = measure_f(img, &pct_s, 10.0, 600, FACE_UI, 0.0);
    let title_w = (w - pct_w - 8.0).max(12.0);
    txt(
        img, x, y, title_w, title, INK, 10.0, 600, FACE_UI, A_LEFT, 0.0, None,
    );
    txt(
        img, x, y, w, &pct_s, INK_SOFT, 10.0, 600, FACE_UI, A_RIGHT, 0.0, None,
    );
    let bar_y = y + lh10 + 3.0;
    fill_box(img, x, bar_y, w, 3.0, 1.5, [26, 35, 50, 26]);
    let fw = (w as f64 * pct / 100.0) as f32;
    if fw > 0.0 {
        fill_box(img, x, bar_y, fw.max(1.0), 3.0, 1.5, [107, 140, 174, 255]);
    }
}

pub(super) fn cache_sync_hint(file: &str) -> String {
    let Ok(dir) = crate::paths::app_data_dir() else {
        return String::new();
    };
    let Ok(meta) = std::fs::metadata(dir.join(file)) else {
        return String::new();
    };
    let Ok(modified) = meta.modified() else {
        return String::new();
    };
    let dt: chrono::DateTime<Local> = modified.into();
    format!("同步 {:02}:{:02}", dt.hour(), dt.minute())
}

pub(super) fn format_bytes(n: u64) -> String {
    if n == 0 {
        return "0 B".into();
    }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut i = 0usize;
    while v >= 1024.0 && i + 1 < units.len() {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 || v >= 10.0 {
        format!("{:.0} {}", v, units[i])
    } else {
        format!("{:.1} {}", v, units[i])
    }
}

pub(super) fn short_app_name(name: &str) -> String {
    let n = name
        .strip_suffix(".exe")
        .or_else(|| name.strip_suffix(".EXE"))
        .unwrap_or(name)
        .trim();
    let key = n.to_ascii_lowercase();
    match key.as_str() {
        "msedgewebview2" => "edge".into(),
        "microsoftedgeupdate" => "edge-upd".into(),
        "cursor" => "Cursor".into(),
        "code" => "Code".into(),
        _ if n.chars().count() > 8 => {
            let s: String = n.chars().take(7).collect();
            format!("{s}…")
        }
        _ => n.to_string(),
    }
}

pub(super) fn format_mem_sub(used: u64, total: u64) -> String {
    let g = |n: u64| {
        let v = n as f64 / 1024.0 / 1024.0 / 1024.0;
        if v >= 10.0 {
            format!("{:.0}", v)
        } else {
            format!("{:.1}", v)
        }
    };
    format!("{}/{}G", g(used), g(total))
}

pub(super) fn format_rate(bps: f64) -> String {
    if !bps.is_finite() || bps < 0.0 {
        return "0".into();
    }
    if bps < 1000.0 {
        return format!("{}", bps.round() as i64);
    }
    if bps < 1_000_000.0 {
        let k = bps / 1000.0;
        if k >= 10.0 {
            format!("{}K", k.round() as i64)
        } else {
            format!("{k:.1}K")
        }
    } else {
        let m = bps / 1_000_000.0;
        if m >= 10.0 {
            format!("{}M", m.round() as i64)
        } else {
            format!("{m:.1}M")
        }
    }
}

mod icons;
mod spark;
pub(crate) use icons::*;
pub(crate) use spark::*;
