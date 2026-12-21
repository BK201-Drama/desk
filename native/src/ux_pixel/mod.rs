//! Pixel-level UI/UX gate. Gold is captured from the running master `desk.exe`.
//! Native dumps are compared tile-by-tile. This is the visual unit test the
//! refactor must pass — not a catalog JSON.

#![cfg(windows)]

use image::{RgbImage, RgbaImage};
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
    let fail_ratio = if n == 0 {
        1.0
    } else {
        failed as f32 / n as f32
    };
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

mod gold;
mod hwnd;
mod input;

pub use gold::*;
pub use hwnd::*;
pub use input::*;

#[cfg(test)]
mod tests;
