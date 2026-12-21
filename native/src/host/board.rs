//! Coder-preset board: glass + left panels + fence. Reads production JSON; never HideIcons.

#![cfg(windows)]

use super::d2d::Frame;
use super::draw::{
    asc_css, baseline_offset, blit_fit, fill_rect, fill_ring, fill_ring_f, fill_round_rect,
    fill_round_rect_f, fill_triangle, force_opaque_interior, line_height_normal, measure,
    fill_polygon, measure_f, pop_clip, punch_round_alpha, push_clip, stroke_ellipse,
    stroke_arc_f, stroke_inside_round_rect_f, stroke_line, stroke_path_f, stroke_polyline_f,
    stroke_lines, stroke_round_rect, stroke_round_rect_dashed, stroke_round_rect_w, text,
    text_center, text_ex, text_mono, text_mono_w, text_tracked, x_height_css, ACCENT, CARD,
    FACE_CODE, FACE_MONO, FACE_SYMBOL, FACE_UI, INK, INK_SOFT, MIST, RIGHT_BG,
};
use crate::domain::cursor::CursorUsage;
use crate::domain::fence::{FenceDto, FenceItemDto};
use crate::domain::github::GithubSnapshotDto;
use crate::domain::leetcode::LeetCodeDaily;
use crate::domain::multica::MulticaSnapshotDto;
use crate::domain::qqmusic::QqmusicNowPlaying;
use crate::domain::remind::ReminderDto;
use crate::domain::sys_res::SysResSnapshotDto;
use crate::domain::wallpaper::wallpaper_rgba;
use crate::glass::{Glass, GlassParams};
use crate::plugin::{enabled, ids_from_snapshot, is_left_slot, Slot};
use crate::store::{LayoutScheme, State, Theme};
use chrono::{Datelike, Local, Timelike};
use image::{imageops, RgbaImage};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const BOARD_W: i32 = 780;
pub const BOARD_H: i32 = 1030;
/// Effective zoom from master CSS capture (`native/ux-css/layout.json`).
/// `html, body { zoom: 1.28 }` compounds — do not hardcode 1.28.
pub fn zoom() -> f32 {
    crate::ux_css::zoom()
}
const RADIUS: i32 = 14;

pub fn to_css(px: i32) -> i32 {
    crate::ux_css::css_px(px)
}

/// CSS-space rectangle (x, y, w, h).
pub type CssRect = (i32, i32, i32, i32);

fn union_rect(a: Option<CssRect>, b: CssRect) -> Option<CssRect> {
    Some(match a {
        None => b,
        Some(x) => {
            let x0 = x.0.min(b.0);
            let y0 = x.1.min(b.1);
            let x1 = (x.0 + x.2).max(b.0 + b.2);
            let y1 = (x.1 + x.3).max(b.1 + b.3);
            (x0, y0, x1 - x0, y1 - y0)
        }
    })
}

fn expand_rect(r: CssRect, pad: i32) -> CssRect {
    (r.0 - pad, r.1 - pad, r.2 + pad * 2, r.3 + pad * 2)
}

fn rects_intersect(a: CssRect, b: CssRect) -> bool {
    a.0 < b.0 + b.2 && a.0 + a.2 > b.0 && a.1 < b.1 + b.3 && a.1 + a.3 > b.1
}

fn rect_contains(outer: CssRect, inner: CssRect) -> bool {
    inner.0 >= outer.0
        && inner.1 >= outer.1
        && inner.0 + inner.2 <= outer.0 + outer.2
        && inner.1 + inner.3 <= outer.1 + outer.3
}

/// Pad around a fence cell so 1.04 scale + `0 2px 6px` shadow is inside the dirty rect.
const HOVER_PAD: i32 = 12;
/// `.fence-app:hover { background: rgba(255,255,255,0.5) }` — instant, not faded.
const FENCE_HOVER_BG_A: u8 = 128;

/// Exclusive hover plus abandoned cells that still need an idle redraw.
/// Fast sweeps used to leave several white cells because only one `anim_prev`
/// was tracked and the first animation frame painted the old cell at full hover.
struct HoverTrail {
    current: Option<CssRect>,
    stale: Vec<CssRect>,
}

impl HoverTrail {
    fn new() -> Self {
        Self {
            current: None,
            stale: Vec::new(),
        }
    }

    fn move_to(&mut self, next: Option<CssRect>) -> bool {
        if self.current == next {
            return false;
        }
        if let Some(old) = self.current {
            if Some(old) != next && !self.stale.iter().any(|s| *s == old) {
                self.stale.push(old);
            }
        }
        if let Some(n) = next {
            self.stale.retain(|s| *s != n);
        }
        self.current = next;
        const CAP: usize = 16;
        if self.stale.len() > CAP {
            let extra = self.stale.len() - CAP;
            self.stale.drain(0..extra);
        }
        true
    }

    fn is_current(&self, r: CssRect) -> bool {
        self.current == Some(r)
    }

    fn is_stale(&self, r: CssRect) -> bool {
        self.stale.iter().any(|s| *s == r)
    }

    fn dirty(&self) -> Option<CssRect> {
        let mut r = self.current.map(|c| expand_rect(c, HOVER_PAD));
        for s in &self.stale {
            r = union_rect(r, expand_rect(*s, HOVER_PAD));
        }
        r
    }

    fn forget_painted(&mut self, clip: CssRect) {
        self.stale
            .retain(|s| !rect_contains(clip, expand_rect(*s, HOVER_PAD)));
    }

    fn clear_painted(&mut self) {
        self.stale.clear();
    }
}

fn fence_hover_bg_alpha(is_current: bool) -> u8 {
    if is_current {
        FENCE_HOVER_BG_A
    } else {
        0
    }
}

fn ease_out(p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    p * p * (3.0 - 2.0 * p)
}

const A_LEFT: u8 = 0;
const A_CENTER: u8 = 1;
const A_RIGHT: u8 = 2;

fn lh_of(img: &Frame, px: f32, face: u8) -> f32 {
    line_height_normal(img, px, face)
}

fn base_of(img: &Frame, px: f32, face: u8, line_h: Option<f32>) -> f32 {
    baseline_offset(img, px, face, line_h)
}

/// Draw text with a CSS line-box top.
#[allow(clippy::too_many_arguments)]
fn txt(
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
        img, x, y, w.max(1.0), s, color, px, weight, face, align, tracking_em, line_h, None,
    );
}

/// Draw text at an explicit CSS baseline (for baseline-aligned inline runs).
#[allow(clippy::too_many_arguments)]
fn txt_base(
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
fn bp(img: &Frame) -> f32 {
    1.0 / img.zoom
}

/// Draw `s` vertically centered in the box `y..y+h` (CSS line-height normal).
#[allow(clippy::too_many_arguments)]
fn txt_vc(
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
    txt(img, x, top, w, s, color, px, weight, face, align, tracking_em, None);
}

/// Greedy single-line measure wrap for paragraph text (CJK breaks per char).
fn wrap_lines(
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
        let mut line_w = 0.0f32;
        for ch in para.chars() {
            let mut probe = line.clone();
            probe.push(ch);
            let w = measure_f(img, &probe, px, weight, face, tracking_em);
            if !line.is_empty() && w > max_w {
                out.push(line);
                line = ch.to_string();
                line_w = measure_f(img, &line, px, weight, face, tracking_em);
            } else {
                line = probe;
                line_w = w;
            }
            let _ = line_w;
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
fn svg_arc(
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
fn box_border(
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

fn fill_box(
    img: &mut Frame,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    color: [u8; 4],
) {
    fill_round_rect_f(img, x, y, w, h, r, color);
}

fn blit_fit_f(
    img: &mut Frame,
    src: &RgbaImage,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
) {
    blit_fit(
        img,
        src,
        x.round() as i32,
        y.round() as i32,
        w.round() as i32,
        h.round() as i32,
        r.round() as i32,
    );
}

fn blit_fit_f_cached(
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

fn blend_rgba(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    let t = t.clamp(0.0, 1.0);
    let mut out = [0u8; 4];
    for i in 0..4 {
        out[i] = ((a[i] as f32) + ((b[i] as f32) - (a[i] as f32)) * t).round() as u8;
    }
    out
}

fn sample_hash(img: &RgbaImage) -> u64 {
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

fn load_icon_image(path: &str) -> Option<RgbaImage> {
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

fn fence_block_box_h(b: f32, row_h: f32, items_len: usize, rows: u32, collapsed: bool) -> f32 {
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

fn css_dim(window: i32) -> i32 {
    crate::ux_css::css_px(window)
}

fn css_box_wh(id: &str, fallback: (i32, i32)) -> (i32, i32) {
    crate::ux_css::box_of(id)
        .map(|b| (b.offset_w.round() as i32, b.offset_h.round() as i32))
        .filter(|(w, h)| *w > 4 && *h > 4)
        .unwrap_or(fallback)
}

fn tok(id: &str, fallback: i32) -> i32 {
    crate::ux_css::token_i(id, fallback)
}

const DAYS: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

const CONTRIB: [[u8; 4]; 5] = [
    // CSS --contrib-0: rgba(26, 35, 50, 0.08) → 20/255.
    [26, 35, 50, 20],
    [149, 213, 178, 255],
    [82, 183, 136, 255],
    [45, 106, 79, 255],
    [27, 67, 50, 255],
];

#[derive(Clone)]
pub enum Action {
    Launch { path: String, id: String },
    OpenUrl(String),
    ToggleRemind(String),
    AddRemind,
    ToggleFence(String),
    CmdkRow(usize),
    Reveal(String),
    MusicToggle,
    MusicNext,
    MusicPrev,
    MusicLaunch,
    OpenCmdk,
    OpenSearch,
    ConfirmRestore,
    RestoreDesktop,
    CloseOverlay,
    OpenSettings,
    SettingsTab(usize),
    ToggleTheme,
    ToggleTint,
    ToggleEdit,
    TogglePlugin(String),
    ApplyPreset(String),
    GithubSync,
    ToggleDesktopIcons,
    Noop,
}

#[derive(Clone)]
pub struct Hit {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub action: Action,
}

#[derive(Default, Clone)]
pub struct Live {
    pub github: Option<GithubSnapshotDto>,
    pub cursor: Option<CursorUsage>,
    pub multica: Option<MulticaSnapshotDto>,
    pub remind: Vec<ReminderDto>,
    pub leetcode: Option<LeetCodeDaily>,
    pub fences: Vec<FenceDto>,
    pub recent: Vec<String>,
    pub avatar: Option<Arc<RgbaImage>>,
    pub music: Option<QqmusicNowPlaying>,
    pub music_art: Option<Arc<RgbaImage>>,
    pub sys: Option<SysResSnapshotDto>,
    pub net_down: Vec<f64>,
    pub net_up: Vec<f64>,
}

#[derive(Clone, Debug)]
pub enum Overlay {
    None,
    Cmdk { query: String, selected: usize },
    RemindAdd { title: String },
    Menu { x: i32, y: i32, path: String, id: String },
    FenceSearch { query: String, selected: usize },
    ConfirmRestore,
    Settings { tab: usize, draft: String },
}

impl Default for Overlay {
    fn default() -> Self {
        Overlay::None
    }
}

pub fn load_live() -> Live {
    Live {
        github: crate::domain::github::github_cached(),
        cursor: crate::domain::cursor::cursor_cached(),
        multica: crate::domain::multica::multica_cached(),
        remind: crate::domain::remind::remind_list().unwrap_or_default(),
        leetcode: crate::domain::leetcode::leetcode_daily_cached(),
        fences: crate::domain::fence::collect_fences().unwrap_or_default(),
        recent: crate::domain::recent::recent_list().unwrap_or_default(),
        avatar: load_avatar().map(Arc::new),
        music: None,
        music_art: None,
        sys: Some(crate::domain::sys_res::sys_res_snapshot_now()),
        net_down: Vec::new(),
        net_up: Vec::new(),
    }
}

fn avatar_cache_path() -> Option<std::path::PathBuf> {
    crate::paths::app_data_dir()
        .ok()
        .map(|d| d.join("cache").join("github-avatar"))
}

pub fn load_avatar() -> Option<RgbaImage> {
    let p = avatar_cache_path()?;
    let bytes = std::fs::read(&p).ok()?;
    let raw = image::load_from_memory(&bytes)
        .or_else(|_| image::open(&p))
        .ok()?;
    let px = (28.0 * crate::ux_css::zoom()).round().max(28.0) as u32;
    Some(imageops::resize(
        &raw.to_rgba8(),
        px,
        px,
        imageops::FilterType::Triangle,
    ))
}

pub fn fetch_avatar(url: &str) {
    let Some(dest) = avatar_cache_path() else {
        return;
    };
    if dest.exists() {
        if let Ok(meta) = std::fs::metadata(&dest) {
            if let Ok(modified) = meta.modified() {
                if modified.elapsed().map(|d| d.as_secs() < 86_400).unwrap_or(false) {
                    return;
                }
            }
        }
    }
    let Some(bytes) = (|| {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()?;
        rt.block_on(async { reqwest::get(url).await.ok()?.bytes().await.ok() })
    })() else {
        return;
    };
    if let Some(parent) = dest.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&dest, &bytes);
}

pub fn load_state_readonly() -> State {
    let Ok(dir) = crate::paths::app_data_dir() else {
        return State::default();
    };
    let path = dir.join("state.json");
    if path.exists() {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(state) = serde_json::from_str::<State>(&text) {
                return state;
            }
        }
    }
    crate::store::from_legacy(&dir).unwrap_or_default()
}

pub struct Board {
    pub live: Arc<Mutex<Live>>,
    glass: Option<Glass>,
    icons: HashMap<String, Option<RgbaImage>>,
    hits_left: Vec<Hit>,
    hits_fence: Vec<Hit>,
    hits_overlay: Vec<Hit>,
    hit_clips_left: Vec<Option<CssRect>>,
    hit_clips_fence: Vec<Option<CssRect>>,
    hit_clips_overlay: Vec<Option<CssRect>>,
    hit_dirty_left: Vec<Option<CssRect>>,
    hit_dirty_fence: Vec<Option<CssRect>>,
    hit_dirty_overlay: Vec<Option<CssRect>>,
    hit_dirty_override: Option<CssRect>,
    hover_dirty: Option<CssRect>,
    hit_layer: u8,
    hit_clip: Option<CssRect>,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    theme: Theme,
    tint: bool,
    tint_rgb: (u8, u8, u8),
    disabled: Vec<String>,
    order: Vec<String>,
    active_preset: String,
    active_scheme_id: Option<String>,
    schemes: Vec<LayoutScheme>,
    github_configured: bool,
    autostart: bool,
    editing: bool,
    pub overlay: Overlay,
    hover_rect: Option<CssRect>,
    hover_pos: Option<(i32, i32)>,
    hover_at: Instant,
    hover_trail: HoverTrail,
    pressed_rect: Option<CssRect>,
    pressed_at: Instant,
    released_rect: Option<CssRect>,
    released_at: Instant,
    anim_step: u8,
    anim_t0: Instant,
    anim_next: Instant,
    overlay_at: Instant,
    paint_clip: Option<CssRect>,
    left_boxes: Vec<(String, f32, f32)>,
    collect_hits: bool,
    collect_layer: u8,
    partial_hits_layer: Option<u8>,
    pub compare: bool,
    gpu: Option<Frame>,
    bg_bgra: Option<Vec<u8>>,
    partial_rect: Option<CssRect>,
    fence_scroll_y: f32,
    fence_scroll_max: f32,
    fence_scroll_area: Option<CssRect>,
    fence_row_h: f32,
    cmdk_scroll: f32,
    cmdk_scroll_max: f32,
    cmdk_line_h: f32,
    cmdk_list_rect: Option<(f32, f32, f32, f32)>,
    cmdk_need_reveal: bool,
    settings_nav_scroll: f32,
    settings_nav_max: f32,
    settings_main_scroll: f32,
    settings_main_max: f32,
    settings_nav_rect: Option<(f32, f32, f32, f32)>,
    settings_main_rect: Option<(f32, f32, f32, f32)>,
    settings_nav_line_h: f32,
}

pub fn dlog(_msg: &str) {}

impl Board {
    pub fn boot(x: i32, y: i32, w: i32, h: i32, state: &State, compare: bool) -> Self {
        dlog(&format!("boot {} {},{} {}x{}", compare, x, y, w, h));
        let sample = crate::domain::wallpaper::wallpaper_sample();
        let tint_rgb = (sample.r, sample.g, sample.b);
        // --compare 窗口在右侧，玻璃仍裁原位壁纸，避免亮部把板子洗白。
        let glass_x = if compare {
            x.saturating_sub(w + 24)
        } else {
            x
        };
        dlog("boot: crop glass");
        let glass = crate::domain::wallpaper::capture_desktop_rect(glass_x, y, w, h)
            .or_else(|| wallpaper_rgba().map(|src| crop_to_window(&src, glass_x, y, w, h)))
            .map(Glass::from_image);
        dlog("boot: glass ready");
        Self {
            live: Arc::new(Mutex::new(load_live())),
            glass,
            icons: HashMap::new(),
            hits_left: Vec::new(),
            hits_fence: Vec::new(),
            hits_overlay: Vec::new(),
            hit_clips_left: Vec::new(),
            hit_clips_fence: Vec::new(),
            hit_clips_overlay: Vec::new(),
            hit_dirty_left: Vec::new(),
            hit_dirty_fence: Vec::new(),
            hit_dirty_overlay: Vec::new(),
            hit_dirty_override: None,
            hover_dirty: None,
            hit_layer: 0,
            hit_clip: None,
            x,
            y,
            w,
            h,
            theme: state.prefs.theme,
            tint: state.prefs.tint,
            tint_rgb,
            disabled: state.layout.disabled.clone(),
            order: state.layout.order.clone(),
            active_preset: state.layout.active_preset.clone(),
            active_scheme_id: state.layout.active_scheme_id.clone(),
            schemes: state.layout.schemes.clone(),
            github_configured: state
                .secrets
                .github_token
                .as_ref()
                .map(|t| !t.is_empty())
                .unwrap_or(false),
            autostart: state.prefs.autostart,
            editing: false,
            overlay: Overlay::None,
            hover_rect: None,
            hover_pos: None,
            hover_at: Instant::now(),
            hover_trail: HoverTrail::new(),
            pressed_rect: None,
            pressed_at: Instant::now(),
            released_rect: None,
            released_at: Instant::now(),
            anim_step: 0,
            anim_t0: Instant::now(),
            anim_next: Instant::now(),
            overlay_at: Instant::now(),
            paint_clip: None,
            left_boxes: Vec::new(),
            collect_hits: true,
            collect_layer: 255,
            partial_hits_layer: None,
            compare,
            gpu: None,
            bg_bgra: None,
            partial_rect: None,
            fence_scroll_y: 0.0,
            fence_scroll_max: 0.0,
            fence_scroll_area: None,
            fence_row_h: 42.0,
            cmdk_scroll: 0.0,
            cmdk_scroll_max: 0.0,
            cmdk_line_h: 34.0,
            cmdk_list_rect: None,
            cmdk_need_reveal: true,
            settings_nav_scroll: 0.0,
            settings_nav_max: 0.0,
            settings_main_scroll: 0.0,
            settings_main_max: 0.0,
            settings_nav_rect: None,
            settings_main_rect: None,
            settings_nav_line_h: 30.0,
        }
    }

    /// True while a scheduled hover/press animation frame is still pending.
    pub fn anim_pending(&self) -> bool {
        self.anim_step > 0
    }

    pub fn overlay_animating(&self) -> bool {
        !matches!(self.overlay, Overlay::None)
            && self.overlay_at.elapsed() < Duration::from_millis(180)
    }

    pub fn animating(&self) -> bool {
        self.anim_pending() || self.overlay_animating()
    }

    pub fn anim_due(&self, now: Instant) -> bool {
        self.anim_step > 0 && now >= self.anim_next
    }

    pub fn anim_delay(&self, now: Instant) -> Option<Duration> {
        if self.anim_step > 0 {
            Some(self.anim_next.saturating_duration_since(now))
        } else {
            None
        }
    }

    pub fn advance_anim(&mut self, now: Instant) {
        if self.anim_step == 0 {
            return;
        }
        let end = self.anim_t0 + Duration::from_millis(120);
        if self.anim_step >= 2 || now >= end {
            self.anim_step = 0;
        } else {
            self.anim_step = 2;
            self.anim_next = end;
        }
    }

    fn kick_anim(&mut self, now: Instant) {
        self.anim_t0 = now;
        self.anim_step = 1;
        self.anim_next = now + Duration::from_millis(40);
    }

    fn overlay_t(&self) -> f32 {
        let p = (self.overlay_at.elapsed().as_secs_f32() / 0.18).clamp(0.0, 1.0);
        p * p * (3.0 - 2.0 * p)
    }

    fn hit_layers(&self) -> [(&Vec<Hit>, &Vec<Option<CssRect>>); 3] {
        [
            (&self.hits_overlay, &self.hit_clips_overlay),
            (&self.hits_fence, &self.hit_clips_fence),
            (&self.hits_left, &self.hit_clips_left),
        ]
    }

    fn hit_dirty_layers(&self) -> [&Vec<Option<CssRect>>; 3] {
        [
            &self.hit_dirty_overlay,
            &self.hit_dirty_fence,
            &self.hit_dirty_left,
        ]
    }

    fn hit_contains(h: &Hit, clip: Option<CssRect>, px: i32, py: i32) -> bool {
        if px < h.x || py < h.y || px >= h.x + h.w || py >= h.y + h.h {
            return false;
        }
        match clip {
            Some(c) => px >= c.0 && py >= c.1 && px < c.0 + c.2 && py < c.1 + c.3,
            None => true,
        }
    }

    fn find_hover_hit(&self, px: i32, py: i32) -> Option<(CssRect, bool, CssRect)> {
        let dirty_layers = self.hit_dirty_layers();
        for (li, (layer, clips)) in self.hit_layers().iter().enumerate() {
            for i in (0..layer.len()).rev() {
                let h = &layer[i];
                let clip = clips.get(i).copied().flatten();
                if Self::hit_contains(h, clip, px, py) {
                    let barrier = (matches!(h.action, Action::CloseOverlay)
                        || matches!(h.action, Action::Noop))
                        && h.w > 200
                        && h.h > 200;
                    if barrier {
                        return None;
                    }
                    let fence_item = li == 1 && matches!(h.action, Action::Launch { .. });
                    let r = (h.x, h.y, h.w, h.h);
                    let d = dirty_layers[li]
                        .get(i)
                        .copied()
                        .flatten()
                        .unwrap_or_else(|| expand_rect(r, 10));
                    return Some((r, fence_item, d));
                }
            }
        }
        None
    }

    fn rect_is_fence_item(&self, rect: CssRect) -> bool {
        self.hits_fence.iter().any(|h| {
            (h.x, h.y, h.w, h.h) == rect && matches!(h.action, Action::Launch { .. })
        })
    }

    fn mark_partial(&mut self, rect: CssRect) {
        let clamped = (
            rect.0.max(-16),
            rect.1.max(-16),
            rect.2.max(0),
            rect.3.max(0),
        );
        self.partial_rect = union_rect(self.partial_rect, clamped);
    }

    pub fn set_hover_css(&mut self, px: i32, py: i32) -> bool {
        self.hover_pos = Some((px, py));
        let found = self.find_hover_hit(px, py);
        let next = found.map(|(r, _, _)| r);
        if next != self.hover_rect {
            let now = Instant::now();
            let old = self.hover_rect;
            self.hover_trail.move_to(next);
            self.hover_rect = next;
            self.hover_dirty = found.map(|(_, _, d)| d);
            self.hover_at = now;
            if let Some(d) = self.hover_trail.dirty() {
                self.mark_partial(d);
            }
            if let Some(d) = self.hover_dirty {
                self.mark_partial(d);
            }
            let old_fence = old.map(|r| self.rect_is_fence_item(r)).unwrap_or(false);
            let new_fence = found.map(|(_, f, _)| f).unwrap_or(false);
            if !old_fence && !new_fence && self.anim_pending() && self.anim_dirty_rect().is_none() {
                self.anim_step = 0;
            }
            true
        } else {
            false
        }
    }

    pub fn clear_hover(&mut self) -> bool {
        self.hover_pos = None;
        let old_dirty = self.hover_dirty.take();
        if let Some(old) = self.hover_rect.take() {
            self.hover_trail.move_to(None);
            if let Some(d) = self.hover_trail.dirty() {
                self.mark_partial(d);
            }
            if let Some(d) = old_dirty {
                self.mark_partial(d);
            } else {
                self.mark_partial(expand_rect(old, HOVER_PAD));
            }
            true
        } else if !self.hover_trail.stale.is_empty() {
            self.hover_trail.move_to(None);
            if let Some(d) = self.hover_trail.dirty() {
                self.mark_partial(d);
            }
            true
        } else {
            false
        }
    }

    pub fn set_pressed_css(&mut self, px: i32, py: i32) -> bool {
        let found = self.find_hover_hit(px, py);
        let Some((rect, fence_item, _)) = found else {
            return false;
        };
        if !fence_item {
            return false;
        }
        let now = Instant::now();
        self.pressed_rect = Some(rect);
        self.pressed_at = now;
        self.released_rect = None;
        self.mark_partial(expand_rect(rect, 10));
        self.kick_anim(now);
        true
    }

    pub fn clear_pressed(&mut self) -> bool {
        let Some(rect) = self.pressed_rect.take() else {
            return false;
        };
        let now = Instant::now();
        self.released_rect = Some(rect);
        self.released_at = now;
        self.mark_partial(expand_rect(rect, 10));
        if self.rect_is_fence_item(rect) {
            self.kick_anim(now);
        }
        true
    }

    pub fn clear_all_pressed(&mut self) {
        self.pressed_rect = None;
        self.released_rect = None;
    }

    fn hovering(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        self.hover_rect == Some((x, y, w, h))
    }

    fn pointer_in(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        matches!(self.hover_pos, Some((px, py)) if px >= x && py >= y && px < x + w && py < y + h)
    }

    fn hover_ease(&self, now: Instant) -> f32 {
        ease_out(now.duration_since(self.hover_at).as_secs_f32() / 0.12)
    }

    fn press_ease(&self, now: Instant) -> f32 {
        if self.pressed_rect.is_some() {
            ease_out(now.duration_since(self.pressed_at).as_secs_f32() / 0.12)
        } else {
            0.0
        }
    }

    fn release_ease(&self, now: Instant) -> f32 {
        if let Some(_) = self.released_rect {
            let p = now.duration_since(self.released_at).as_secs_f32() / 0.12;
            if p < 1.0 {
                1.0 - ease_out(p)
            } else {
                0.0
            }
        } else {
            0.0
        }
    }

    fn anim_dirty_rect(&self) -> Option<CssRect> {
        let now = Instant::now();
        let mut r = self.hover_trail.dirty();
        let running = self.anim_step > 0;
        if let Some(rect) = self.pressed_rect {
            if running || now.duration_since(self.pressed_at) < Duration::from_millis(120) {
                r = union_rect(r, expand_rect(rect, HOVER_PAD));
            }
        }
        if self.released_rect.is_some()
            && (running || now.duration_since(self.released_at) < Duration::from_millis(120))
        {
            if let Some(rect) = self.released_rect {
                r = union_rect(r, expand_rect(rect, HOVER_PAD));
            }
        }
        r
    }

    fn push_hit(&mut self, h: Hit) {
        if !self.collect_hits {
            return;
        }
        if self.collect_layer != 255 && self.hit_layer != self.collect_layer {
            return;
        }
        let clip = self.hit_clip;
        let dirty = self.hit_dirty_override;
        match self.hit_layer {
            0 => {
                self.hits_left.push(h);
                self.hit_clips_left.push(clip);
                self.hit_dirty_left.push(dirty);
            }
            1 => {
                self.hits_fence.push(h);
                self.hit_clips_fence.push(clip);
                self.hit_dirty_fence.push(dirty);
            }
            _ => {
                self.hits_overlay.push(h);
                self.hit_clips_overlay.push(clip);
                self.hit_dirty_overlay.push(dirty);
            }
        }
    }

    pub fn hit(&self, px: i32, py: i32) -> Option<Action> {
        for (layer, clips) in self.hit_layers() {
            for i in (0..layer.len()).rev() {
                let h = &layer[i];
                let clip = clips.get(i).copied().flatten();
                if Self::hit_contains(h, clip, px, py) {
                    return Some(h.action.clone());
                }
            }
        }
        None
    }

    pub fn frame_image(&self) -> Option<RgbaImage> {
        self.gpu.as_ref().map(|g| g.to_rgba_image())
    }

    pub fn frame_bgra(&self) -> Option<Vec<u8>> {
        self.gpu.as_ref().map(|g| g.to_premul_bgra())
    }

    pub fn frame_hdc(&self) -> Option<windows::Win32::Graphics::Gdi::HDC> {
        self.gpu.as_ref().map(|g| g.hdc())
    }

    pub fn has_partial_frame(&self) -> bool {
        self.can_partial()
    }

    pub fn take_present_rect(&mut self, include_anim: bool) -> Option<CssRect> {
        let mut r = self.partial_rect.take();
        if include_anim {
            if let Some(a) = self.anim_dirty_rect() {
                r = union_rect(r, a);
            }
        }
        r
    }

    pub fn compose(&mut self) -> Result<(), String> {
        dlog(&format!("compose: start {}x{}", self.w, self.h));
        self.partial_rect = None;
        self.paint_clip = None;
        self.partial_hits_layer = None;
        self.collect_hits = true;
        self.collect_layer = 255;
        self.hits_left.clear();
        self.hits_fence.clear();
        self.hits_overlay.clear();
        self.hit_clips_left.clear();
        self.hit_clips_fence.clear();
        self.hit_clips_overlay.clear();
        self.hit_dirty_left.clear();
        self.hit_dirty_fence.clear();
        self.hit_dirty_overlay.clear();
        self.hit_clip = None;
        let css_w = css_dim(self.w);
        let css_h = css_dim(self.h);
        let mut frame = match self.gpu.take() {
            Some(f) if f.hwnd_w == self.w && f.hwnd_h == self.h => f,
            _ => Frame::create(self.w, self.h, zoom())?,
        };
        dlog("compose: frame");
        frame.begin();
        frame.set_css_zoom();
        if let Some(glass) = self.glass.as_mut() {
            dlog("compose: glass ensure");
            let prepared = glass.ensure(GlassParams {
                theme: self.theme,
                tint: self.tint,
                tint_rgb: self.tint_rgb,
                width: self.w.max(1) as u32,
                height: self.h.max(1) as u32,
                zoom: zoom(),
            });
            let night = matches!(self.theme, Theme::Night);
            let gkey = format!(
                "glass:{}:{}:{:?}:{}x{}:{:08x}",
                night,
                self.tint,
                self.tint_rgb,
                self.w,
                self.h,
                zoom().to_bits()
            );
            dlog("compose: glass draw");
            frame.draw_glass_cached(&prepared.pixels, &gkey);
        } else {
            fill_rect(&mut frame, 0, 0, css_w, css_h, [248, 250, 252, 255]);
        }

        let left_w = ((css_w as f32) * 1.2 / 2.1).round() as i32;
        fill_rect(&mut frame, left_w, 0, css_w - left_w, css_h, RIGHT_BG);
        // .pane-info border-right: 1px solid rgba(26,35,50,0.1)
        fill_rect(&mut frame, left_w - 1, 0, 1, css_h, [26, 35, 50, 26]);
        // Flush the static backdrop so partial repaints can restore from it.
        frame.end()?;
        let mut bg = Vec::new();
        frame.copy_bgra_into(&mut bg);
        self.bg_bgra = Some(bg);

        frame.begin_keep();
        frame.set_css_zoom();
        let live = self.live.lock().ok().map(|g| g.clone()).unwrap_or_default();
        dlog("compose: left");
        self.hit_layer = 0;
        self.hit_clip = None;
        self.paint_left(&mut frame, &live, left_w);
        dlog("compose: fence");
        self.hit_layer = 1;
        self.hit_clip = None;
        self.paint_fence(&mut frame, &live, left_w, css_w, css_h);
        dlog("compose: overlay");
        self.hit_layer = 2;
        self.hit_clip = None;
        self.paint_overlay(&mut frame, &live, css_w, css_h);
        self.hit_clip = None;

        stroke_round_rect(&mut frame, 0, 0, css_w, css_h, RADIUS, MIST);
        dlog("compose: end");
        frame.end()?;
        dlog("compose: punch");
        punch_round_alpha(&mut frame, RADIUS);
        // GDI-compatible RT leaks alpha on translucent fills; DWM then
        // composites the (wrong) wallpaper behind --compare.
        force_opaque_interior(&mut frame);
        dlog("compose: ok");
        self.gpu = Some(frame);
        self.hover_trail.clear_painted();
        Ok(())
    }

    fn can_partial(&self) -> bool {
        if self.bg_bgra.is_none() {
            return false;
        }
        matches!(&self.gpu, Some(f) if f.hwnd_w == self.w && f.hwnd_h == self.h)
    }

    pub fn compose_partial(&mut self, rect: CssRect) -> Result<(), String> {
        if !self.can_partial() {
            return self.compose();
        }
        let css_w = css_dim(self.w);
        let css_h = css_dim(self.h);
        let x0 = rect.0.max(0);
        let y0 = rect.1.max(0);
        let x1 = (rect.0 + rect.2).min(css_w);
        let y1 = (rect.1 + rect.3).min(css_h);
        if x1 <= x0 || y1 <= y0 {
            return Ok(());
        }
        let r: CssRect = (x0, y0, x1 - x0, y1 - y0);
        let mut frame = self.gpu.take().unwrap();
        let bg = self.bg_bgra.take().unwrap();
        frame.restore_rect_bgra(&bg, r.0 as f32, r.1 as f32, r.2 as f32, r.3 as f32);
        self.bg_bgra = Some(bg);

        let z = frame.zoom;
        let sx0 = (r.0 as f32 * z).floor() / z;
        let sy0 = (r.1 as f32 * z).floor() / z;
        let sx1 = ((r.0 + r.2) as f32 * z).ceil() / z;
        let sy1 = ((r.1 + r.3) as f32 * z).ceil() / z;
        frame.begin_keep();
        frame.set_css_zoom();
        frame.push_clip(sx0, sy0, sx1 - sx0, sy1 - sy0);
        let rebuild_layer = self.partial_hits_layer.take();
        if let Some(layer) = rebuild_layer {
            match layer {
                0 => {
                    self.hits_left.clear();
                    self.hit_clips_left.clear();
                    self.hit_dirty_left.clear();
                }
                1 => {
                    self.hits_fence.clear();
                    self.hit_clips_fence.clear();
                    self.hit_dirty_fence.clear();
                }
                _ => {
                    self.hits_overlay.clear();
                    self.hit_clips_overlay.clear();
                    self.hit_dirty_overlay.clear();
                }
            }
            self.collect_hits = true;
            self.collect_layer = layer;
        } else {
            self.collect_hits = false;
        }
        self.paint_clip = Some(r);
        let live = self.live.lock().ok().map(|g| g.clone()).unwrap_or_default();
        let left_w = ((css_w as f32) * 1.2 / 2.1).round() as i32;
        if rects_intersect(r, (0, 0, left_w, css_h)) {
            self.hit_layer = 0;
            self.hit_clip = None;
            self.paint_left(&mut frame, &live, left_w);
        }
        if rects_intersect(r, (left_w, 0, css_w - left_w, css_h)) {
            self.hit_layer = 1;
            self.hit_clip = None;
            self.paint_fence(&mut frame, &live, left_w, css_w, css_h);
        }
        if self.overlay_open() {
            self.hit_layer = 2;
            self.hit_clip = None;
            self.paint_overlay(&mut frame, &live, css_w, css_h);
        } else if rebuild_layer == Some(2) {
            // overlay closed; nothing to rebuild
        }
        self.hit_clip = None;
        self.paint_clip = None;
        self.collect_hits = true;
        self.collect_layer = 255;
        stroke_round_rect(&mut frame, 0, 0, css_w, css_h, RADIUS, MIST);
        frame.pop_clip();
        frame.end()?;
        let corner = RADIUS + 2;
        let touches_corner = (r.0 < corner && r.1 < corner)
            || (r.0 + r.2 > css_w - corner && r.1 < corner)
            || (r.0 < corner && r.1 + r.3 > css_h - corner)
            || (r.0 + r.2 > css_w - corner && r.1 + r.3 > css_h - corner);
        if touches_corner {
            frame.punch_round_alpha_rect(
                RADIUS,
                r.0 as f32,
                r.1 as f32,
                r.2 as f32,
                r.3 as f32,
            );
        }
        frame.force_opaque_rect(r.0 as f32, r.1 as f32, r.2 as f32, r.3 as f32);
        self.gpu = Some(frame);
        self.hover_trail.forget_painted(r);
        Ok(())
    }

    fn paint_left(&mut self, img: &mut Frame, live: &Live, left_w: i32) {
        let mut y: f32 = 10.0;
        let x: f32 = 11.0;
        let inner = left_w as f32 - 22.0 - bp(img);
        let gap = tok("left.gap", 6) as f32;
        let list: Vec<String> = ids_from_snapshot(&self.disabled, &self.order)
            .into_iter()
            .filter(|id| is_left_slot(id) && enabled(id, &self.disabled))
            .collect();
        let clip = self.paint_clip;
        let cached_ok = clip.is_some()
            && self.left_boxes.len() == list.len()
            && self
                .left_boxes
                .iter()
                .zip(list.iter())
                .all(|((cid, _, _), id)| cid == id);
        let cached: Vec<Option<(f32, f32)>> = if cached_ok {
            self.left_boxes
                .iter()
                .map(|(_, top, bottom)| Some((*top, *bottom)))
                .collect()
        } else {
            vec![None; list.len()]
        };
        let mut new_boxes: Vec<(String, f32, f32)> = Vec::with_capacity(list.len());
        for (idx, id) in list.iter().enumerate() {
            let top = y;
            let mut drew = false;
            let next: f32 = if let (Some(c), Some((b_top, b_bottom))) = (clip, cached[idx]) {
                let brect = (
                    0,
                    b_top.floor() as i32,
                    left_w,
                    (b_bottom - b_top).ceil() as i32,
                );
                if !rects_intersect(brect, c) {
                    y = if b_bottom > b_top + 0.001 {
                        b_bottom + gap
                    } else {
                        b_top
                    };
                    new_boxes.push((id.clone(), b_top, b_bottom));
                    continue;
                } else {
                    drew = true;
                    self.paint_left_plugin(img, live, id, x, y, inner)
                }
            } else {
                drew = true;
                self.paint_left_plugin(img, live, id, x, y, inner)
            };
            let _ = drew;
            if next != y {
                new_boxes.push((id.clone(), top, next));
                y = next + gap;
            } else {
                new_boxes.push((id.clone(), top, top));
            }
        }
        if clip.is_none() || !cached_ok {
            self.left_boxes = new_boxes;
        }
        let _ = Slot::Left;
    }

    fn paint_left_plugin(
        &mut self,
        img: &mut Frame,
        live: &Live,
        id: &str,
        x: f32,
        y: f32,
        inner: f32,
    ) -> f32 {
        match id {
            "github" => self.paint_github(img, live, x, y, inner),
            "token-capsule" => self.paint_token(img, live, x, y, inner),
            "multica" => self.paint_multica(img, live, x, y, inner),
            "remind" => self.paint_remind(img, live, x, y, inner),
            "leetcode-daily" => self.paint_leetcode(img, live, x, y, inner),
            "qq-music" => self.paint_music(img, live, x, y, inner),
            "sys-res" => self.paint_sys(img, live, x, y, inner),
            _ => y,
        }
    }

    fn paint_github(&mut self, img: &mut Frame, live: &Live, x: f32, y: f32, w: f32) -> f32 {
        let snap = live.github.as_ref();
        let name = snap
            .map(|s| {
                if !s.name.is_empty() {
                    s.name.clone()
                } else {
                    s.login.clone()
                }
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "…".into());
        let login = snap.map(|s| s.login.clone()).unwrap_or_default();
        let handle = if login.is_empty() {
            "@…".into()
        } else {
            format!("@{login}")
        };
        let bio = snap
            .map(|s| {
                if s.bio.is_empty() {
                    "—".into()
                } else {
                    s.bio.clone()
                }
            })
            .unwrap_or_else(|| "加载 GitHub…".into());
        let letter = name.chars().next().unwrap_or('?').to_uppercase().to_string();
        let b = bp(img);

        // ── .profile: flex align-items center; height driven by .stats (33px)
        // Chromium lays the profile box out at 32.99 CSS (stats line boxes).
        let profile_h = 32.99f32;
        let stats_w = {
            let streak_s = snap.map(|s| s.streak.to_string()).unwrap_or_else(|| "—".into());
            let sw = measure_f(img, &streak_s, 14.0, 500, FACE_MONO, 0.0);
            let dw = measure_f(img, "day streak", 8.0, 400, FACE_UI, 0.0);
            sw.max(dw)
        };
        let name_lh = lh_of(img, 12.0, FACE_UI);
        let bio_lh = lh_of(img, 10.0, FACE_UI);
        let ptxt_h = name_lh + 1.0 + bio_lh;
        let ptxt_top = y + (profile_h - ptxt_h) * 0.5;
        let name_x = x + 36.0; // avatar 28 + gap 8

        // avatar (28 CSS, centered in profile)
        let av = tok("avatar", 28) as f32;
        let av_y = y + (profile_h - av) * 0.5;
        fill_box(img, x, av_y, av, av, av * 0.5, ACCENT);
        if let Some(pic) = live.avatar.as_ref() {
            let key = format!(
                "avatar:{:p}:{:x}:{:x}",
                Arc::as_ptr(pic),
                pic.width(),
                sample_hash(pic)
            );
            blit_fit_f_cached(img, &key, pic, x, av_y, av, av, av * 0.5);
        } else {
            let ab = av_y + av * 0.5 + base_of(img, 11.0, FACE_UI, None) - lh_of(img, 11.0, FACE_UI) * 0.5;
            txt_base(img, x, av, ab, &letter, [255, 255, 255, 255], 11.0, 600, FACE_UI, A_CENTER, 0.0);
        }
        stroke_inside_round_rect_f(
            img, x, av_y, av, av, av * 0.5, 2.0 * b, [255, 255, 255, 128], false,
        );

        // name + handle (baseline aligned, gap 6)
        let name_w = measure_f(img, &name, 12.0, 600, FACE_UI, 0.0);
        let name_baseline = ptxt_top + base_of(img, 12.0, FACE_UI, None);
        txt(
            img,
            name_x,
            ptxt_top,
            name_w + 4.0,
            &name,
            INK,
            12.0,
            600,
            FACE_UI,
            A_LEFT,
            0.0,
            None,
        );
        let stats_x = x + w - stats_w;
        let handle_x = name_x + name_w + 6.0;
        let handle_w = (stats_x - 8.0 - handle_x).max(16.0);
        txt_base(
            img,
            handle_x,
            handle_w,
            name_baseline,
            &handle,
            INK_SOFT,
            10.0,
            400,
            FACE_MONO,
            A_LEFT,
            0.0,
        );

        // bio
        let bio_top = ptxt_top + name_lh + 1.0;
        txt(
            img,
            name_x,
            bio_top,
            (stats_x - 8.0 - name_x).max(24.0),
            &bio,
            [90, 104, 120, 255],
            10.0,
            400,
            FACE_UI,
            A_LEFT,
            0.0,
            None,
        );

        // stats: b (14/500 mono, lh 1.1) + span (8px in 16px/1.1 strut line box)
        let streak_s = snap.map(|s| s.streak.to_string()).unwrap_or_else(|| "—".into());
        let b_lh = 14.0 * 1.1;
        txt(
            img,
            stats_x,
            y,
            stats_w,
            &streak_s,
            ACCENT,
            14.0,
            500,
            FACE_MONO,
            A_RIGHT,
            0.0,
            Some(b_lh),
        );
        let span_line_top = y + b_lh;
        let span_baseline = span_line_top + base_of(img, 16.0, FACE_UI, Some(16.0 * 1.1));
        txt_base(
            img,
            stats_x,
            stats_w,
            span_baseline,
            "day streak",
            [107, 122, 140, 255],
            8.0,
            400,
            FACE_UI,
            A_RIGHT,
            0.0,
        );

        if !login.is_empty() {
            self.push_hit(Hit {
                x: x as i32,
                y: y as i32,
                w: w as i32,
                h: 33,
                action: Action::OpenUrl(format!("https://github.com/{login}")),
            });
        }

        // ── .row-clock-wall: align-items center, gap 10, margin-bottom 8
        let row_top = y + profile_h + 8.0;
        let clock_w = 72.0f32;
        let clock_time_px = tok("clock.timeFont", 24) as f32;
        let date_px = tok("clock.dateFont", 8) as f32;
        let date_lh = lh_of(img, date_px, FACE_UI);
        let streak_lh = lh_of(img, 9.0, FACE_UI);
        let clock_h = clock_time_px + 3.0 + date_lh + 3.0 + streak_lh;
        let wall_meta_lh = lh_of(img, 16.0, FACE_UI); // 16px strut, line-height normal
        let cell = crate::ux_css::token("contrib.cell", 5.0);
        let cgap = crate::ux_css::token("contrib.gap", 1.5);
        // Measured .grid height in Chromium (7*5 + 6*1.5 rounds to 43.96 CSS).
        let grid_h = 43.96f32;
        let wall_h = wall_meta_lh + 4.0 + grid_h;
        let row_h = clock_h.max(wall_h);
        let clock_top = row_top + (row_h - clock_h) * 0.5;
        let wall_x = x + clock_w + 10.0;
        let wall_w = w - clock_w - 10.0;

        // clock time: Cascadia Mono 24/500, tracking -0.06em, line-height 1
        let now = Local::now();
        let time = format!("{:02}:{:02}", now.hour(), now.minute());
        txt(
            img,
            x,
            clock_top,
            clock_w,
            &time,
            INK,
            clock_time_px,
            500,
            FACE_MONO,
            A_LEFT,
            -0.06,
            Some(clock_time_px),
        );
        // date: 8/500 Segoe, tracking 0.1em, uppercase; margin-top 3
        let date = format!(
            "{} · {} {}",
            DAYS[now.weekday().num_days_from_sunday() as usize],
            MONTHS[now.month0() as usize],
            now.day()
        );
        let date_top = clock_top + clock_time_px + 3.0;
        txt(
            img,
            x,
            date_top,
            clock_w + 12.0,
            &date,
            INK_SOFT,
            date_px,
            500,
            FACE_UI,
            A_LEFT,
            0.1,
            None,
        );
        // streak: 今年 <strong>N</strong>; strong is UA bold mono, baseline aligned
        let streak_top = date_top + date_lh + 3.0;
        txt(
            img,
            x,
            streak_top,
            80.0,
            "今年 ",
            INK_SOFT,
            9.0,
            400,
            FACE_UI,
            A_LEFT,
            0.0,
            None,
        );
        let year = snap.map(|s| s.year_total.to_string()).unwrap_or_else(|| "—".into());
        let year_x = x + measure_f(img, "今年 ", 9.0, 400, FACE_UI, 0.0);
        let streak_baseline = streak_top + base_of(img, 9.0, FACE_UI, None);
        txt_base(
            img,
            year_x,
            52.0,
            streak_baseline,
            &year,
            ACCENT,
            9.0,
            700,
            FACE_MONO,
            A_LEFT,
            0.0,
        );

        // wall-meta: two spans sharing the 16px strut baseline; no literal space, span1
        // carries its trailing letter-spacing before span2 starts.
        let wall_baseline = row_top + asc_css(img, 16.0, FACE_UI);
        let contrib_l = "CONTRIBUTIONS";
        let contrib_w = measure_f(img, contrib_l, 8.0, 600, FACE_UI, 0.1);
        txt_base(
            img,
            wall_x,
            contrib_w + 2.0,
            wall_baseline,
            contrib_l,
            INK_SOFT,
            8.0,
            600,
            FACE_UI,
            A_LEFT,
            0.1,
        );
        let hint = cache_sync_hint("github-cache.json");
        if !hint.is_empty() {
            let hx = wall_x + contrib_w;
            txt_base(
                img,
                hx,
                (wall_x + wall_w - hx).max(8.0),
                wall_baseline,
                &hint,
                INK_SOFT,
                8.0,
                600,
                FACE_UI,
                A_LEFT,
                0.1,
            );
        }
        let grid_top = row_top + wall_meta_lh + 4.0;
        if let Some(s) = snap {
            self.paint_contrib(img, wall_x, grid_top, wall_w, s);
        }

        // ── PINNED
        let label_lh = lh_of(img, 8.0, FACE_UI);
        let pinned_top = row_top + row_h + 8.0;
        txt(
            img,
            x,
            pinned_top,
            w,
            "PINNED",
            INK_SOFT,
            8.0,
            600,
            FACE_UI,
            A_LEFT,
            0.1,
            None,
        );
        let pins_top = pinned_top + label_lh + 4.0;
        let pin_gap = tok("pin.gap", 4) as f32;
        let pin_pad_x = tok("pin.padX", 6) as f32;
        let pin_pad_y = tok("pin.padY", 4) as f32;
        let pin_r = tok("pin.radius", 6) as f32;
        let repo_lh = lh_of(img, 10.0, FACE_UI);
        let desc_lh = lh_of(img, 8.0, FACE_UI);
        let meta_lh = lh_of(img, 8.0, FACE_UI);
        let pin_h = b * 2.0 + pin_pad_y * 2.0 + repo_lh + 1.0 + desc_lh + 2.0 + meta_lh;
        let mut rows = 0.0f32;
        if let Some(s) = snap {
            let n = s.pins.len().min(4);
            let col_w = (w - pin_gap) * 0.5;
            for (i, pin) in s.pins.iter().take(4).enumerate() {
                let px = x + (i % 2) as f32 * (col_w + pin_gap);
                let iy = pins_top + (i / 2) as f32 * (pin_h + pin_gap);
                fill_box(img, px, iy, col_w, pin_h, pin_r, [255, 255, 255, 115]);
                box_border(img, px, iy, col_w, pin_h, pin_r, [26, 35, 50, 20], false);
                let cx = px + b + pin_pad_x;
                let cy = iy + b + pin_pad_y;
                let cw = col_w - 2.0 * (b + pin_pad_x);
                txt(
                    img,
                    cx,
                    cy,
                    cw,
                    &pin.repo,
                    INK,
                    10.0,
                    600,
                    FACE_UI,
                    A_LEFT,
                    0.0,
                    None,
                );
                let desc_y = cy + repo_lh + 1.0;
                let desc = if pin.desc.is_empty() {
                    "—"
                } else {
                    pin.desc.as_str()
                };
                txt(
                    img,
                    cx,
                    desc_y,
                    cw,
                    desc,
                    [90, 104, 120, 255],
                    8.0,
                    400,
                    FACE_UI,
                    A_LEFT,
                    0.0,
                    None,
                );
                let meta_y = desc_y + desc_lh + 2.0;
                let meta_baseline = meta_y + base_of(img, 8.0, FACE_UI, None);
                let lc = parse_hex(&pin.lang);
                let xh = x_height_css(img, 8.0, FACE_UI);
                let dot_cy = meta_baseline - xh * 0.5;
                fill_box(img, cx, dot_cy - 2.5, 5.0, 5.0, 2.5, lc);
                let lang_x = cx + 7.0;
                txt_base(
                    img,
                    lang_x,
                    (cx + cw - lang_x).max(10.0),
                    meta_baseline,
                    &pin.lang_name,
                    [107, 122, 140, 255],
                    8.0,
                    400,
                    FACE_UI,
                    A_LEFT,
                    0.0,
                );
                let lang_w = measure_f(img, &pin.lang_name, 8.0, 400, FACE_UI, 0.0);
                let star_x = lang_x + lang_w + 5.0;
                let stars = format!("★ {}", pin.stars);
                txt_base(
                    img,
                    star_x,
                    (cx + cw - star_x).max(10.0),
                    meta_baseline,
                    &stars,
                    [107, 122, 140, 255],
                    8.0,
                    400,
                    FACE_UI,
                    A_LEFT,
                    0.0,
                );
                if !login.is_empty() {
                    self.push_hit(Hit {
                        x: px as i32,
                        y: iy as i32,
                        w: col_w as i32,
                        h: pin_h as i32,
                        action: Action::OpenUrl(format!("https://github.com/{}", pin.repo)),
                    });
                }
            }
            if n > 0 {
                let r = ((n + 1) / 2) as f32;
                rows = r;
            }
        }
        let pins_h = if rows > 0.0 {
            rows * pin_h + (rows - 1.0) * pin_gap
        } else {
            0.0
        };
        // ── LANGUAGES
        let langs_lbl_top = pins_top + pins_h + 7.0;
        txt(
            img,
            x,
            langs_lbl_top,
            w,
            "LANGUAGES",
            INK_SOFT,
            8.0,
            600,
            FACE_UI,
            A_LEFT,
            0.1,
            None,
        );
        let langs_top = langs_lbl_top + label_lh + 4.0;
        let mut langs_h = 8.0f32;
        if let Some(s) = snap {
            let bar_h = tok("lang.bar", 4) as f32;
            fill_box(img, x, langs_top, w, bar_h, bar_h * 0.5, [26, 35, 50, 20]);
            let mut lx = x;
            for lang in &s.langs {
                let lw = (w * (lang.pct as f32) / 100.0).max(0.0);
                if lw > 0.0 {
                    let color = parse_hex(&lang.color);
                    fill_box(img, lx, langs_top, lw, bar_h, 0.0, color);
                    lx += lw;
                }
            }
            let legend_top = langs_top + bar_h + 4.0;
            let legend_lh = lh_of(img, 8.0, FACE_UI);
            let xh = x_height_css(img, 8.0, FACE_UI);
            let mut lx = x;
            let mut ly = legend_top;
            let mut legend_rows = 1;
            for lang in &s.langs {
                let label = format!("{} {}%", lang.name, lang.pct);
                let tw = measure_f(img, &label, 8.0, 400, FACE_UI, 0.0);
                let item_w = 7.0 + tw;
                if lx > x && lx + item_w > x + w {
                    lx = x;
                    ly += legend_lh + 2.0;
                    legend_rows += 1;
                }
                let lb = ly + base_of(img, 8.0, FACE_UI, None);
                let color = parse_hex(&lang.color);
                let dot_cy = lb - xh * 0.5;
                fill_box(img, lx, dot_cy - 2.0, 4.0, 4.0, 2.0, color);
                txt_base(
                    img,
                    lx + 7.0,
                    tw + 2.0,
                    lb,
                    &label,
                    [90, 104, 120, 255],
                    8.0,
                    400,
                    FACE_UI,
                    A_LEFT,
                    0.0,
                );
                lx += item_w + 8.0;
            }
            langs_h = bar_h + 4.0 + legend_rows as f32 * legend_lh
                + (legend_rows - 1) as f32 * 2.0;
        }
        langs_top + langs_h + 7.0
    }

    fn paint_contrib(
        &mut self,
        img: &mut Frame,
        x: f32,
        y: f32,
        w: f32,
        snap: &GithubSnapshotDto,
    ) {
        let cell = crate::ux_css::token("contrib.cell", 5.0);
        let gap = crate::ux_css::token("contrib.gap", 1.5);
        let stride = cell + gap;
        let n = snap.weeks.len();
        if n == 0 {
            return;
        }
        // CSS grid renders every week right-aligned and `.wall { overflow: hidden }`
        // clips the old weeks on the left. Position columns from the right edge and
        // clip exactly at the wall box.
        let grid_w = n as f32 * stride - gap;
        let ox = x + w - grid_w;
        let grid_h = 7.0 * cell + 6.0 * gap;
        push_clip(img, x, y, w, grid_h);
        for (wi, week) in snap.weeks.iter().enumerate() {
            let cx = ox + wi as f32 * stride;
            if cx + cell <= x || cx >= x + w {
                continue;
            }
            for (d, lv) in week.iter().take(7).enumerate() {
                let cy = y + d as f32 * stride;
                let idx = wi * 7 + d;
                let has_day = snap
                    .contrib_cells
                    .get(idx)
                    .map(|c| !c.date.is_empty())
                    .unwrap_or(false);
                let cw = cell.round().max(1.0) as i32;
                let ch = cell.round().max(1.0) as i32;
                let rx = cx.round() as i32;
                let ry = cy.round() as i32;
                if let Some(c) = self.paint_clip {
                    if !rects_intersect(expand_rect((rx, ry, cw, ch), 2), c) {
                        continue;
                    }
                }
                if has_day {
                    self.push_hit(Hit {
                        x: rx,
                        y: ry,
                        w: cw,
                        h: ch,
                        action: Action::Noop,
                    });
                }
                let hov = has_day && self.pointer_in(rx, ry, cw, ch);
                let c = CONTRIB[(*lv as usize).min(4)];
                if hov {
                    let cx_c = cx + cell * 0.5;
                    let cy_c = cy + cell * 0.5;
                    let scale = 1.35f32;
                    img.set_css_affine(scale, cx_c * (1.0 - scale), cy_c * (1.0 - scale));
                    fill_round_rect_f(img, cx - 1.0, cy - 1.0, cell + 2.0, cell + 2.0, 2.0, [45, 106, 79, 89]);
                    fill_round_rect_f(img, cx, cy, cell, cell, 1.0, c);
                    img.set_css_zoom();
                } else {
                    fill_round_rect_f(img, cx, cy, cell, cell, 1.0, c);
                }
            }
        }
        pop_clip(img);
    }

    fn paint_token(&mut self, img: &mut Frame, live: &Live, x: f32, y: f32, w: f32) -> f32 {
        let b = bp(img);
        let pad_x = 6.0f32;
        let pad_top = 5.0f32;
        let pad_bot = 6.0f32;
        let row_title_lh = lh_of(img, 10.0, FACE_UI);
        let bar_h = 3.0f32;
        let row_h = row_title_lh + 3.0 + bar_h;
        let gap = 6.0f32;
        let ok_usage = matches!(live.cursor.as_ref(), Some(u) if u.ok);
        let content_h = if ok_usage {
            row_h * 2.0 + gap
        } else {
            lh_of(img, 10.0, FACE_UI) + 4.0
        };
        let h = b * 2.0 + pad_top + pad_bot + content_h;
        let hovered = self.hovering(x as i32, y as i32, w as i32, h as i32);
        fill_box(img, x, y, w, h, 7.0, CARD);
        let border = if hovered {
            [45, 106, 79, 71]
        } else {
            [26, 35, 50, 20]
        };
        box_border(img, x, y, w, h, 7.0, border, false);
        self.push_hit(Hit {
            x: x as i32,
            y: y as i32,
            w: w as i32,
            h: h as i32,
            action: Action::OpenUrl("https://cursor.com/dashboard?tab=usage".into()),
        });
        let cx = x + b + pad_x;
        let cw = w - 2.0 * (b + pad_x);
        let mut ry = y + b + pad_top;
        match live.cursor.as_ref() {
            Some(u) if u.ok => {
                let used = if u.used_pct > 0.0 {
                    u.used_pct
                } else {
                    u.auto_pct_used
                };
                paint_bar_row(img, cx, ry, cw, "Cursor Models", used);
                paint_bar_row(img, cx, ry + row_h + gap, cw, "Other Models", u.api_pct_used);
            }
            Some(u) => {
                let hint = if u.hint.is_empty() {
                    "无法读取用量"
                } else {
                    u.hint.as_str()
                };
                txt(
                    img,
                    cx,
                    ry + 2.0,
                    cw,
                    hint,
                    INK_SOFT,
                    10.0,
                    400,
                    FACE_UI,
                    A_LEFT,
                    0.0,
                    None,
                );
            }
            None => {
                txt(
                    img,
                    cx,
                    ry + 2.0,
                    cw,
                    "Cursor 用量…",
                    INK_SOFT,
                    10.0,
                    400,
                    FACE_UI,
                    A_LEFT,
                    0.0,
                    None,
                );
            }
        }
        y + h
    }

    fn paint_multica(&mut self, img: &mut Frame, live: &Live, x: f32, y: f32, w: f32) -> f32 {
        let snap = live.multica.as_ref();
        let b = bp(img);
        let pad_x = 7.0f32;
        let pad_top = 6.0f32;
        let pad_bot = 5.0f32;
        let stats_h = 20.0f32;
        let row_lh = lh_of(img, 10.0, FACE_UI);
        let foot_lh = lh_of(img, 9.0, FACE_UI);
        let issues: Vec<crate::domain::multica::MulticaIssueDto> = snap
            .map(|s| s.issues.iter().take(4).cloned().collect())
            .unwrap_or_default();
        let list_h = if issues.is_empty() {
            row_lh
        } else {
            issues.len() as f32 * row_lh + (issues.len() as f32 - 1.0) * 3.0
        };
        let box_h = b * 2.0 + pad_top + stats_h + 5.0 + list_h + 4.0 + foot_lh + pad_bot;
        fill_box(img, x, y, w, box_h, 8.0, CARD);
        box_border(img, x, y, w, box_h, 8.0, [26, 35, 50, 20], false);

        let cx = x + b + pad_x;
        let cw = w - 2.0 * (b + pad_x);
        let stats_top = y + b + pad_top;

        // ── .mc-stats pills
        let pill_h = lh_of(img, 8.0, FACE_UI) + 4.0;
        let pill_top = stats_top + (stats_h - pill_h) * 0.5;
        let pills: [(String, String, [u8; 4], [u8; 4], [u8; 4]); 3] = [
            (
                snap.map(|s| s.inbox.to_string()).unwrap_or_else(|| "—".into()),
                "inbox".into(),
                [180, 83, 9, 31],
                [146, 64, 14, 255],
                [146, 64, 14, 255],
            ),
            (
                snap.map(|s| s.doing.to_string()).unwrap_or_else(|| "—".into()),
                "doing".into(),
                [45, 106, 79, 31],
                ACCENT,
                ACCENT,
            ),
            (
                snap.map(|s| s.review.to_string()).unwrap_or_else(|| "—".into()),
                "review".into(),
                [26, 35, 50, 15],
                INK_SOFT,
                INK,
            ),
        ];
        let mut px = cx;
        for (num, label, bg, strong_fg, pill_fg) in &pills {
            let num_w = measure_f(img, num, 8.0, 600, FACE_UI, 0.0);
            let lab_s = format!(" {label}");
            let lab_w = measure_f(img, &lab_s, 8.0, 400, FACE_UI, 0.0);
            let pw = 6.0 + num_w + lab_w + 6.0;
            fill_box(img, px, pill_top, pw, pill_h, pill_h * 0.5, *bg);
            let line_top = pill_top + 2.0;
            txt(
                img, px + 6.0, line_top, num_w + 2.0, num, *strong_fg, 8.0, 600, FACE_UI,
                A_LEFT, 0.0, None,
            );
            txt(
                img,
                px + 6.0 + num_w,
                line_top,
                lab_w + 2.0,
                &lab_s,
                *pill_fg,
                8.0,
                400,
                FACE_UI,
                A_LEFT,
                0.0,
                None,
            );
            px += pw + 4.0;
        }
        // .mc-open-icon
        if let Some(s) = snap {
            if !s.app_url.is_empty() {
                let bx = x + w - b - pad_x - 20.0;
                let by = stats_top;
                let hovered = self.hovering(bx as i32, by as i32, 20, 20);
                fill_box(
                    img,
                    bx,
                    by,
                    20.0,
                    20.0,
                    6.0,
                    if hovered {
                        [45, 106, 79, 31]
                    } else {
                        [255, 255, 255, 115]
                    },
                );
                box_border(
                    img,
                    bx,
                    by,
                    20.0,
                    20.0,
                    6.0,
                    if hovered {
                        [45, 106, 79, 89]
                    } else {
                        [26, 35, 50, 26]
                    },
                    false,
                );
                paint_external_link(img, bx.round() as i32, by.round() as i32, ACCENT);
                self.push_hit(Hit {
                    x: bx as i32,
                    y: by as i32,
                    w: 20,
                    h: 20,
                    action: Action::OpenUrl(s.app_url.clone()),
                });
            }
        }

        // ── .mc-list
        let list_top = stats_top + stats_h + 5.0;
        if issues.is_empty() {
            txt(
                img,
                cx,
                list_top,
                cw,
                "暂无进行中的 issue",
                [26, 35, 50, 140],
                10.0,
                400,
                FACE_UI,
                A_LEFT,
                0.0,
                None,
            );
        } else {
            let mut iy = list_top;
            let st_lh = lh_of(img, 7.0, FACE_UI);
            let st_h = st_lh + 2.0;
            let who_lh = lh_of(img, 9.0, FACE_UI);
            for issue in &issues {
                let hovered = self.hovering(x as i32, iy as i32, w as i32, row_lh as i32);
                if hovered {
                    fill_box(img, cx - 3.0, iy - 2.0, cw + 6.0, row_lh + 4.0, 4.0, [45, 106, 79, 26]);
                }
                let (bg, fg) = match issue.st.to_lowercase().as_str() {
                    "doing" => ([45, 106, 79, 38], ACCENT),
                    "review" => ([59, 130, 246, 31], [37, 99, 235, 255]),
                    "inbox" => ([245, 158, 11, 38], [180, 83, 9, 255]),
                    _ => ([26, 35, 50, 31], INK_SOFT),
                };
                let st = issue.st.to_uppercase();
                let st_tw = measure_f(img, &st, 7.0, 700, FACE_UI, 0.04);
                let st_w = st_tw + 8.0;
                let st_top = iy + (row_lh - st_h) * 0.5;
                fill_box(img, cx, st_top, st_w, st_h, 3.0, bg);
                txt(
                    img,
                    cx + 4.0,
                    st_top + 1.0,
                    st_tw + 2.0,
                    &st,
                    fg,
                    7.0,
                    700,
                    FACE_UI,
                    A_LEFT,
                    0.04,
                    None,
                );
                let who_w = measure_f(img, &issue.who, 9.0, 400, FACE_UI, 0.0);
                let title_x = cx + st_w + 6.0;
                let who_x = cx + cw - who_w;
                let title_w = (who_x - 6.0 - title_x).max(12.0);
                txt(
                    img,
                    title_x,
                    iy,
                    title_w,
                    &issue.title,
                    if hovered { ACCENT } else { INK },
                    10.0,
                    400,
                    FACE_UI,
                    A_LEFT,
                    0.0,
                    None,
                );
                let who_top = iy + (row_lh - who_lh) * 0.5;
                txt(
                    img,
                    who_x,
                    who_top,
                    who_w,
                    &issue.who,
                    [26, 35, 50, 140],
                    9.0,
                    400,
                    FACE_UI,
                    A_LEFT,
                    0.0,
                    None,
                );
                if let Some(s) = snap {
                    if !s.app_url.is_empty() && !issue.id.is_empty() {
                        let url = format!(
                            "{}/issues/{}",
                            s.app_url.trim_end_matches('/'),
                            issue.id
                        );
                        self.push_hit(Hit {
                            x: x as i32,
                            y: iy as i32,
                            w: w as i32,
                            h: row_lh as i32,
                            action: Action::OpenUrl(url),
                        });
                    }
                }
                iy += row_lh + 3.0;
            }
        }

        // ── .mc-foot
        let foot_top = list_top + list_h + 4.0;
        let foot_baseline = foot_top + base_of(img, 9.0, FACE_UI, None);
        let live_on = matches!(snap, Some(s) if s.runtime_online);
        let live_s = match snap {
            Some(s) if s.runtime_online => "runtime online",
            Some(_) => "runtime offline",
            None => "runtime …",
        };
        let xh9 = x_height_css(img, 9.0, FACE_UI);
        let dot_cy = foot_baseline - xh9 * 0.5;
        fill_box(
            img,
            cx,
            dot_cy - 2.5,
            5.0,
            5.0,
            2.5,
            if live_on { ACCENT } else { [148, 163, 184, 255] },
        );
        txt_base(
            img,
            cx + 9.0,
            (cw - 9.0).max(24.0),
            foot_baseline,
            live_s,
            [107, 122, 140, 255],
            9.0,
            400,
            FACE_UI,
            A_LEFT,
            0.0,
        );
        if snap.is_some() {
            let mut hint = cache_sync_hint("multica-cache.json");
            if hint.is_empty() {
                hint = "本地实例".into();
            }
            txt_base(
                img,
                cx,
                cw,
                foot_baseline,
                &hint,
                [107, 122, 140, 255],
                9.0,
                400,
                FACE_UI,
                A_RIGHT,
                0.0,
            );
        }
        if !issues.is_empty() {
            if let Some(s) = snap {
                if !s.app_url.is_empty() {
                    // row links already pushed above
                }
            }
        }
        y + box_h + 7.0
    }

    fn paint_remind(&mut self, img: &mut Frame, live: &Live, x: f32, y: f32, w: f32) -> f32 {
        let x = x.round() as i32;
        let y = y.round() as i32;
        let w = w.round() as i32;
        text_tracked(img, x, y, 40, 14, "待办", INK_SOFT, 8, 600, false, 0.1);
        text(img, x + w - 48, y, 48, 14, "+ 待办", ACCENT, 10, true);
        self.push_hit(Hit {
            x: x + w - 52,
            y,
            w: 52,
            h: 16,
            action: Action::AddRemind,
        });
        let mut y = y + 18;
        if live.remind.is_empty() {
            let row_rect = (x, y - 2, w, 22);
            self.hit_dirty_override = Some(expand_rect(row_rect, 10));
            let hov = self.pointer_in(row_rect.0, row_rect.1, row_rect.2, row_rect.3);
            let col = if hov {
                [26, 35, 50, 217]
            } else {
                [26, 35, 50, 140]
            };
            text(img, x, y, w, 16, "暂无待办 · 点这里添加", col, 10, false);
            self.push_hit(Hit {
                x: x,
                y,
                w,
                h: 18,
                action: Action::AddRemind,
            });
            self.hit_dirty_override = None;
            return (y + 18) as f32;
        }
        for item in live.remind.iter().take(6) {
            let row_rect = (x, y - 2, w, 32);
            self.hit_dirty_override = Some(expand_rect(row_rect, 10));
            let row_hov = self.pointer_in(row_rect.0, row_rect.1, row_rect.2, row_rect.3);
            let rm_x = x + w - 14;
            let rm_y = y - 2;
            let rm_w = 14;
            let rm_h = 18;
            let rm_hov = row_hov && self.pointer_in(rm_x, rm_y, rm_w, rm_h);
            self.push_hit(Hit {
                x: row_rect.0,
                y: row_rect.1,
                w: row_rect.2,
                h: row_rect.3,
                action: Action::Noop,
            });
            let color = if item.done {
                [26, 35, 50, 80]
            } else {
                INK
            };
            fill_round_rect(img, x, y + 3, 11, 11, 2, [0, 0, 0, 0]);
            stroke_round_rect(img, x, y + 3, 11, 11, 2, INK_SOFT);
            if item.done {
                fill_rect(img, x + 2, y + 5, 7, 7, ACCENT);
            }
            text(img, x + 18, y, w - 18 - 14, 14, &item.title, color, 10, true);
            text(img, x + 18, y + 14, w - 18 - 14, 12, &item.rule_label, [107, 122, 140, 255], 8, false);
            let rm_col = if rm_hov {
                [180, 83, 9, 255]
            } else if row_hov {
                [148, 163, 184, 255]
            } else {
                [148, 163, 184, 140]
            };
            text(img, rm_x, rm_y, rm_w, rm_h, "×", rm_col, 11, false);
            self.push_hit(Hit {
                x,
                y,
                w: 16,
                h: 28,
                action: Action::ToggleRemind(item.id.clone()),
            });
            self.push_hit(Hit {
                x: rm_x,
                y: rm_y,
                w: rm_w,
                h: rm_h,
                action: Action::Noop,
            });
            self.hit_dirty_override = None;
            y += 30;
        }
        y as f32
    }

    fn paint_leetcode(&mut self, img: &mut Frame, live: &Live, x: f32, y: f32, w: f32) -> f32 {
        let b = bp(img);
        let title_lh = lh_of(img, 11.0, FACE_UI);
        let row_h = title_lh + 2.0; // .lc-row padding 1px 0
        let empty_lh = lh_of(img, 9.0, FACE_UI) + 4.0; // .lc-empty font 9 + padding 2px 0
        let inner_h = match live.leetcode.as_ref() {
            Some(_) => row_h,
            None => empty_lh,
        };
        let h = b * 2.0 + 8.0 + inner_h;
        fill_box(img, x, y, w, h, 7.0, CARD);
        box_border(img, x, y, w, h, 7.0, [26, 35, 50, 20], false);
        let cx = x + b + 6.0;
        let cw = w - 2.0 * (b + 6.0);
        match live.leetcode.as_ref() {
            Some(d) => {
                let title = if d.frontend_id.is_empty() {
                    d.title_cn.clone()
                } else {
                    format!("{}. {}", d.frontend_id, d.title_cn)
                };
                let diff = match d.difficulty.to_uppercase().as_str() {
                    "EASY" => ("【简单】", ACCENT),
                    "MEDIUM" => ("【中等】", [176, 137, 0, 255]),
                    "HARD" => ("【困难】", [155, 34, 38, 255]),
                    _ => ("【—】", INK_SOFT),
                };
                let line_top = y + b + 4.0 + 1.0;
                let baseline = line_top + base_of(img, 11.0, FACE_UI, None);
                let diff_w = measure_f(img, diff.0, 10.0, 600, FACE_UI, 0.0);
                let title_w = (cw - 6.0 - diff_w).max(12.0);
                txt(
                    img, cx, line_top, title_w, &title, INK, 11.0, 700, FACE_UI, A_LEFT,
                    0.0, None,
                );
                txt_base(
                    img, cx, cw, baseline, diff.0, diff.1, 10.0, 700, FACE_UI, A_RIGHT, 0.0,
                );
                self.push_hit(Hit {
                    x: x as i32,
                    y: y as i32,
                    w: w as i32,
                    h: h as i32,
                    action: Action::OpenUrl(format!(
                        "https://leetcode.cn/problems/{}/",
                        d.title_slug
                    )),
                });
            }
            None => {
                txt(
                    img,
                    cx,
                    y + b + 4.0 + 2.0,
                    cw,
                    "加载中…",
                    INK_SOFT,
                    9.0,
                    400,
                    FACE_UI,
                    A_LEFT,
                    0.0,
                    None,
                );
            }
        }
        y + h
    }

    fn paint_music(&mut self, img: &mut Frame, live: &Live, x: f32, y: f32, w: f32) -> f32 {
        let b = bp(img);
        let margin_top = 6.0f32;
        let card_y = y + margin_top;
        let art = tok("qqm.art", 44) as f32;
        let pad_y = tok("qqm.padY", 5) as f32;
        let pad_x = tok("qqm.padX", 6) as f32;
        let card_h = b * 2.0 + pad_y * 2.0 + art;
        let (title, artist, playing) = match live.music.as_ref() {
            Some(m) if m.active => (
                if m.title.is_empty() {
                    "未知曲目".into()
                } else {
                    m.title.clone()
                },
                if m.artist.is_empty() {
                    if m.album.is_empty() {
                        "QQ 音乐".into()
                    } else {
                        m.album.clone()
                    }
                } else {
                    m.artist.clone()
                },
                m.status == "playing",
            ),
            Some(m) => (
                "未在播放".into(),
                if m.hint.is_empty() {
                    "连接 QQ 音乐中…".into()
                } else {
                    m.hint.clone()
                },
                false,
            ),
            None => (
                "未在播放".into(),
                "在 QQ 音乐里点播放，这里会显示曲目".into(),
                false,
            ),
        };
        let (card_bg, card_border) = if playing {
            ([45, 106, 79, 20], [45, 106, 79, 51])
        } else {
            ([255, 255, 255, 56], [26, 35, 50, 20])
        };
        fill_box(img, x, card_y, w, card_h, 12.0, card_bg);
        box_border(img, x, card_y, w, card_h, 12.0, card_border, false);
        let content_x = x + b + pad_x;
        let content_y = card_y + b + pad_y;
        // .qqm-art: 44×44, radius 9; CSS gradient fallback + box-shadow ring.
        if let Some(pic) = live.music_art.as_ref() {
            let key = format!(
                "music_art:{:p}:{:x}:{:x}",
                Arc::as_ptr(pic),
                pic.width(),
                sample_hash(pic)
            );
            blit_fit_f_cached(img, &key, pic, content_x, content_y, art, art, 9.0);
        } else {
            let grad = music_art_gradient();
            blit_fit_f_cached(img, "music_grad", grad, content_x, content_y, art, art, 9.0);
            txt_vc(
                img,
                content_x,
                content_y - 0.9,
                art,
                art,
                "♪",
                [45, 106, 79, 128],
                14.0,
                400,
                FACE_SYMBOL,
                A_CENTER,
                0.0,
            );
        }
        let art_hover = self.pointer_in(
            content_x as i32,
            content_y as i32,
            art as i32,
            art as i32,
        );
        box_border(
            img,
            content_x,
            content_y,
            art,
            art,
            9.0,
            if art_hover {
                [45, 106, 79, 71]
            } else {
                [26, 35, 50, 15]
            },
            false,
        );

        // .qqm-transport: inline-flex, padding 2px, gap 0, border 1px.
        let play = tok("qqm.play", 26) as f32;
        let ctrl = tok("qqm.ctrl", 24) as f32;
        let tr_h = play + 4.0 + b * 2.0;
        let tr_w = ctrl * 2.0 + play + 4.0 + b * 2.0;
        let tx = x + w - b - pad_x - tr_w;
        let ty = content_y + (art - tr_h) * 0.5;
        fill_box(img, tx, ty, tr_w, tr_h, tr_h * 0.5, [26, 35, 50, 15]);
        box_border(img, tx, ty, tr_w, tr_h, tr_h * 0.5, [26, 35, 50, 13], false);
        let inner_y = ty + b + 2.0;
        let prev_x = tx + b + 2.0;
        let play_x = prev_x + ctrl;
        let next_x = play_x + play;
        let side_y = inner_y + (play - ctrl) * 0.5;

        let prev_hover = self.pointer_in(
            prev_x as i32,
            side_y as i32,
            ctrl as i32,
            ctrl as i32,
        );
        if prev_hover {
            fill_box(img, prev_x, side_y, ctrl, ctrl, ctrl * 0.5, [255, 255, 255, 140]);
        }
        let side_ink = if prev_hover { INK } else { INK_SOFT };
        paint_qq_icon(img, QqIcon::Prev, prev_x, side_y, ctrl, 11.0, side_ink);

        let play_hover = self.pointer_in(
            play_x as i32,
            inner_y as i32,
            play as i32,
            play as i32,
        );
        // box-shadow: 0 2px 6px rgba(45,106,79,0.25) — soft stack, no blur filter available.
        for k in 0..4 {
            let pad = 1.5 + k as f32 * 1.6;
            fill_box(
                img,
                play_x - pad,
                inner_y + 2.0 - pad,
                play + pad * 2.0,
                play + pad * 2.0,
                (play + pad * 2.0) * 0.5,
                [45, 106, 79, 7],
            );
        }
        let play_c = if playing {
            [27, 67, 50, 255]
        } else if play_hover {
            [36, 90, 67, 255]
        } else {
            ACCENT
        };
        fill_box(img, play_x, inner_y, play, play, play * 0.5, play_c);
        paint_qq_icon(
            img,
            if playing { QqIcon::Pause } else { QqIcon::Play },
            play_x,
            inner_y,
            play,
            10.0,
            [248, 250, 252, 255],
        );

        let next_hover = self.pointer_in(
            next_x as i32,
            side_y as i32,
            ctrl as i32,
            ctrl as i32,
        );
        if next_hover {
            fill_box(img, next_x, side_y, ctrl, ctrl, ctrl * 0.5, [255, 255, 255, 140]);
        }
        let next_ink = if next_hover { INK } else { INK_SOFT };
        paint_qq_icon(img, QqIcon::Next, next_x, side_y, ctrl, 11.0, next_ink);

        // title / artist: grid col 2, rows 1fr/1fr with 2px row-gap.
        let title_x = content_x + art + 8.0;
        let mid_w = (tx - 8.0 - title_x).max(24.0);
        let title_lh = 12.0 * 1.15;
        let artist_lh = 10.0 * 1.15;
        let row_h = (art - 2.0) * 0.5;
        let title_top = content_y + row_h - title_lh;
        let artist_top = content_y + row_h + 2.0;
        txt(
            img, title_x, title_top, mid_w, &title, INK, 12.0, 600, FACE_UI, A_LEFT, -0.01,
            Some(title_lh),
        );
        txt(
            img,
            title_x,
            artist_top,
            mid_w,
            &artist,
            [61, 74, 92, 191],
            10.0,
            400,
            FACE_UI,
            A_LEFT,
            0.0,
            Some(artist_lh),
        );
        self.push_hit(Hit {
            x: content_x as i32,
            y: content_y as i32,
            w: art as i32,
            h: art as i32,
            action: Action::MusicLaunch,
        });
        self.push_hit(Hit {
            x: prev_x as i32,
            y: side_y as i32,
            w: ctrl as i32,
            h: ctrl as i32,
            action: Action::MusicPrev,
        });
        self.push_hit(Hit {
            x: play_x as i32,
            y: inner_y as i32,
            w: play as i32,
            h: play as i32,
            action: Action::MusicToggle,
        });
        self.push_hit(Hit {
            x: next_x as i32,
            y: side_y as i32,
            w: ctrl as i32,
            h: ctrl as i32,
            action: Action::MusicNext,
        });
        y + margin_top + card_h
    }

    fn paint_sys(&mut self, img: &mut Frame, live: &Live, x: f32, y: f32, w: f32) -> f32 {
        let b = bp(img);
        let pad_x = tok("sys.padX", 6) as f32;
        let pad_y = tok("sys.padY", 3) as f32;
        let ring = tok("sys.ring", 48) as f32;
        let h = b * 2.0 + pad_y * 2.0 + ring;
        fill_box(img, x, y, w, h, 8.0, [255, 255, 255, 97]);
        box_border(img, x, y, w, h, 8.0, [26, 35, 50, 31], false);
        let Some(s) = live.sys.as_ref() else {
            txt(
                img,
                x + b + pad_x,
                y + b + pad_y + 2.0,
                w - 2.0 * (b + pad_x),
                "采样中…",
                INK_SOFT,
                9.0,
                400,
                FACE_UI,
                A_LEFT,
                0.0,
                None,
            );
            return y + h;
        };
        let cx0 = x + b + pad_x;
        let cy0 = y + b + pad_y;
        let cw = w - 2.0 * (b + pad_x);
        let mem_pct = if s.mem_total_bytes == 0 {
            0.0
        } else {
            (s.mem_used_bytes as f32 / s.mem_total_bytes as f32) * 100.0
        };
        let cpu = s.cpu_pct.clamp(0.0, 100.0);
        let ring1_x = cx0;
        let ring2_x = cx0 + ring + 4.0;
        let ring_y = cy0;
        let app_colors: [[u8; 4]; 3] = [
            [45, 106, 79, 255],
            [82, 183, 136, 255],
            [149, 213, 178, 255],
        ];
        let rest_c = [26, 35, 50, 36];

        // memory ring segments: top-3 processes by memory + rest
        let mut mem_segs: Vec<(f32, [u8; 4])> = Vec::new();
        if s.mem_total_bytes > 0 {
            let mut apps: Vec<&crate::domain::sys_res::SysResAppDto> =
                s.apps.iter().collect();
            apps.sort_by(|a, b| b.mem_bytes.cmp(&a.mem_bytes));
            let mut used = 0.0f32;
            for (i, a) in apps.iter().take(3).enumerate() {
                let p = (a.mem_bytes as f32 / s.mem_total_bytes as f32 * 100.0).clamp(0.0, 100.0);
                if p > 0.0 {
                    mem_segs.push((p, app_colors[i.min(2)]));
                    used += p;
                }
            }
            let rest = (100.0 - used).max(0.0);
            if rest > 0.0 || mem_segs.is_empty() {
                mem_segs.push((rest.max(if mem_segs.is_empty() { 100.0 } else { 0.0 }), rest_c));
            }
        } else {
            mem_segs.push((100.0, rest_c));
        }
        // cpu ring segments: top-3 by cpu share of global CPU
        let mut cpu_segs: Vec<(f32, [u8; 4])> = Vec::new();
        {
            let mut apps: Vec<&crate::domain::sys_res::SysResAppDto> =
                s.apps.iter().collect();
            apps.sort_by(|a, b| b.cpu_pct.partial_cmp(&a.cpu_pct).unwrap_or(std::cmp::Ordering::Equal));
            let weights: Vec<f32> = apps
                .iter()
                .take(3)
                .map(|a| a.cpu_pct.max(0.0))
                .collect();
            let wsum: f32 = weights.iter().sum();
            if cpu > 0.0 && wsum > 0.0 {
                for (i, wt) in weights.iter().enumerate() {
                    let p = wt / wsum * cpu;
                    if p > 0.0 {
                        cpu_segs.push((p, app_colors[i.min(2)]));
                    }
                }
            }
            let rest = (100.0 - cpu).max(0.0);
            if rest > 0.0 || cpu_segs.is_empty() {
                cpu_segs.push((rest.max(if cpu_segs.is_empty() { 100.0 } else { 0.0 }), rest_c));
            }
        }
        paint_sys_ring_segs(
            img,
            ring1_x,
            ring_y,
            ring,
            &mem_segs,
            &format!("{}%", mem_pct.round() as i32),
            &format_mem_sub(s.mem_used_bytes, s.mem_total_bytes),
            false,
        );
        paint_sys_ring_segs(
            img,
            ring2_x,
            ring_y,
            ring,
            &cpu_segs,
            &format!("{}%", cpu.round() as i32),
            "CPU",
            false,
        );

        // net block: margin-left:auto collapses on overflow; sits right after ring2 + gap4
        let net_x = ring2_x + ring + 4.0;
        let chart_w = tok("sys.chartW", 72) as f32;
        let chart_h = tok("sys.chartH", 36) as f32;
        let chart_x = net_x + b + 8.0;
        let chart_y = cy0 + (ring - chart_h) * 0.5;
        // border-left 1px rgba(26,35,50,0.1), height = chart height
        fill_box(img, net_x, chart_y, b, chart_h, 0.0, [26, 35, 50, 26]);
        paint_spark(
            img,
            chart_x,
            chart_y,
            chart_w,
            chart_h,
            &live.net_down,
            &live.net_up,
        );
        let rates_w = 3.2 * 16.0;
        let rates_x = chart_x + chart_w + 6.0;
        let rates_y = cy0 + (ring - (9.5 * 2.0 + 4.0)) * 0.5;
        let arrow_w = 0.85 * 9.5;
        let dl_s = format_rate(s.net_down_bps);
        let ul_s = format_rate(s.net_up_bps);
        // dl: Cascadia Code 9.5 / 700 accent
        txt(
            img,
            rates_x,
            rates_y,
            arrow_w + 1.0,
            "↓",
            [45, 106, 79, 217],
            9.5,
            700,
            FACE_CODE,
            A_LEFT,
            0.0,
            Some(9.5),
        );
        txt(
            img,
            rates_x + arrow_w + 2.0,
            rates_y,
            (rates_w - arrow_w - 2.0).max(8.0),
            &dl_s,
            ACCENT,
            9.5,
            700,
            FACE_CODE,
            A_LEFT,
            0.0,
            Some(9.5),
        );
        // ul: alpha .72 accent, weight 600
        let ul_top = rates_y + 9.5 + 4.0;
        txt(
            img,
            rates_x,
            ul_top,
            arrow_w + 1.0,
            "↑",
            [45, 106, 79, 156],
            9.5,
            600,
            FACE_CODE,
            A_LEFT,
            0.0,
            Some(9.5),
        );
        txt(
            img,
            rates_x + arrow_w + 2.0,
            ul_top,
            (rates_w - arrow_w - 2.0).max(8.0),
            &ul_s,
            [45, 106, 79, 184],
            9.5,
            600,
            FACE_CODE,
            A_LEFT,
            0.0,
            Some(9.5),
        );
        let _ = cw;
        y + h
    }

    fn paint_fence(&mut self, img: &mut Frame, live: &Live, left_w: i32, css_w: i32, css_h: i32) {
        let b = bp(img);
        let row_h = tok("fence.row", 42) as f32;
        self.fence_row_h = row_h;
        let x0 = left_w as f32 + 5.0;
        let y0 = 4.0f32;
        let inner_w = css_w as f32 - left_w as f32 - 10.0;
        let toolbar_bottom = self.paint_fence_toolbar(img, x0, y0, inner_w);
        if let Overlay::FenceSearch { query, selected } = self.overlay.clone() {
            self.hit_clip = None;
            self.paint_fence_search(
                img,
                live,
                x0.round() as i32,
                toolbar_bottom.round() as i32,
                inner_w.round() as i32,
                css_h,
                &query,
                selected,
            );
            return;
        }
        if let Overlay::ConfirmRestore = self.overlay {
            self.hit_clip = None;
            self.paint_confirm_restore(
                img,
                x0.round() as i32,
                toolbar_bottom.round() as i32,
                inner_w.round() as i32,
            );
            return;
        }
        let recent_items: Vec<FenceItemDto> = if live.recent.is_empty() {
            Vec::new()
        } else {
            live.recent
                .iter()
                .filter_map(|id| {
                    live.fences
                        .iter()
                        .flat_map(|f| f.items.iter())
                        .find(|it| &it.id == id)
                        .cloned()
                })
                .collect()
        };
        let mut total = 0.0f32;
        if !recent_items.is_empty() {
            total += fence_block_box_h(b, row_h, recent_items.len(), 1, false) + 6.0;
        }
        for fence in &live.fences {
            let rows = fence_rows(&fence.name, fence.rows);
            total += fence_block_box_h(b, row_h, fence.items.len(), rows, fence.collapsed) + 6.0;
        }
        let visible_top = toolbar_bottom;
        let visible_h = (css_h as f32 - visible_top).max(0.0);
        let max_scroll = (total - visible_h).max(0.0);
        self.fence_scroll_max = max_scroll;
        if self.fence_scroll_y < 0.0 {
            self.fence_scroll_y = 0.0;
        }
        if self.fence_scroll_y > max_scroll {
            self.fence_scroll_y = max_scroll;
        }
        let scroll = self.fence_scroll_y;
        self.fence_scroll_area = Some((
            left_w,
            visible_top.floor() as i32,
            css_w - left_w,
            (css_h as f32 - visible_top).ceil() as i32,
        ));
        let clip_top = visible_top;
        let clip_h = (css_h as f32 - visible_top).max(0.0);
        push_clip(img, left_w as f32, clip_top, css_w as f32 - left_w as f32, clip_h);
        self.hit_clip = Some((
            left_w,
            visible_top.floor() as i32,
            css_w - left_w,
            (css_h as f32 - visible_top).ceil() as i32,
        ));
        let mut y = visible_top - scroll;
        if !recent_items.is_empty() {
            let bh = fence_block_box_h(b, row_h, recent_items.len(), 1, false);
            let paint_ok = self
                .paint_clip
                .map(|c| rects_intersect((x0.round() as i32, y.round() as i32, inner_w.round() as i32, bh.round() as i32), c))
                .unwrap_or(true);
            if paint_ok && y + bh > clip_top && y < css_h as f32 {
                y = self.paint_fence_block(
                    img,
                    "最近",
                    &recent_items,
                    1,
                    false,
                    x0,
                    y,
                    inner_w,
                    true,
                );
            } else {
                y += bh + 6.0;
            }
        }
        for fence in &live.fences {
            let rows = fence_rows(&fence.name, fence.rows);
            let bh = fence_block_box_h(b, row_h, fence.items.len(), rows, fence.collapsed);
            let paint_ok = self
                .paint_clip
                .map(|c| rects_intersect((x0.round() as i32, y.round() as i32, inner_w.round() as i32, bh.round() as i32), c))
                .unwrap_or(true);
            if paint_ok && y + bh > clip_top && y < css_h as f32 {
                y = self.paint_fence_block(
                    img,
                    &fence.name,
                    &fence.items,
                    rows,
                    fence.collapsed,
                    x0,
                    y,
                    inner_w,
                    false,
                );
            } else {
                y += bh + 6.0;
            }
        }
        self.hit_clip = None;
        pop_clip(img);
    }

    fn paint_fence_toolbar(&mut self, img: &mut Frame, x0: f32, y: f32, inner_w: f32) -> f32 {
        let btn = 22.0f32;
        let gap = 4.0f32;
        let total = btn * 4.0 + gap * 3.0;
        let mut bx = x0 + inner_w - total;
        let actions: [Option<Action>; 4] = [
            Some(Action::OpenSearch),
            None, // autostart: visual only in preview
            Some(Action::ConfirmRestore),
            Some(Action::OpenCmdk),
        ];
        for (i, action) in actions.into_iter().enumerate() {
            let on = match i {
                0 => matches!(self.overlay, Overlay::FenceSearch { .. }),
                1 => self.autostart,
                _ => false,
            };
            let hx = bx.round() as i32;
            let hy = y.round() as i32;
            let hovered = self.hovering(hx, hy, btn as i32, btn as i32);
            if on {
                fill_box(img, bx, y, btn, btn, 6.0, [45, 106, 79, 46]);
                box_border(img, bx, y, btn, btn, 6.0, [45, 106, 79, 115], false);
            } else if hovered {
                fill_box(img, bx, y, btn, btn, 6.0, [255, 255, 255, 217]);
                box_border(img, bx, y, btn, btn, 6.0, [26, 35, 50, 31], false);
            } else {
                fill_box(img, bx, y, btn, btn, 6.0, [255, 255, 255, 128]);
                box_border(img, bx, y, btn, btn, 6.0, [26, 35, 50, 31], false);
            }
            let ink = if on {
                ACCENT
            } else if hovered {
                INK
            } else {
                INK_SOFT
            };
            let bxi = bx.round() as i32;
            let byi = y.round() as i32;
            match i {
                0 => paint_tb_search(img, bxi, byi, btn as i32, ink),
                1 => paint_tb_power(img, bxi, byi, btn as i32, ink),
                2 => paint_tb_undo(img, bxi, byi, btn as i32, ink),
                _ => paint_tb_menu(img, bxi, byi, btn as i32, ink),
            }
            if let Some(action) = action {
                self.push_hit(Hit {
                    x: hx,
                    y: hy,
                    w: btn as i32,
                    h: btn as i32,
                    action,
                });
            }
            bx += btn + gap;
        }
        y + btn + 4.0
    }

    fn paint_fence_search(
        &mut self,
        img: &mut Frame,
        live: &Live,
        x0: i32,
        y: i32,
        inner_w: i32,
        css_h: i32,
        query: &str,
        selected: usize,
    ) {
        fill_round_rect(img, x0, y, inner_w, 28, 6, [255, 255, 255, 140]);
        stroke_round_rect(img, x0, y, inner_w, 28, 6, [45, 106, 79, 115]);
        let shown = if query.is_empty() {
            "搜索图标…  /".into()
        } else {
            format!("{query}|")
        };
        text(img, x0 + 8, y + 6, inner_w - 16, 16, &shown, INK, 10, false);
        let q = query.trim().to_lowercase();
        let mut hits: Vec<(String, FenceItemDto)> = Vec::new();
        if !q.is_empty() {
            for f in &live.fences {
                for it in &f.items {
                    if it.label.to_lowercase().contains(&q) {
                        hits.push((f.name.clone(), it.clone()));
                    }
                }
            }
        }
        let mut iy = y + 36;
        if q.is_empty() {
            text(img, x0 + 8, iy + 20, inner_w - 16, 16, "输入关键字搜索图标", INK_SOFT, 10, false);
            return;
        }
        if hits.is_empty() {
            text(
                img,
                x0 + 8,
                iy + 20,
                inner_w - 16,
                16,
                &format!("无匹配「{}」", query.trim()),
                INK_SOFT,
                10,
                false,
            );
            return;
        }
        text(
            img,
            x0 + 8,
            iy,
            inner_w - 16,
            14,
            &format!("{} 个结果", hits.len()),
            ACCENT,
            9,
            true,
        );
        iy += 16;
        for (i, (cat, item)) in hits.iter().take(10).enumerate() {
            if iy + 36 > css_h {
                break;
            }
            let hot = i == selected;
            fill_round_rect(
                img,
                x0,
                iy,
                inner_w,
                34,
                8,
                if hot {
                    [45, 106, 79, 31]
                } else {
                    [255, 255, 255, 210]
                },
            );
            self.paint_fence_item(img, item, (x0 + 4) as f32, (iy + 2) as f32, 42.0);
            text(img, x0 + 50, iy + 6, inner_w - 60, 14, &item.label, INK, 10, true);
            text(img, x0 + 50, iy + 18, inner_w - 60, 12, cat, INK_SOFT, 8, false);
            iy += 38;
        }
    }

    fn paint_confirm_restore(&mut self, img: &mut Frame, x0: i32, y: i32, inner_w: i32) {
        fill_round_rect(img, x0, y, inner_w, 90, 10, CARD);
        stroke_round_rect(img, x0, y, inner_w, 90, 10, [26, 35, 50, 40]);
        text(img, x0 + 10, y + 12, inner_w - 20, 18, "把图标还原回系统桌面？", INK, 12, true);
        fill_round_rect(img, x0 + 10, y + 48, 70, 26, 6, [26, 35, 50, 20]);
        text(img, x0 + 10, y + 52, 70, 18, "取消", INK_SOFT, 10, true);
        fill_round_rect(img, x0 + inner_w - 80, y + 48, 70, 26, 6, ACCENT);
        text(img, x0 + inner_w - 80, y + 52, 70, 18, "还原", [248, 250, 252, 255], 10, true);
        self.push_hit(Hit {
            x: x0 + 10,
            y: y + 48,
            w: 70,
            h: 26,
            action: Action::CloseOverlay,
        });
        self.push_hit(Hit {
            x: x0 + inner_w - 80,
            y: y + 48,
            w: 70,
            h: 26,
            action: Action::RestoreDesktop,
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_fence_block(
        &mut self,
        img: &mut Frame,
        name: &str,
        items: &[FenceItemDto],
        rows: u32,
        collapsed: bool,
        x0: f32,
        y: f32,
        inner_w: f32,
        recent: bool,
    ) -> f32 {
        let b = bp(img);
        let visible = if collapsed { 0 } else { (rows as usize) * 4 };
        let row_h = tok("fence.row", 42) as f32;
        let box_h = fence_block_box_h(b, row_h, items.len(), rows, collapsed);
        let title_h = 15.0f32; // padding 3+2 + line-height 10
        let (bg, border, dashed) = if recent {
            ([45, 106, 79, 20], [45, 106, 79, 51], false)
        } else {
            ([255, 255, 255, 107], [26, 35, 50, 36], true)
        };
        fill_box(img, x0, y, inner_w, box_h, 8.0, bg);
        box_border(img, x0, y, inner_w, box_h, 8.0, border, dashed);

        // .fence-title: padding 3px 4px 2px; line-height 1.25 (10px); font 8/500 tracking .04em
        let title_line_top = y + b + 2.0 + 3.0;
        let title_baseline = title_line_top + base_of(img, 8.0, FACE_UI, Some(10.0));
        let title_x = x0 + b + 3.0 + 4.0;
        let title_right = x0 + inner_w - b - 3.0 - 4.0;
        txt(
            img,
            title_x,
            title_line_top,
            (title_right - title_x).max(12.0),
            name,
            INK_SOFT,
            8.0,
            500,
            FACE_UI,
            A_LEFT,
            0.04,
            Some(10.0),
        );
        // em: 7/400 #8b9cb3 + caret 7px + margin-left 2
        let count = items.len().to_string();
        let count_w = measure_f(img, &count, 7.0, 400, FACE_UI, 0.04);
        let count_x = title_right - 9.0 - count_w;
        txt_base(
            img,
            count_x,
            count_w + 2.0,
            title_baseline,
            &count,
            [139, 156, 179, 255],
            7.0,
            400,
            FACE_UI,
            A_LEFT,
            0.04,
        );
        let caret_x = title_right - 7.0;
        let xh = x_height_css(img, 8.0, FACE_UI);
        let caret_cy = title_baseline - xh * 0.5;
        paint_caret_f(img, caret_x, caret_cy - 3.5, collapsed, [139, 156, 179, 255]);

        // .fence-grid: padding 3px; columns (content - 3*4)/4; rows 42 + gap 3 (+3 col gap)
        if !collapsed {
            let grid_x = x0 + b + 3.0;
            let grid_w = inner_w - 2.0 * (b + 3.0);
            let grid_top = y + b + 2.0 + title_h;
            let col_gap = 4.0f32;
            let col_w = (grid_w - 6.0 - col_gap * 3.0) / 4.0;
            for (i, item) in items.iter().take(visible).enumerate() {
                let col = (i % 4) as f32;
                let row = (i / 4) as f32;
                let ix = grid_x + 3.0 + col * (col_w + col_gap);
                let iy = grid_top + 3.0 + row * (row_h + 3.0);
                self.paint_fence_item(img, item, ix, iy, col_w);
            }
        }

        // click target for title row (recent header is not interactive)
        if !recent {
            self.push_hit(Hit {
                x: x0.round() as i32,
                y: y.round() as i32,
                w: inner_w.round() as i32,
                h: 16,
                action: Action::ToggleFence(name.to_string()),
            });
        }
        y + box_h + 6.0
    }

    fn paint_fence_item(&mut self, img: &mut Frame, item: &FenceItemDto, x: f32, y: f32, w: f32) {
        let face = tok("fence.face", 24) as f32;
        let row_h = tok("fence.row", 42) as f32;
        let hx = x.round() as i32;
        let hy = y.round() as i32;
        let hw = w.round() as i32;
        let hr = row_h.round() as i32;
        let rect = (hx, hy, hw, hr);
        let hovered = self.hover_trail.is_current(rect) || self.hovering(hx, hy, hw, hr);
        let leaving = self.hover_trail.is_stale(rect);
        if let Some(c) = self.paint_clip {
            if !hovered && !leaving && !rects_intersect(expand_rect(rect, HOVER_PAD), c) {
                self.hit_dirty_override = Some(expand_rect(rect, HOVER_PAD));
                self.push_hit(Hit {
                    x: hx,
                    y: hy,
                    w: hw,
                    h: hr,
                    action: Action::Launch {
                        path: item.path.clone(),
                        id: item.id.clone(),
                    },
                });
                self.hit_dirty_override = None;
                return;
            }
        }
        let pressed = self.pressed_rect == Some(rect);
        let released = self.released_rect == Some(rect);
        let now = Instant::now();
        // Exclusive: abandoned cells snap idle in the same frame. Scale/shadow
        // on the live cell are full on first present so hover isn't a frame late.
        let h_ease = if hovered { 1.0 } else { 0.0 };
        let active = if pressed {
            self.press_ease(now)
        } else if released {
            self.release_ease(now)
        } else {
            0.0
        };
        let si = 1.0 - 0.04 * active;
        let sf = 1.0 + 0.04 * h_ease * (1.0 - active);

        let label_lh = 8.0 * 1.15;
        let content_h = face + 2.0 + label_lh;
        let inner_h = row_h - 6.0; // padding 3px top/bottom
        let face_y = y + 3.0 + (inner_h - content_h) * 0.5;
        let face_x = x + (w - face) * 0.5;
        let ci_x = x + w * 0.5;
        let ci_y = y + row_h * 0.5;
        let cf_x = face_x + face * 0.5;
        let cf_y = face_y + face * 0.5;

        let item_dx = ci_x * (1.0 - si);
        let item_dy = ci_y * (1.0 - si);
        let need_item = (si - 1.0).abs() > 0.0005;
        if need_item {
            img.set_css_affine(si, item_dx, item_dy);
        }

        let hover_a = fence_hover_bg_alpha(hovered && active <= 0.0005);
        let base_bg = [255u8, 255, 255, hover_a];
        let bg = if active > 0.0005 {
            blend_rgba(
                [255, 255, 255, 0],
                [45, 106, 79, 41],
                active,
            )
        } else {
            base_bg
        };
        if bg[3] > 0 {
            fill_box(img, x, y, w, row_h, 8.0, bg);
        }

        let total_scale = si * sf;
        let face_dx = ci_x * (1.0 - si) + si * cf_x * (1.0 - sf);
        let face_dy = ci_y * (1.0 - si) + si * cf_y * (1.0 - sf);
        if (total_scale - 1.0).abs() > 0.0005 {
            img.set_css_affine(total_scale, face_dx, face_dy);
        }
        let shadow_amt = h_ease * (1.0 - active);
        if shadow_amt > 0.005 {
            // CSS: box-shadow: 0 2px 6px rgba(26,35,50,0.16)
            let a_outer = (18.0 * shadow_amt).round().clamp(0.0, 255.0) as u8;
            let a_inner = (28.0 * shadow_amt).round().clamp(0.0, 255.0) as u8;
            fill_box(
                img,
                face_x - 2.0,
                face_y + 1.0,
                face + 4.0,
                face + 6.0,
                8.0,
                [26, 35, 50, a_outer],
            );
            fill_box(
                img,
                face_x - 0.5,
                face_y + 2.0,
                face + 1.0,
                face + 3.0,
                6.5,
                [26, 35, 50, a_inner],
            );
        }
        fill_box(img, face_x, face_y, face, face, 6.0, [255, 255, 255, 64]);
        let icon_path = item.icon.clone();
        let mut drew_icon = false;
        if let Some(path) = icon_path.as_deref() {
            if !self.icons.contains_key(path) {
                let loaded = load_icon_image(path);
                self.icons.insert(path.to_string(), loaded);
            }
            if let Some(Some(icon)) = self.icons.get(path) {
                let fw = face.round() as i32;
                let iw = icon.width() as i32;
                let ih = icon.height() as i32;
                let key = format!("icon:{path}:{fw}:{fw}:6:{iw}:{ih}");
                blit_fit_f_cached(img, &key, icon, face_x, face_y, face, face, 6.0);
                drew_icon = true;
            }
        }
        if !drew_icon {
            let ch = item.label.chars().next().unwrap_or('?').to_string();
            let line_top = face_y + (face - lh_of(img, 10.0, FACE_UI)) * 0.5;
            txt(
                img,
                face_x,
                line_top,
                face,
                &ch,
                INK,
                10.0,
                600,
                FACE_UI,
                A_CENTER,
                0.0,
                None,
            );
        }
        stroke_inside_round_rect_f(
            img,
            face_x,
            face_y,
            face,
            face,
            6.0,
            bp(img),
            [255, 255, 255, 102],
            false,
        );

        if need_item {
            img.set_css_affine(si, item_dx, item_dy);
        } else {
            img.set_css_zoom();
        }
        let label_y = face_y + face + 2.0;
        let label_col = if hovered || active > 0.001 {
            INK
        } else {
            INK_SOFT
        };
        txt(
            img,
            x + 3.0,
            label_y,
            (w - 6.0).max(4.0),
            &item.label,
            label_col,
            8.0,
            400,
            FACE_UI,
            A_CENTER,
            0.0,
            Some(label_lh),
        );
        img.set_css_zoom();
        self.hit_dirty_override = Some(expand_rect(rect, HOVER_PAD));
        self.push_hit(Hit {
            x: hx,
            y: hy,
            w: hw,
            h: hr,
            action: Action::Launch {
                path: item.path.clone(),
                id: item.id.clone(),
            },
        });
        self.hit_dirty_override = None;
    }

    fn cmdk_nav(&self, query: &str) -> Vec<crate::plugin::cmdk::CmdkEntry> {
        crate::plugin::cmdk::collect_nav(
            query,
            &self.disabled,
            matches!(self.theme, Theme::Night),
            self.tint,
        )
    }

    fn cmdk_action(&self, action: crate::plugin::cmdk::CmdkAction, live: &Live) -> Action {
        use crate::plugin::cmdk::CmdkAction as A;
        match action {
            A::ToggleNight => Action::ToggleTheme,
            A::ToggleTint => Action::ToggleTint,
            A::OpenSettings => Action::OpenSettings,
            A::OpenSearch => Action::OpenSearch,
            A::ToggleEdit => Action::ToggleEdit,
            A::AddRemind => Action::AddRemind,
            A::GithubSync => Action::GithubSync,
            A::OpenMultica => {
                let url = live
                    .multica
                    .as_ref()
                    .map(|m| m.app_url.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "https://multica.app".into());
                Action::OpenUrl(url)
            }
            A::ToggleDesktopIcons => Action::ToggleDesktopIcons,
            A::TogglePlugin(id) => Action::TogglePlugin(id),
            A::ApplyPreset(id) => Action::ApplyPreset(id),
            A::OpenSettingsPlugin(id) => {
                let tab = crate::plugin::contract::load()
                    .settings
                    .nav
                    .iter()
                    .position(|n| n.plugin_id == id)
                    .unwrap_or(0);
                Action::SettingsTab(tab)
            }
            A::ReloadPlugins => Action::CloseOverlay,
        }
    }

    fn paint_settings(
        &mut self,
        img: &mut Frame,
        live: &Live,
        css_w: i32,
        css_h: i32,
        tab: usize,
        draft: &str,
    ) {
        let contract = crate::plugin::contract::load();
        let t = self.overlay_t();
        fill_rect(img, 0, 0, css_w, css_h, [14, 18, 24, (102.0 * t).round() as u8]);
        self.push_hit(Hit {
            x: 0,
            y: 0,
            w: css_w,
            h: css_h,
            action: Action::CloseOverlay,
        });
        let b = bp(img);
        let pw = (css_w as f32 * 0.92).min(560.0);
        let px = (css_w as f32 - pw) * 0.5;
        let py = (css_h as f32 * 0.10).round();
        let title_px = 13.0f32;
        let title_lh = lh_of(img, title_px, FACE_CODE);
        let close_px = 11.0f32;
        let close_lh = lh_of(img, close_px, FACE_CODE);
        let close_w = measure_f(img, &contract.settings.close, close_px, 400, FACE_CODE, 0.0)
            + 16.0
            + b * 2.0;
        let close_h = close_lh + 4.0 + b * 2.0;
        let head_content_h = title_lh.max(close_h);
        let head_h = 20.0 + head_content_h + b;

        let nav_w = 132.0f32;
        let main_x = px + b + nav_w;
        let main_w = pw - b * 2.0 - nav_w;
        let content_x = main_x + 14.0;
        let content_w = main_w - 28.0;
        let label_px = 11.0f32;
        let label_lh = lh_of(img, label_px, FACE_CODE);
        let hint_px = 11.0f32;
        let hint_lh = hint_px * 1.4;
        let input_px = 12.0f32;
        let input_lh = lh_of(img, input_px, FACE_CODE);
        let input_h = input_lh + 14.0 + b * 2.0;
        let btn_px = 12.0f32;
        let btn_lh = lh_of(img, btn_px, FACE_CODE);
        let btn_h0 = btn_lh + 12.0;
        let btn_hb = btn_lh + 12.0 + b * 2.0;
        let status_px = 12.0f32;
        let status_lh = status_px * 1.5;
        let sec_title_px = 13.0f32;
        let sec_title_lh = lh_of(img, sec_title_px, FACE_CODE);

        enum VField {
            Status {
                label: String,
                lines: Vec<String>,
                ok: bool,
            },
            Secret {
                label: String,
                placeholder: String,
                hint1: String,
                hint2: Option<Vec<String>>,
                adopt: Option<String>,
            },
            Strings(Vec<(String, String, String)>),
        }

        let items: Vec<(String, String)> = contract
            .settings
            .nav
            .iter()
            .map(|n| (n.plugin_id.clone(), n.title.clone()))
            .collect();
        let tab = if items.is_empty() {
            0
        } else {
            tab.min(items.len() - 1)
        };

        // ContributionBody order: statuses, secrets, strings (grouped).
        let mut views: Vec<VField> = Vec::new();
        if let Some(nav_item) = items.get(tab).and_then(|(id, _)| {
            contract.settings.nav.iter().find(|n| &n.plugin_id == id)
        }) {
            let plugin_id = nav_item.plugin_id.as_str();
            for field in nav_item.fields.iter().filter(|f| f.kind == "status") {
                let (msg, ok) = if plugin_id == "multica" && field.id == "config" {
                    let exists = dirs::home_dir()
                        .map(|h| h.join(".multica").join("config.json").exists())
                        .unwrap_or(false);
                    (
                        if exists {
                            "已找到 ~/.multica/config.json".to_string()
                        } else {
                            "未找到 ~/.multica/config.json".to_string()
                        },
                        exists,
                    )
                } else if let Some(m) = live.multica.as_ref() {
                    (
                        if let Some(err) = m.error.as_ref() {
                            format!("无法检测：{err}")
                        } else {
                            "已连接".to_string()
                        },
                        m.error.is_none(),
                    )
                } else {
                    ("检测中…".to_string(), true)
                };
                let lines = wrap_lines(img, &msg, status_px, 400, FACE_CODE, 0.0, content_w);
                views.push(VField::Status {
                    label: field.label.clone(),
                    lines,
                    ok,
                });
            }
            for field in nav_item.fields.iter().filter(|f| f.kind == "secret") {
                let configured = plugin_id == "github" && self.github_configured;
                let hint1 = if configured {
                    "状态：已配置（不显示明文）"
                } else {
                    "状态：未配置"
                }
                .to_string();
                let hint2_raw: Option<&str> = match plugin_id {
                    "github" if configured => Some("来源：desk 设置文件（github.json）"),
                    "github" => Some("来源：未找到 github.json"),
                    "multica" if configured => {
                        Some("写入目标：~/.multica/config.json（与 Multica 应用共用）")
                    }
                    "multica" => Some("未配置；保存后会写入 ~/.multica/config.json"),
                    _ => None,
                };
                let hint2 = hint2_raw
                    .map(|s| wrap_lines(img, s, hint_px, 400, FACE_CODE, 0.0, content_w));
                let placeholder = match plugin_id {
                    "github" => "ghp_… 或 github_pat_…",
                    "multica" => "粘贴 Multica token",
                    _ => "",
                }
                .to_string();
                let adopt = if plugin_id == "github" {
                    Some("把现有 Token 收进设置".to_string())
                } else {
                    None
                };
                views.push(VField::Secret {
                    label: field.label.clone(),
                    placeholder,
                    hint1,
                    hint2,
                    adopt,
                });
            }
            let mut strings: Vec<(String, String, String)> = Vec::new();
            for field in nav_item.fields.iter().filter(|f| f.kind == "string") {
                let placeholder = match (plugin_id, field.id.as_str()) {
                    ("stock", "code1") => "例：1.518880（沪市）",
                    ("stock", "code2") => "例：0.000066（深市）",
                    ("stock", "code3") => "例：1.605378",
                    ("weather-brief", "city") => "Shanghai",
                    _ => "",
                };
                strings.push((
                    field.label.clone(),
                    placeholder.to_string(),
                    field.id.clone(),
                ));
            }
            if !strings.is_empty() {
                views.push(VField::Strings(strings));
            }
        }

        let mut content_h = 0.0f32;
        if views.is_empty() {
            content_h += hint_lh;
        }
        for v in &views {
            match v {
                VField::Status { lines, .. } => {
                    content_h += label_lh + 6.0 + lines.len() as f32 * status_lh + 16.0;
                }
                VField::Secret { hint2, adopt, .. } => {
                    let mut h = label_lh + 6.0 + hint_lh + 8.0;
                    if let Some(l) = hint2 {
                        h += l.len() as f32 * hint_lh + 8.0;
                    }
                    h += input_h + 8.0;
                    let actions_h = if adopt.is_some() { btn_hb } else { btn_h0 };
                    h += actions_h + 16.0;
                    content_h += h;
                }
                VField::Strings(fields) => {
                    for _ in fields {
                        content_h += label_lh + 6.0 + input_h + 16.0;
                    }
                    content_h += 4.0 + btn_h0;
                }
            }
        }
        let main_h = 12.0 + sec_title_lh + 12.0 + content_h + 16.0;
        // .settings-hub-body { min-height: 240px; max-height: calc(78vh - 48px) }
        let max_body = ((css_h as f32) * 0.78 - 48.0).max(240.0);
        let body_h = main_h.max(240.0).min(max_body);
        let ph = b * 2.0 + head_h + body_h;

        fill_box(img, px, py, pw, ph, 10.0, [248, 250, 252, 245]);
        box_border(img, px, py, pw, ph, 10.0, [26, 35, 50, 41], false);
        self.push_hit(Hit {
            x: px.round() as i32,
            y: py.round() as i32,
            w: pw.round() as i32,
            h: ph.round() as i32,
            action: Action::Noop,
        });

        let head_top = py + b + 10.0;
        let title_y = head_top + (head_content_h - title_lh) * 0.5;
        txt(
            img,
            px + b + 14.0,
            title_y,
            pw - 40.0,
            &contract.settings.title,
            INK,
            13.0,
            600,
            FACE_CODE,
            A_LEFT,
            0.0,
            None,
        );
        let cx0 = px + pw - b - 14.0 - close_w;
        let cy0 = head_top + (head_content_h - close_h) * 0.5;
        box_border(img, cx0, cy0, close_w, close_h, 6.0, [26, 35, 50, 38], false);
        txt_vc(
            img,
            cx0,
            cy0,
            close_w,
            close_h,
            &contract.settings.close,
            [26, 35, 50, 191],
            11.0,
            400,
            FACE_CODE,
            A_CENTER,
            0.0,
        );
        self.push_hit(Hit {
            x: cx0.round() as i32,
            y: cy0.round() as i32,
            w: close_w.round() as i32,
            h: close_h.round() as i32,
            action: Action::CloseOverlay,
        });
        let body_top = py + b + head_h;
        fill_box(
            img,
            px + b,
            body_top - b,
            pw - b * 2.0,
            b,
            0.0,
            [26, 35, 50, 26],
        );

        if items.is_empty() {
            self.settings_nav_rect = None;
            self.settings_main_rect = None;
            self.settings_nav_max = 0.0;
            self.settings_main_max = 0.0;
            txt(
                img,
                content_x,
                body_top + 12.0,
                content_w,
                "暂无可配置项",
                [26, 35, 50, 140],
                hint_px,
                400,
                FACE_CODE,
                A_LEFT,
                0.0,
                None,
            );
            return;
        }

        // left nav (132px, padding 8, gap 4)
        fill_box(img, main_x - b, body_top, b, body_h, 0.0, [26, 35, 50, 26]);
        let item_x = px + b + 8.0;
        let item_w = nav_w - 16.0 - b;
        let nav_h = lh_of(img, 12.0, FACE_CODE) + 14.0;
        self.settings_nav_line_h = nav_h;
        let nav_view_x = px + b;
        let nav_view_w = (main_x - b - nav_view_x).max(1.0);
        let nav_total = 8.0 + items.len() as f32 * (nav_h + 4.0);
        self.settings_nav_max = (nav_total - body_h).max(0.0);
        self.settings_nav_scroll = self.settings_nav_scroll.clamp(0.0, self.settings_nav_max);
        let nav_scroll = self.settings_nav_scroll;
        self.settings_nav_rect = Some((nav_view_x, body_top, nav_view_w, body_h));
        self.settings_main_rect = Some((main_x, body_top, main_w, body_h));
        self.settings_main_max = (main_h - body_h).max(0.0);
        self.settings_main_scroll = self.settings_main_scroll.clamp(0.0, self.settings_main_max);
        let main_scroll = self.settings_main_scroll;

        push_clip(img, nav_view_x, body_top, nav_view_w, body_h);
        self.hit_clip = Some((
            nav_view_x.floor() as i32,
            body_top.floor() as i32,
            nav_view_w.ceil() as i32,
            body_h.ceil() as i32,
        ));
        let mut ny = body_top + 8.0 - nav_scroll;
        for (i, (_id, title)) in items.iter().enumerate() {
            if ny + nav_h > body_top && ny < body_top + body_h {
                let hov = self.pointer_in(
                    item_x.round() as i32,
                    ny.round() as i32,
                    item_w.round() as i32,
                    nav_h.round() as i32,
                );
                if i == tab || hov {
                    fill_box(img, item_x, ny, item_w, nav_h, 6.0, [45, 106, 79, 31]);
                }
                let col = if i == tab || hov {
                    [26, 35, 50, 255]
                } else {
                    [26, 35, 50, 179]
                };
                txt_vc(
                    img,
                    item_x + 8.0,
                    ny,
                    item_w - 16.0,
                    nav_h,
                    title,
                    col,
                    12.0,
                    400,
                    FACE_CODE,
                    A_LEFT,
                    0.0,
                );
            }
            self.push_hit(Hit {
                x: item_x.round() as i32,
                y: ny.round() as i32,
                w: item_w.round() as i32,
                h: nav_h.round() as i32,
                action: Action::SettingsTab(i),
            });
            ny += nav_h + 4.0;
        }
        self.hit_clip = None;
        pop_clip(img);

        push_clip(img, main_x, body_top, main_w, body_h);
        let mut y = body_top + 12.0 - main_scroll;
        txt(
            img,
            content_x,
            y,
            content_w,
            &items[tab].1,
            INK,
            sec_title_px,
            600,
            FACE_CODE,
            A_LEFT,
            0.0,
            None,
        );
        y += sec_title_lh + 12.0;
        for v in &views {
            match v {
                VField::Status { label, lines, ok } => {
                    txt(
                        img,
                        content_x,
                        y,
                        content_w,
                        label,
                        [26, 35, 50, 166],
                        label_px,
                        400,
                        FACE_CODE,
                        A_LEFT,
                        0.0,
                        None,
                    );
                    y += label_lh + 6.0;
                    let col = if *ok {
                        [45, 106, 79, 255]
                    } else {
                        [155, 34, 38, 255]
                    };
                    paint_lines(
                        img,
                        content_x,
                        y,
                        content_w,
                        lines,
                        status_lh,
                        status_px,
                        400,
                        FACE_CODE,
                        0.0,
                        col,
                    );
                    y += lines.len() as f32 * status_lh + 16.0;
                }
                VField::Secret {
                    label,
                    placeholder,
                    hint1,
                    hint2,
                    adopt,
                } => {
                    txt(
                        img,
                        content_x,
                        y,
                        content_w,
                        label,
                        [26, 35, 50, 166],
                        label_px,
                        400,
                        FACE_CODE,
                        A_LEFT,
                        0.0,
                        None,
                    );
                    y += label_lh + 6.0;
                    txt(
                        img,
                        content_x,
                        y,
                        content_w,
                        hint1,
                        [26, 35, 50, 140],
                        hint_px,
                        400,
                        FACE_CODE,
                        A_LEFT,
                        0.0,
                        Some(hint_lh),
                    );
                    y += hint_lh + 8.0;
                    if let Some(lines) = hint2 {
                        paint_lines(
                            img,
                            content_x,
                            y,
                            content_w,
                            lines,
                            hint_lh,
                            hint_px,
                            400,
                            FACE_CODE,
                            0.0,
                            [26, 35, 50, 140],
                        );
                        y += lines.len() as f32 * hint_lh + 8.0;
                    }
                    fill_box(
                        img,
                        content_x,
                        y,
                        content_w,
                        input_h,
                        6.0,
                        [255, 255, 255, 140],
                    );
                    box_border(
                        img,
                        content_x,
                        y,
                        content_w,
                        input_h,
                        6.0,
                        [26, 35, 50, 41],
                        false,
                    );
                    let (shown, col) = if draft.is_empty() {
                        (placeholder.as_str(), [117, 117, 117, 255])
                    } else {
                        (draft, INK)
                    };
                    txt_vc(
                        img,
                        content_x + b + 8.0,
                        y,
                        content_w - b * 2.0 - 16.0,
                        input_h,
                        shown,
                        col,
                        input_px,
                        400,
                        FACE_CODE,
                        A_LEFT,
                        0.0,
                    );
                    y += input_h + 8.0;
                    let actions_h = if adopt.is_some() { btn_hb } else { btn_h0 };
                    let save_w = measure_f(img, "保存", btn_px, 400, FACE_CODE, 0.0)
                        + 24.0;
                    fill_box(img, content_x, y, save_w, actions_h, 6.0, ACCENT);
                    txt_vc(
                        img,
                        content_x,
                        y,
                        save_w,
                        actions_h,
                        "保存",
                        [248, 255, 251, 255],
                        btn_px,
                        400,
                        FACE_CODE,
                        A_CENTER,
                        0.0,
                    );
                    if let Some(adopt_label) = adopt {
                        let sw = measure_f(img, adopt_label, btn_px, 400, FACE_CODE, 0.0)
                            + 24.0;
                        let sx = content_x + save_w + 8.0;
                        let hov = self.pointer_in(
                            sx.round() as i32,
                            y.round() as i32,
                            sw.round() as i32,
                            actions_h.round() as i32,
                        );
                        box_border(
                            img,
                            sx,
                            y,
                            sw,
                            actions_h,
                            6.0,
                            if hov {
                                [26, 35, 50, 90]
                            } else {
                                [26, 35, 50, 46]
                            },
                            false,
                        );
                        txt_vc(
                            img,
                            sx,
                            y,
                            sw,
                            actions_h,
                            adopt_label,
                            [26, 35, 50, 255],
                            btn_px,
                            400,
                            FACE_CODE,
                            A_CENTER,
                            0.0,
                        );
                        self.push_hit(Hit {
                            x: sx.round() as i32,
                            y: y.round() as i32,
                            w: sw.round() as i32,
                            h: actions_h.round() as i32,
                            action: Action::Noop,
                        });
                    }
                    y += actions_h + 16.0;
                }
                VField::Strings(fields) => {
                    for (label, placeholder, _id) in fields {
                        txt(
                            img,
                            content_x,
                            y,
                            content_w,
                            label,
                            [26, 35, 50, 166],
                            label_px,
                            400,
                            FACE_CODE,
                            A_LEFT,
                            0.0,
                            None,
                        );
                        y += label_lh + 6.0;
                        fill_box(
                            img,
                            content_x,
                            y,
                            content_w,
                            input_h,
                            6.0,
                            [255, 255, 255, 140],
                        );
                        box_border(
                            img,
                            content_x,
                            y,
                            content_w,
                            input_h,
                            6.0,
                            [26, 35, 50, 41],
                            false,
                        );
                        if !placeholder.is_empty() {
                            txt_vc(
                                img,
                                content_x + b + 8.0,
                                y,
                                content_w - b * 2.0 - 16.0,
                                input_h,
                                placeholder,
                                [117, 117, 117, 255],
                                input_px,
                                400,
                                FACE_CODE,
                                A_LEFT,
                                0.0,
                            );
                        }
                        y += input_h + 16.0;
                    }
                    y += 4.0;
                    let save_w = measure_f(img, "保存", btn_px, 400, FACE_CODE, 0.0)
                        + 24.0;
                    fill_box(img, content_x, y, save_w, btn_h0, 6.0, ACCENT);
                    txt_vc(
                        img,
                        content_x,
                        y,
                        save_w,
                        btn_h0,
                        "保存",
                        [248, 255, 251, 255],
                        btn_px,
                        400,
                        FACE_CODE,
                        A_CENTER,
                        0.0,
                    );
                    y += btn_h0;
                }
            }
        }
        pop_clip(img);
        let _ = css_h;
    }

    fn paint_chip_track(
        img: &mut Frame,
        x0: f32,
        y: f32,
        ids: &[String],
        dim: bool,
    ) -> f32 {
        use crate::plugin::cmdk::chip_label;
        let chip_h = 15.41f32;
        let bg = if dim { [45, 106, 79, 16] } else { [45, 106, 79, 31] };
        let fg = if dim { [26, 35, 50, 128] } else { INK };
        let sep_col = if dim { [26, 35, 50, 45] } else { [26, 35, 50, 89] };
        let mut x = x0;
        for (i, id) in ids.iter().enumerate() {
            if i > 0 {
                x += 3.0;
                let sep_w = measure_f(img, "›", 9.0, 400, FACE_UI, 0.0);
                txt_vc(img, x, y, sep_w.max(1.0), chip_h, "›", sep_col, 9.0, 400, FACE_UI, A_LEFT, 0.0);
                x += sep_w;
            }
            let label = chip_label(id);
            let tw = measure_f(img, &label, 10.0, 600, FACE_UI, 0.0);
            let cw = tw + 12.0;
            fill_box(img, x, y, cw, chip_h, chip_h * 0.5, bg);
            txt_vc(img, x + 6.0, y, tw.max(1.0), chip_h, &label, fg, 10.0, 600, FACE_UI, A_LEFT, 0.0);
            x += cw;
        }
        x
    }

    fn paint_cmdk_composer(
        &mut self,
        img: &mut Frame,
        px: f32,
        pw: f32,
        head_bottom: f32,
    ) -> f32 {
        let b = bp(img);
        let max_schemes = crate::store::layout::MAX_SCHEMES;
        let count = self.schemes.len().min(max_schemes);
        let card_x = px + b + 8.0;
        let card_y = head_bottom + 4.0;
        let card_w = pw - 2.0 * (b + 8.0);
        let content_x = card_x + b + 7.0;
        let content_w = card_w - 2.0 * (b + 7.0);
        let content_top = card_y + b + 5.0;
        let row1_h = 20.14f32;
        let row2_h = 21.36f32;
        let input_h = 20.10f32;
        let pill_h = 19.50f32;
        let edit_gap = 3.0f32;
        let chip_off = 7.93f32;
        let border_off = 65.31f32;
        let builtin_h = b + 3.0 + pill_h;
        let card_h = b * 2.0 + 10.0
            + row1_h + edit_gap + row2_h + edit_gap
            + chip_off + border_off + builtin_h;
        fill_box(img, card_x, card_y, card_w, card_h, 8.0, [255, 255, 255, 148]);
        box_border(img, card_x, card_y, card_w, card_h, 8.0, [26, 35, 50, 31], false);

        let chips: Vec<String> = crate::plugin::ids_from_snapshot(&self.disabled, &self.order)
            .into_iter()
            .filter(|id| crate::plugin::is_left_slot(id) || id == "fence")
            .collect();
        let active_scheme = self
            .schemes
            .iter()
            .find(|s| self.active_scheme_id.as_deref() == Some(s.id.as_str()));
        let on_scheme = self.active_preset == "scheme" && active_scheme.is_some();
        let saved: Vec<String> = active_scheme
            .map(|s| {
                crate::plugin::ids_from_snapshot(&s.disabled, &s.order)
                    .into_iter()
                    .filter(|id| crate::plugin::is_left_slot(id) || id == "fence")
                    .collect()
            })
            .unwrap_or_default();
        let draft = on_scheme && active_scheme.is_some() && saved != chips;
        let can_create = count < max_schemes;
        let name: String = active_scheme.map(|s| s.name.clone()).unwrap_or_default();

        // Row 1: 方案 label + scheme tabs + + 新建
        let row1_y = content_top;
        let label_text = format!("方案 {}/{}", count, max_schemes);
        txt_vc(
            img,
            content_x,
            row1_y,
            80.0,
            row1_h,
            &label_text,
            [61, 74, 92, 158],
            10.0,
            600,
            FACE_UI,
            A_LEFT,
            0.04,
        );
        let label_w = measure_f(img, &label_text, 10.0, 600, FACE_UI, 0.04);
        let mut tx = content_x + label_w + 6.0;
        for s in &self.schemes {
            let active = self.active_preset == "scheme"
                && self.active_scheme_id.as_deref() == Some(s.id.as_str());
            let dot = active && draft;
            let tw = measure_f(img, &s.name, 10.0, 600, FACE_UI, 0.0);
            let bw = tw + 16.0 + b * 2.0 + if dot { 8.0 } else { 0.0 };
            let (bg, border, fg) = if active {
                ([45, 106, 79, 36], [45, 106, 79, 115], ACCENT)
            } else {
                ([255, 255, 255, 179], [26, 35, 50, 36], INK_SOFT)
            };
            fill_box(img, tx, row1_y, bw, row1_h, row1_h * 0.5, bg);
            box_border(img, tx, row1_y, bw, row1_h, row1_h * 0.5, border, false);
            let text_x = if dot {
                fill_box(
                    img,
                    tx + b + 8.0,
                    row1_y + row1_h * 0.5 - 2.5,
                    5.0,
                    5.0,
                    2.5,
                    [180, 83, 9, 255],
                );
                tx + b + 8.0 + 5.0 + 3.0
            } else {
                tx + b + 8.0
            };
            txt_vc(
                img, text_x, row1_y, tw.max(1.0), row1_h, &s.name, fg, 10.0, 600, FACE_UI, A_LEFT,
                0.0,
            );
            tx += bw + 4.0;
        }
        let new_text = "+ 新建";
        let new_w = measure_f(img, new_text, 10.0, 700, FACE_UI, 0.0) + 14.0 + b * 2.0;
        let nx = content_x + content_w - new_w;
        let new_hov = can_create
            && self.pointer_in(
                nx.round() as i32,
                row1_y.round() as i32,
                new_w.round() as i32,
                row1_h.round() as i32,
            );
        let (nbg, nborder, nfg) = if can_create {
            (
                if new_hov {
                    [45, 106, 79, 41]
                } else {
                    [45, 106, 79, 20]
                },
                [45, 106, 79, 115],
                [45, 106, 79, 255],
            )
        } else {
            ([45, 106, 79, 7], [45, 106, 79, 40], [45, 106, 79, 89])
        };
        fill_box(img, nx, row1_y, new_w, row1_h, 6.0, nbg);
        box_border(img, nx, row1_y, new_w, row1_h, 6.0, nborder, true);
        txt_vc(img, nx, row1_y, new_w, row1_h, new_text, nfg, 10.0, 700, FACE_UI, A_CENTER, 0.0);
        if can_create {
            self.push_hit(Hit {
                x: nx.round() as i32,
                y: row1_y.round() as i32,
                w: new_w.round() as i32,
                h: row1_h.round() as i32,
                action: Action::Noop,
            });
        }

        // Row 2: name input + 保存/放弃/删除
        let row2_y = content_top + row1_h + 3.0;
        let btn_labels = ["保存", "放弃", "删除"];
        let mut btn_ws = [0.0f32; 3];
        let mut actions_w = 0.0f32;
        for (i, lab) in btn_labels.iter().enumerate() {
            let w = measure_f(img, lab, 10.0, 600, FACE_UI, 0.0) + 16.0 + b * 2.0;
            btn_ws[i] = w;
            actions_w += w;
            if i < 2 {
                actions_w += 4.0;
            }
        }
        let actions_x = content_x + content_w - actions_w;
        let input_w = (content_w - 6.0 - actions_w).max(40.0);
        let input_y = row2_y + (row2_h - input_h) * 0.5;
        fill_box(img, content_x, input_y, input_w, input_h, 6.0, [255, 255, 255, 217]);
        box_border(img, content_x, input_y, input_w, input_h, 6.0, [26, 35, 50, 36], false);
        let (shown_name, name_col) = if name.is_empty() {
            ("方案名称", [117, 117, 117, 255])
        } else {
            (name.as_str(), INK)
        };
        txt_vc(
            img,
            content_x + b + 7.0,
            input_y - 0.9,
            input_w - 2.0 * (b + 7.0),
            input_h,
            shown_name,
            name_col,
            11.0,
            400,
            FACE_UI,
            A_LEFT,
            0.0,
        );
        let mut bx = actions_x;
        for (i, lab) in btn_labels.iter().enumerate() {
            let disabled = match i {
                0 => !(on_scheme || count < max_schemes),
                1 => !draft,
                _ => !on_scheme,
            };
            let w = btn_ws[i];
            let hov = !disabled
                && self.pointer_in(
                    bx.round() as i32,
                    row2_y.round() as i32,
                    w.round() as i32,
                    row2_h.round() as i32,
                );
            let (mut bg, mut border, mut fg) = match i {
                0 => (
                    if hov { [36, 90, 66, 255] } else { ACCENT },
                    ACCENT,
                    [255, 255, 255, 255],
                ),
                2 => (
                    if hov {
                        [155, 34, 38, 20]
                    } else {
                        [255, 255, 255, 191]
                    },
                    if hov {
                        [155, 34, 38, 89]
                    } else {
                        [155, 34, 38, 64]
                    },
                    [155, 34, 38, 255],
                ),
                _ => (
                    if hov {
                        [45, 106, 79, 26]
                    } else {
                        [255, 255, 255, 191]
                    },
                    if hov {
                        [45, 106, 79, 89]
                    } else {
                        [26, 35, 50, 36]
                    },
                    INK,
                ),
            };
            if disabled {
                let f = 0.38f32;
                for c in [&mut bg, &mut border] {
                    for k in 0..4 {
                        c[k] = (c[k] as f32 * f).round() as u8;
                    }
                }
                fg[3] = (fg[3] as f32 * f).round() as u8;
            }
            fill_box(img, bx, row2_y, w, row2_h, 6.0, bg);
            box_border(img, bx, row2_y, w, row2_h, 6.0, border, false);
            txt_vc(img, bx, row2_y, w, row2_h, lab, fg, 10.0, 600, FACE_UI, A_CENTER, 0.0);
            if !disabled {
                self.push_hit(Hit {
                    x: bx.round() as i32,
                    y: row2_y.round() as i32,
                    w: w.round() as i32,
                    h: row2_h.round() as i32,
                    action: Action::Noop,
                });
            }
            bx += w + 4.0;
        }

        // Scheme edit: 面板 + chip tracks + status
        let edit_top = content_top + row1_h + edit_gap + row2_h + edit_gap;
        let chip_y0 = edit_top + chip_off;
        let chip_y1 = chip_y0 + 24.41;
        let status_y = chip_y0 + 47.13;
        txt(
            img,
            content_x,
            edit_top + 7.32,
            60.0,
            "面板",
            [61, 74, 92, 140],
            9.0,
            600,
            FACE_UI,
            A_LEFT,
            0.04,
            None,
        );
        let sub_w = measure_f(img, "面板", 9.0, 600, FACE_UI, 0.04);
        Self::paint_chip_track(img, content_x + sub_w + 6.0, chip_y0, &chips, false);
        if draft {
            Self::paint_chip_track(img, content_x, chip_y1, &saved, true);
        }
        let (status_text, status_col, status_weight) = if !on_scheme {
            ("改插件后新建/保存", INK_SOFT, 400)
        } else if draft {
            ("● 未保存", [180, 83, 9, 255], 600)
        } else {
            ("✓ 已保存", ACCENT, 600)
        };
        txt(
            img,
            content_x + 6.0,
            status_y,
            content_w - 6.0,
            status_text,
            status_col,
            10.0,
            status_weight,
            FACE_UI,
            A_LEFT,
            0.0,
            None,
        );

        // 内置 presets row
        let builtin_border_y = chip_y0 + border_off;
        dashed_hline(img, content_x, builtin_border_y, content_w, b, [26, 35, 50, 31]);
        let pills_y = builtin_border_y + b + 3.0;
        let builtin_label = "内置";
        txt_vc(
            img,
            content_x,
            pills_y,
            40.0,
            pill_h,
            builtin_label,
            [61, 74, 92, 140],
            10.0,
            600,
            FACE_UI,
            A_LEFT,
            0.04,
        );
        let builtin_label_w = measure_f(img, builtin_label, 10.0, 600, FACE_UI, 0.04);
        let contract = crate::plugin::contract::load();
        let mut pill_x = content_x + builtin_label_w + 6.0;
        for p in &contract.cmdk.presets {
            let on = self.active_preset == p.id;
            let w = measure_f(img, &p.name, 10.0, 600, FACE_UI, 0.0) + 14.0 + b * 2.0;
            let hov = self.pointer_in(
                pill_x.round() as i32,
                pills_y.round() as i32,
                w.round() as i32,
                pill_h.round() as i32,
            );
            let (bg, border, fg) = if on {
                ([45, 106, 79, 36], [45, 106, 79, 115], ACCENT)
            } else if hov {
                ([255, 255, 255, 179], [45, 106, 79, 71], INK)
            } else {
                ([255, 255, 255, 179], [26, 35, 50, 31], INK_SOFT)
            };
            fill_box(img, pill_x, pills_y, w, pill_h, pill_h * 0.5, bg);
            box_border(img, pill_x, pills_y, w, pill_h, pill_h * 0.5, border, false);
            txt_vc(
                img, pill_x, pills_y, w, pill_h, &p.name, fg, 10.0, 600, FACE_UI, A_CENTER, 0.0,
            );
            self.push_hit(Hit {
                x: pill_x.round() as i32,
                y: pills_y.round() as i32,
                w: w.round() as i32,
                h: pill_h.round() as i32,
                action: Action::ApplyPreset(p.id.clone()),
            });
            pill_x += w + 4.0;
        }
        card_y + card_h
    }

    fn paint_cmdk(
        &mut self,
        img: &mut Frame,
        live: &Live,
        css_w: i32,
        css_h: i32,
        query: &str,
        selected: usize,
    ) {
        use crate::plugin::cmdk::CmdkKind;
        let t = self.overlay_t();
        fill_rect(img, 0, 0, css_w, css_h, [14, 18, 24, (71.0 * t).round() as u8]);
        self.push_hit(Hit {
            x: 0,
            y: 0,
            w: css_w,
            h: css_h,
            action: Action::CloseOverlay,
        });
        let contract = crate::plugin::contract::load();
        let b = bp(img);
        let pw = (css_w as f32 * 0.90).min(440.0).max(160.0);
        let px = (css_w as f32 - pw) * 0.5;
        let py = css_h as f32 * 0.12;
        let max_h = css_h as f32 * 0.72;
        let searching = !query.trim().is_empty();

        let prompt_px = 16.0f32;
        let prompt_lh = lh_of(img, prompt_px, FACE_CODE);
        let head_h = 20.0 + prompt_lh + b;
        let head_bottom = py + b + head_h;

        let row1_h = 20.14f32;
        let row2_h = 21.36f32;
        let edit_gap = 3.0f32;
        let chip_off = 7.93f32;
        let border_off = 65.31f32;
        let pill_h = 19.50f32;
        let builtin_h = b + 3.0 + pill_h;
        let card_h = b * 2.0 + 10.0
            + row1_h + edit_gap + row2_h + edit_gap
            + chip_off + border_off + builtin_h;
        let composer_h = if searching { 0.0 } else { 4.0 + card_h };

        let items = self.cmdk_nav(query);
        let n = items.len();
        let selected = if n == 0 { 0 } else { selected.min(n - 1) };
        let title_lh = lh_of(img, 13.0, FACE_UI);
        let sec_lh = lh_of(img, 10.0, FACE_UI);
        let meta_lh = 10.0 * 1.35;

        // Build section/item rows: (optional group label, optional item index, height)
        let mut rows: Vec<(Option<String>, Option<usize>, f32)> = Vec::new();
        let mut last_group = String::new();
        let mut first_section = true;
        for (i, e) in items.iter().enumerate() {
            if e.group != last_group {
                let pad_top = if first_section { 4.0 } else { 10.0 };
                first_section = false;
                rows.push((Some(e.group.clone()), None, pad_top + sec_lh + 4.0));
                last_group = e.group.clone();
            }
            let h = match &e.kind {
                CmdkKind::Toggle { .. } => 14.0 + 20.0f32.max(title_lh),
                CmdkKind::Plugin { id, on, .. } => {
                    let ch: f32 = if *on && id != "cmdk" { 22.0 } else { 20.0 };
                    14.0 + ch.max(title_lh)
                }
                CmdkKind::Cmd { hint, .. } => {
                    14.0 + title_lh + if hint.is_some() { 2.0 + meta_lh } else { 0.0 }
                }
            };
            rows.push((None, Some(i), h));
        }
        let list_nat = 4.0 + rows.iter().map(|r| r.2).sum::<f32>() + 6.0;
        let natural = b + head_h + composer_h + list_nat + b;
        let ph = natural.min(max_h);

        fill_box(img, px, py, pw, ph, 10.0, [248, 250, 252, 235]);
        box_border(img, px, py, pw, ph, 10.0, [26, 35, 50, 41], false);
        self.push_hit(Hit {
            x: px.round() as i32,
            y: py.round() as i32,
            w: pw.round() as i32,
            h: ph.round() as i32,
            action: Action::Noop,
        });

        // Head: › + input + kbd (Cascadia Code)
        let head_top = py + b + 10.0;
        txt(
            img,
            px + b + 12.0,
            head_top,
            30.0,
            "›",
            ACCENT,
            prompt_px,
            600,
            FACE_CODE,
            A_LEFT,
            0.0,
            None,
        );
        let prompt_w = measure_f(img, "›", prompt_px, 600, FACE_CODE, 0.0);
        let input_x = px + b + 12.0 + prompt_w + 8.0 + 1.6;

        let kbd_text = contract.cmdk.esc_kbd.as_str();
        let kbd_px = 10.0f32;
        let kbd_lh = lh_of(img, kbd_px, FACE_MONO);
        let kbd_tw = measure_f(img, kbd_text, kbd_px, 400, FACE_MONO, 0.0);
        let kbd_w = kbd_tw + 10.0 + b * 2.0;
        let kbd_h = kbd_lh + 2.0 + b * 2.0;
        let kbd_x = px + pw - b - 12.0 - kbd_w;
        let kbd_y = head_top + (prompt_lh - kbd_h) * 0.5;
        fill_box(img, kbd_x, kbd_y, kbd_w, kbd_h, 4.0, [255, 255, 255, 0]);
        box_border(img, kbd_x, kbd_y, kbd_w, kbd_h, 4.0, [26, 35, 50, 38], false);
        txt_vc(
            img,
            kbd_x,
            kbd_y,
            kbd_w,
            kbd_h,
            kbd_text,
            [26, 35, 50, 115],
            kbd_px,
            400,
            FACE_MONO,
            A_CENTER,
            0.0,
        );

        let input_lh = lh_of(img, 13.0, FACE_CODE);
        let input_y = head_top + (prompt_lh - input_lh) * 0.5;
        let input_w = (kbd_x - 8.0 - input_x).max(20.0);
        let shown_q = if query.is_empty() {
            contract.cmdk.placeholder.as_str()
        } else {
            query
        };
        txt(
            img,
            input_x,
            input_y,
            input_w,
            shown_q,
            INK,
            13.0,
            400,
            FACE_CODE,
            A_LEFT,
            0.0,
            None,
        );
        fill_box(
            img,
            px + b,
            head_bottom - b,
            pw - b * 2.0,
            b,
            0.0,
            [26, 35, 50, 26],
        );

        let list_top = if searching {
            head_bottom
        } else {
            self.paint_cmdk_composer(img, px, pw, head_bottom)
        };
        let list_x = px + b;
        let list_w = pw - b * 2.0;
        let list_bottom = py + ph - b;
        let list_h = (list_bottom - list_top).max(0.0);

        if items.is_empty() {
            self.cmdk_list_rect = None;
            self.cmdk_scroll = 0.0;
            self.cmdk_scroll_max = 0.0;
            let y = list_top + 4.0 + 20.0;
            txt(
                img,
                list_x,
                y,
                list_w,
                "无匹配",
                [26, 35, 50, 128],
                12.0,
                400,
                FACE_UI,
                A_CENTER,
                0.0,
                None,
            );
            let _ = live;
            return;
        }

        let mut row_ys: Vec<(f32, f32)> = Vec::new();
        let mut ry = 4.0f32;
        for r in &rows {
            row_ys.push((ry, r.2));
            ry += r.2;
        }
        let content_total = ry + 6.0;
        let max_scroll = (content_total - list_h).max(0.0);
        let mut scroll = self.cmdk_scroll.clamp(0.0, max_scroll);
        if self.cmdk_need_reveal {
            if let Some(sel_row) = rows.iter().position(|r| r.1 == Some(selected)) {
                let (top, h) = row_ys[sel_row];
                if top - scroll < 4.0 {
                    scroll = (top - 4.0).max(0.0);
                }
                if top + h - scroll > list_h - 6.0 {
                    scroll = top + h - (list_h - 6.0);
                }
            }
            self.cmdk_need_reveal = false;
        }
        scroll = scroll.clamp(0.0, max_scroll);
        self.cmdk_scroll = scroll;
        self.cmdk_scroll_max = max_scroll;
        self.cmdk_list_rect = Some((list_x, list_top, list_w, list_h));
        {
            let mut sum = 0.0f32;
            let mut cnt = 0u32;
            for r in &rows {
                if r.1.is_some() {
                    sum += r.2;
                    cnt += 1;
                }
            }
            if cnt > 0 {
                self.cmdk_line_h = sum / cnt as f32;
            }
        }

        push_clip(img, list_x, list_top, list_w, list_h);
        self.hit_clip = Some((
            list_x.floor() as i32,
            list_top.floor() as i32,
            list_w.ceil() as i32,
            list_h.ceil() as i32,
        ));
        for (k, row) in rows.iter().enumerate() {
            let (top, row_h) = row_ys[k];
            let row_top = list_top + top - scroll;
            if row_top + row_h <= list_top || row_top >= list_top + list_h {
                continue;
            }
            if let Some(label) = &row.0 {
                let shown = if label.chars().all(|c| c.is_ascii_alphabetic()) {
                    label.to_uppercase()
                } else {
                    label.clone()
                };
                let pad_top = if k == 0 { 4.0 } else { 10.0 };
                txt(
                    img,
                    list_x + 6.0 + 10.0,
                    row_top + pad_top,
                    list_w - 32.0,
                    &shown,
                    [61, 74, 92, 140],
                    10.0,
                    600,
                    FACE_UI,
                    A_LEFT,
                    0.06,
                    None,
                );
                continue;
            }
            let Some(idx) = row.1 else { continue };
            let item = &items[idx];
            let item_x = list_x + 6.0;
            let item_w = list_w - 12.0;
            let hovered = self.hovering(
                item_x.round() as i32,
                row_top.round() as i32,
                item_w.round() as i32,
                row_h.round() as i32,
            );
            if idx == selected || hovered {
                fill_box(img, item_x, row_top, item_w, row_h, 6.0, [45, 106, 79, 31]);
            }
            let content_top = row_top + 7.0;
            let content_h = row_h - 14.0;
            match &item.kind {
                CmdkKind::Toggle { title, on, .. } | CmdkKind::Plugin { title, on, .. } => {
                    txt_vc(
                        img,
                        item_x + 10.0,
                        content_top,
                        item_w - 70.0,
                        content_h,
                        title,
                        INK,
                        13.0,
                        400,
                        FACE_UI,
                        A_LEFT,
                        0.0,
                    );
                    let switch_x = item_x + item_w - 10.0 - 34.0;
                    let switch_y = content_top + (content_h - 20.0) * 0.5;
                    if let CmdkKind::Plugin { id, on, .. } = &item.kind {
                        if *on && id != "cmdk" {
                            let ob_y = content_top;
                            let ox = switch_x - 12.0 - 46.0;
                            for (j, ch) in ["↑", "↓"].iter().enumerate() {
                                let bx = ox + j as f32 * 24.0;
                                fill_box(img, bx, ob_y, 22.0, 22.0, 4.0, [255, 255, 255, 140]);
                                box_border(
                                    img,
                                    bx,
                                    ob_y,
                                    22.0,
                                    22.0,
                                    4.0,
                                    [26, 35, 50, 31],
                                    false,
                                );
                                txt_vc(
                                    img, bx, ob_y, 22.0, 22.0, ch, INK, 11.0, 400, FACE_UI,
                                    A_CENTER, 0.0,
                                );
                            }
                        }
                    }
                    paint_switch(
                        img,
                        switch_x.round() as i32,
                        switch_y.round() as i32,
                        *on,
                    );
                }
                CmdkKind::Cmd { title, hint, .. } => {
                    txt(
                        img,
                        item_x + 10.0,
                        content_top,
                        item_w - 20.0,
                        title,
                        INK,
                        13.0,
                        400,
                        FACE_UI,
                        A_LEFT,
                        0.0,
                        None,
                    );
                    if let Some(h) = hint {
                        txt(
                            img,
                            item_x + 10.0,
                            content_top + title_lh + 2.0,
                            item_w - 20.0,
                            h,
                            [26, 35, 50, 140],
                            10.0,
                            400,
                            FACE_UI,
                            A_LEFT,
                            0.0,
                            Some(meta_lh),
                        );
                    }
                }
            }
            self.push_hit(Hit {
                x: item_x.round() as i32,
                y: row_top.round() as i32,
                w: item_w.round() as i32,
                h: row_h.round() as i32,
                action: Action::CmdkRow(idx),
            });
        }
        self.hit_clip = None;
        pop_clip(img);

        if content_total > list_h {
            let thumb_h = (list_h * list_h / content_total).max(20.0);
            let max_scroll = (content_total - list_h).max(1.0);
            let travel = (list_h - 22.0 - thumb_h).max(1.0);
            let thumb_y = list_top + 11.0 + travel * (scroll / max_scroll);
            fill_box(
                img,
                list_x + list_w - 8.5,
                thumb_y,
                6.0,
                thumb_h,
                3.0,
                [139, 139, 139, 255],
            );
        }
        let _ = live;
    }

    fn paint_overlay(&mut self, img: &mut Frame, live: &Live, css_w: i32, css_h: i32) {
        match self.overlay.clone() {
            Overlay::None => {}
            Overlay::Cmdk { query, selected } => {
                self.paint_cmdk(img, live, css_w, css_h, &query, selected);
            }
            Overlay::RemindAdd { title } => {
                fill_rect(img, 0, 0, css_w, css_h, [14, 18, 24, 71]);
                let pw = 280;
                let px = (css_w - pw) / 2;
                let py = css_h / 3;
                fill_round_rect(img, px, py, pw, 88, 10, [248, 250, 252, 235]);
                text(img, px + 12, py + 10, pw - 24, 16, "待办", INK, 11, true);
                fill_round_rect(img, px + 12, py + 32, pw - 24, 24, 6, [255, 255, 255, 200]);
                let shown = if title.is_empty() {
                    "例如：买洗洁精"
                } else {
                    title.as_str()
                };
                text(img, px + 16, py + 36, pw - 32, 16, shown, INK, 11, false);
                text(img, px + 12, py + 64, pw - 24, 16, "Enter 添加 · Esc 取消", INK_SOFT, 8, false);
            }
            Overlay::Menu { x, y, path, id } => {
                let mw = 120;
                let mh = 66;
                let mx = x.min(css_w - mw - 4).max(4);
                let my = y.min(css_h - mh - 4).max(4);
                fill_round_rect(img, mx, my, mw, mh, 6, [248, 250, 252, 240]);
                stroke_round_rect(img, mx, my, mw, mh, 6, [26, 35, 50, 40]);
                text(img, mx + 10, my + 8, mw - 16, 16, "打开", INK, 11, false);
                text(img, mx + 10, my + 28, mw - 16, 16, "打开所在位置", INK, 11, false);
                text(img, mx + 10, my + 48, mw - 16, 16, "取消", INK_SOFT, 11, false);
                self.push_hit(Hit {
                    x: mx,
                    y: my + 6,
                    w: mw,
                    h: 20,
                    action: Action::Launch {
                        path: path.clone(),
                        id: id.clone(),
                    },
                });
                self.push_hit(Hit {
                    x: mx,
                    y: my + 26,
                    w: mw,
                    h: 20,
                    action: Action::Reveal(path),
                });
            }
            Overlay::FenceSearch { .. } | Overlay::ConfirmRestore => {}
            Overlay::Settings { tab, draft } => {
                self.paint_settings(img, live, css_w, css_h, tab, &draft);
            }
        }
    }


    pub fn run(&mut self, action: Action) {
        match action {
            Action::Launch { path, id } => {
                let _ = crate::domain::fence::fence_launch(path);
                if !id.is_empty() {
                    if let Ok(ids) = crate::domain::recent::recent_push(id) {
                        if let Ok(mut live) = self.live.lock() {
                            live.recent = ids;
                        }
                    }
                }
                self.overlay = Overlay::None;
                zorder_keyboard(false);
            }
            Action::OpenUrl(url) => {
                let _ = crate::domain::fence::fence_launch(url);
                self.overlay = Overlay::None;
                zorder_keyboard(false);
            }
            Action::ToggleRemind(id) => {
                if let Ok(items) = crate::domain::remind::remind_toggle(id) {
                    if let Ok(mut live) = self.live.lock() {
                        live.remind = items;
                    }
                }
            }
            Action::AddRemind => {
                self.overlay = Overlay::RemindAdd {
                    title: String::new(),
                };
                zorder_keyboard(true);
            }
            Action::ToggleFence(name) => {
                let collapsed = self
                    .live
                    .lock()
                    .ok()
                    .and_then(|g| g.fences.iter().find(|f| f.name == name).map(|f| f.collapsed))
                    .unwrap_or(false);
                if let Ok(fences) =
                    crate::domain::fence::fence_save_ui(name, Some(!collapsed), None)
                {
                    if let Ok(mut live) = self.live.lock() {
                        live.fences = fences;
                    }
                }
            }
            Action::CmdkRow(row) => self.activate_cmdk_row(row),
            Action::Reveal(path) => {
                let _ = crate::domain::fence::ops::fence_reveal(path);
                self.overlay = Overlay::None;
            }
            Action::MusicToggle => {
                let _ = crate::domain::qqmusic::qqmusic_toggle();
            }
            Action::MusicNext => {
                let _ = crate::domain::qqmusic::qqmusic_next();
            }
            Action::MusicPrev => {
                let _ = crate::domain::qqmusic::qqmusic_prev();
            }
            Action::MusicLaunch => {
                let _ = crate::domain::qqmusic::qqmusic_launch();
            }
            Action::OpenCmdk => self.open_cmdk(),
            Action::OpenSettings => {
                self.overlay = Overlay::Settings {
                    tab: 0,
                    draft: String::new(),
                };
                self.settings_nav_scroll = 0.0;
                self.settings_main_scroll = 0.0;
                self.overlay_at = Instant::now();
                zorder_keyboard(true);
            }
            Action::SettingsTab(tab) => {
                if let Overlay::Settings { tab: t, draft } = &self.overlay {
                    let draft = draft.clone();
                    let _ = t;
                    self.overlay = Overlay::Settings { tab, draft };
                    self.settings_main_scroll = 0.0;
                }
            }
            Action::OpenSearch => {
                self.overlay = Overlay::FenceSearch {
                    query: String::new(),
                    selected: 0,
                };
                zorder_keyboard(true);
            }
            Action::ConfirmRestore => {
                self.overlay = Overlay::ConfirmRestore;
            }
            Action::RestoreDesktop => {
                // Preview must not write production desktop / HideIcons.
                self.overlay = Overlay::None;
            }
            Action::CloseOverlay => self.close_overlay(),
            Action::ToggleTheme => {
                self.theme = match self.theme {
                    Theme::Night => Theme::Day,
                    Theme::Day => Theme::Night,
                };
            }
            Action::ToggleTint => {
                self.tint = !self.tint;
            }
            Action::ToggleEdit => {
                self.editing = !self.editing;
                self.close_overlay();
            }
            Action::TogglePlugin(id) => {
                if let Some(i) = self.disabled.iter().position(|d| d == &id) {
                    self.disabled.remove(i);
                } else {
                    self.disabled.push(id);
                }
            }
            Action::ApplyPreset(id) => {
                self.active_preset = id.clone();
                self.disabled = match id.as_str() {
                    "minimal" => crate::store::layout::minimal_disabled(),
                    "fence" => crate::store::layout::fence_only_disabled(),
                    _ => crate::store::coder_disabled(),
                };
            }
            Action::GithubSync => {
                crate::host::jobs::on_tick(
                    &crate::host::tick::Tick::Data("github".into()),
                    self.live.clone(),
                );
                self.close_overlay();
            }
            Action::ToggleDesktopIcons => {
                // Preview must not write HideIcons.
                self.close_overlay();
            }
            Action::Noop => {}
        }
    }

    pub fn open_cmdk(&mut self) {
        self.overlay = Overlay::Cmdk {
            query: String::new(),
            selected: 0,
        };
        self.cmdk_scroll = 0.0;
        self.cmdk_need_reveal = true;
        self.overlay_at = Instant::now();
        zorder_keyboard(true);
    }

    pub fn close_overlay(&mut self) {
        self.overlay = Overlay::None;
        zorder_keyboard(false);
    }

    pub fn overlay_open(&self) -> bool {
        !matches!(self.overlay, Overlay::None)
    }

    pub fn open_menu(&mut self, x: i32, y: i32, path: String, id: String) {
        self.overlay = Overlay::Menu { x, y, path, id };
    }

    fn activate_cmdk_row(&mut self, row: usize) {
        let live = self.live.lock().ok().map(|g| g.clone()).unwrap_or_default();
        let Overlay::Cmdk { query, .. } = &self.overlay else {
            return;
        };
        let items = self.cmdk_nav(query);
        let Some(entry) = items.get(row) else {
            return;
        };
        use crate::plugin::cmdk::CmdkKind;
        match &entry.kind {
            CmdkKind::Toggle { id, .. } => {
                if id == "night" {
                    self.run(Action::ToggleTheme);
                } else {
                    self.run(Action::ToggleTint);
                }
            }
            CmdkKind::Plugin { id, .. } => {
                self.run(Action::TogglePlugin(id.clone()));
            }
            CmdkKind::Cmd { action, .. } => {
                use crate::plugin::cmdk::CmdkAction as A;
                match action {
                    A::OpenSettingsPlugin(pid) => {
                        let tab = crate::plugin::contract::load()
                            .settings
                            .nav
                            .iter()
                            .position(|n| n.plugin_id == *pid)
                            .unwrap_or(0);
                        self.overlay = Overlay::Settings {
                            tab,
                            draft: String::new(),
                        };
                        self.settings_nav_scroll = 0.0;
                        self.settings_main_scroll = 0.0;
                        zorder_keyboard(true);
                    }
                    A::ReloadPlugins => self.close_overlay(),
                    other => {
                        let mapped = self.cmdk_action(other.clone(), &live);
                        if !matches!(
                            mapped,
                            Action::ToggleTheme
                                | Action::ToggleTint
                                | Action::TogglePlugin(_)
                                | Action::ApplyPreset(_)
                        ) {
                            if !matches!(mapped, Action::OpenSettings | Action::OpenSearch | Action::AddRemind) {
                                self.close_overlay();
                            }
                        }
                        self.run(mapped);
                    }
                }
            }
        }
    }

    pub fn overlay_key(&mut self, key: OverlayKey) {
        if matches!(key, OverlayKey::Esc) {
            self.close_overlay();
            return;
        }
        if matches!((&self.overlay, key), (Overlay::FenceSearch { .. }, OverlayKey::Enter)) {
            let (query, selected) = match &self.overlay {
                Overlay::FenceSearch { query, selected } => (query.clone(), *selected),
                _ => (String::new(), 0),
            };
            let q = query.trim().to_lowercase();
            let live = self.live.lock().ok().map(|g| g.clone()).unwrap_or_default();
            let mut hits = Vec::new();
            for f in &live.fences {
                for it in &f.items {
                    if it.label.to_lowercase().contains(&q) {
                        hits.push(it.clone());
                    }
                }
            }
            if let Some(item) = hits.get(selected) {
                self.run(Action::Launch {
                    path: item.path.clone(),
                    id: item.id.clone(),
                });
            }
            return;
        }
        if matches!((&self.overlay, key), (Overlay::Cmdk { .. }, OverlayKey::Enter)) {
            let row = match self.overlay {
                Overlay::Cmdk { selected, .. } => selected,
                _ => 0,
            };
            self.activate_cmdk_row(row);
            return;
        }
        if matches!((&self.overlay, key), (Overlay::RemindAdd { .. }, OverlayKey::Enter)) {
            let t = match &self.overlay {
                Overlay::RemindAdd { title } => title.trim().to_string(),
                _ => String::new(),
            };
            if t.is_empty() {
                return;
            }
            if let Ok(items) = crate::domain::remind::remind_add(t, "once".into()) {
                if let Ok(mut live) = self.live.lock() {
                    live.remind = items;
                }
            }
            self.close_overlay();
            return;
        }
        match (&mut self.overlay, key) {
            (Overlay::Cmdk { query, selected }, OverlayKey::Char(c)) => {
                query.push(c);
                *selected = 0;
                self.cmdk_scroll = 0.0;
                self.cmdk_need_reveal = true;
            }
            (Overlay::Cmdk { query, selected }, OverlayKey::Backspace) => {
                query.pop();
                *selected = 0;
                self.cmdk_scroll = 0.0;
                self.cmdk_need_reveal = true;
            }
            (Overlay::Cmdk { selected, .. }, OverlayKey::Up) => {
                *selected = selected.saturating_sub(1);
                self.cmdk_need_reveal = true;
            }
            (Overlay::Cmdk { selected, .. }, OverlayKey::Down) => {
                *selected = selected.saturating_add(1);
                self.cmdk_need_reveal = true;
            }
            (Overlay::RemindAdd { title }, OverlayKey::Char(c)) => title.push(c),
            (Overlay::RemindAdd { title }, OverlayKey::Backspace) => {
                title.pop();
            }
            (Overlay::FenceSearch { query, selected }, OverlayKey::Char(c)) => {
                query.push(c);
                *selected = 0;
            }
            (Overlay::FenceSearch { query, selected }, OverlayKey::Backspace) => {
                query.pop();
                *selected = 0;
            }
            (Overlay::FenceSearch { selected, .. }, OverlayKey::Up) => {
                *selected = selected.saturating_sub(1);
            }
            (Overlay::FenceSearch { selected, .. }, OverlayKey::Down) => {
                *selected = selected.saturating_add(1);
            }
            (Overlay::Settings { draft, .. }, OverlayKey::Char(c)) => draft.push(c),
            (Overlay::Settings { draft, .. }, OverlayKey::Backspace) => {
                draft.pop();
            }
            _ => {}
        }
    }

    /// Route a wheel event (CSS coordinates) to the scrollable box under the pointer.
    pub fn wheel(&mut self, px: i32, py: i32, delta: i32, lines: f32) -> bool {
        if delta == 0 || lines == 0.0 {
            return false;
        }
        let notches = delta as f32 / 120.0;
        let in_f = |x: f32, y: f32, w: f32, h: f32| -> bool {
            let fx = px as f32;
            let fy = py as f32;
            fx >= x && fy >= y && fx < x + w && fy < y + h
        };
        if matches!(&self.overlay, Overlay::Cmdk { .. }) {
            if let Some((lx, ly, lw, lh)) = self.cmdk_list_rect {
                if in_f(lx, ly, lw, lh) {
                    let row_h = self.cmdk_line_h.max(1.0);
                    let n = if lines < 0.0 { lh / row_h } else { lines };
                    let next = (self.cmdk_scroll - notches * n * row_h)
                        .clamp(0.0, self.cmdk_scroll_max);
                    if (next - self.cmdk_scroll).abs() > 0.01 {
                        self.cmdk_scroll = next;
                        self.cmdk_need_reveal = false;
                        self.partial_hits_layer = Some(2);
                        self.mark_partial((
                            lx.floor() as i32 - 2,
                            ly.floor() as i32 - 2,
                            lw.ceil() as i32 + 4,
                            lh.ceil() as i32 + 4,
                        ));
                        return true;
                    }
                }
            }
            return false;
        }
        if matches!(&self.overlay, Overlay::Settings { .. }) {
            if let Some((nx, ny, nw, nh)) = self.settings_nav_rect {
                if in_f(nx, ny, nw, nh) {
                    let row_h = self.settings_nav_line_h.max(1.0);
                    let n = if lines < 0.0 { nh / row_h } else { lines };
                    let next = (self.settings_nav_scroll - notches * n * row_h)
                        .clamp(0.0, self.settings_nav_max);
                    if (next - self.settings_nav_scroll).abs() > 0.01 {
                        self.settings_nav_scroll = next;
                        self.partial_hits_layer = Some(2);
                        self.mark_partial((
                            nx.floor() as i32 - 1,
                            ny.floor() as i32 - 1,
                            nw.ceil() as i32 + 2,
                            nh.ceil() as i32 + 2,
                        ));
                        return true;
                    }
                }
            }
            if let Some((mx, my, mw, mh)) = self.settings_main_rect {
                if in_f(mx, my, mw, mh) {
                    let row_h = 30.0f32;
                    let n = if lines < 0.0 { mh / row_h } else { lines };
                    let next = (self.settings_main_scroll - notches * n * row_h)
                        .clamp(0.0, self.settings_main_max);
                    if (next - self.settings_main_scroll).abs() > 0.01 {
                        self.settings_main_scroll = next;
                        self.partial_hits_layer = Some(2);
                        self.mark_partial((
                            mx.floor() as i32 - 1,
                            my.floor() as i32 - 1,
                            mw.ceil() as i32 + 2,
                            mh.ceil() as i32 + 2,
                        ));
                        return true;
                    }
                }
            }
            return false;
        }
        if !matches!(&self.overlay, Overlay::None) {
            return false;
        }
        if let Some((fx, fy, fw, fh)) = self.fence_scroll_area {
            if in_f(fx as f32, fy as f32, fw as f32, fh as f32) {
                let row_h = self.fence_row_h.max(1.0);
                let n = if lines < 0.0 { fh as f32 / row_h } else { lines };
                let next = (self.fence_scroll_y - notches * n * row_h)
                    .clamp(0.0, self.fence_scroll_max);
                if (next - self.fence_scroll_y).abs() > 0.01 {
                    self.fence_scroll_y = next;
                    self.partial_hits_layer = Some(1);
                    self.mark_partial((fx, fy, fw, fh));
                    return true;
                }
            }
        }
        false
    }

    pub fn hit_item(&self, px: i32, py: i32) -> Option<(String, String)> {
        for (layer, clips) in self.hit_layers() {
            for i in (0..layer.len()).rev() {
                let h = &layer[i];
                let clip = clips.get(i).copied().flatten();
                if Self::hit_contains(h, clip, px, py) {
                    if let Action::Launch { path, id } = &h.action {
                        return Some((path.clone(), id.clone()));
                    }
                }
            }
        }
        None
    }
}

fn zorder_keyboard(on: bool) {
    crate::host::zorder::set_keyboard_input_mode(crate::host::window::hwnd_raw(), on);
}

#[derive(Clone, Copy)]
pub enum OverlayKey {
    Char(char),
    Backspace,
    Enter,
    Esc,
    Up,
    Down,
}

fn paint_bar_row(img: &mut Frame, x: f32, y: f32, w: f32, title: &str, used: f64) {
    let pct = if used.is_finite() { used.clamp(0.0, 100.0) } else { 0.0 };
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

fn cache_sync_hint(file: &str) -> String {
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

fn format_mem_sub(used: u64, total: u64) -> String {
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

fn format_rate(bps: f64) -> String {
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

fn fence_box_h(used_rows: i32, row_h: i32) -> i32 {
    // pad 2+3 + title ~14 + grid pad-y 3*2 + rows + (rows-1)*3 gap
    if used_rows <= 0 {
        return 18;
    }
    2 + 14 + 3 + used_rows * row_h + (used_rows - 1) * 3 + 3 + 3
}

fn fence_col(inner_w: i32) -> (i32, i32) {
    let gap = 4;
    let col_w = (inner_w - 6 - gap * 3) / 4;
    (col_w.max(24), gap)
}

fn tb_pt(bx: i32, by: i32, btn: i32, vx: f32, vy: f32) -> (f32, f32) {
    let size = 13.0;
    let s = size / 16.0;
    let ox = bx as f32 + (btn as f32 - size) / 2.0;
    let oy = by as f32 + (btn as f32 - size) / 2.0;
    (ox + vx * s, oy + vy * s)
}

fn paint_tb_search(img: &mut Frame, bx: i32, by: i32, btn: i32, ink: [u8; 4]) {
    let s = 13.0 / 16.0;
    let stroke = 1.6 * s;
    let (cx, cy) = tb_pt(bx, by, btn, 6.5, 6.5);
    stroke_ellipse(img, cx, cy, 4.2 * s, 4.2 * s, stroke, ink);
    let (x0, y0) = tb_pt(bx, by, btn, 9.8, 9.8);
    let (x1, y1) = tb_pt(bx, by, btn, 13.2, 13.2);
    stroke_line(img, x0, y0, x1, y1, stroke, ink);
}

/// `M8 2.2v5.2` + `M5.05 4.35a4.2 4.2 0 1 0 5.9 0` — stroke 1.6, open ring + stem.
fn paint_tb_power(img: &mut Frame, bx: i32, by: i32, btn: i32, ink: [u8; 4]) {
    let s = 13.0 / 16.0;
    let stroke = 1.6 * s;
    let (x0, y0) = tb_pt(bx, by, btn, 8.0, 2.2);
    let (x1, y1) = tb_pt(bx, by, btn, 8.0, 7.4);
    stroke_line(img, x0, y0, x1, y1, stroke, ink);
    let (cx, cy, a0, delta) = svg_arc(5.05, 4.35, 10.95, 4.35, 4.2, true, false);
    let (scx, scy) = tb_pt(bx, by, btn, cx, cy);
    stroke_arc_f(img, scx, scy, 4.2 * s, a0, a0 + delta, stroke, ink);
}

/// `M4.2 6.2A4.2 4.2 0 1 1 3.8 9` + `M4.2 3.2v3.2H7.4` — counter-clockwise arc + corner arrow.
fn paint_tb_undo(img: &mut Frame, bx: i32, by: i32, btn: i32, ink: [u8; 4]) {
    let s = 13.0 / 16.0;
    let stroke = 1.6 * s;
    let (cx, cy, a0, delta) = svg_arc(4.2, 6.2, 3.8, 9.0, 4.2, true, true);
    let (scx, scy) = tb_pt(bx, by, btn, cx, cy);
    stroke_arc_f(img, scx, scy, 4.2 * s, a0, a0 + delta, stroke, ink);
    let (ax, ay) = tb_pt(bx, by, btn, 4.2, 3.2);
    let (mx, my) = tb_pt(bx, by, btn, 4.2, 6.4);
    let (rx, ry) = tb_pt(bx, by, btn, 7.4, 6.4);
    stroke_path_f(img, &[[ax, ay], [mx, my], [rx, ry]], stroke, ink);
}

/// `M3 4.5h10 M3 8h7 M3 11.5h10` — stroke 1.5, middle line shorter.
fn paint_tb_menu(img: &mut Frame, bx: i32, by: i32, btn: i32, ink: [u8; 4]) {
    let s = 13.0 / 16.0;
    let stroke = 1.5 * s;
    for (y0, x1) in [(4.5, 13.0), (8.0, 10.0), (11.5, 13.0)] {
        let (sx, sy) = tb_pt(bx, by, btn, 3.0, y0);
        let (ex, ey) = tb_pt(bx, by, btn, x1, y0);
        stroke_line(img, sx, sy, ex, ey, stroke, ink);
    }
}

fn paint_caret_f(img: &mut Frame, x: f32, y: f32, closed: bool, ink: [u8; 4]) {
    let pts: [[f32; 2]; 3] = if closed {
        [[x + 1.0, y + 1.5], [x + 4.5, y + 3.5], [x + 1.0, y + 5.5]]
    } else {
        [[x + 0.5, y + 2.0], [x + 3.5, y + 5.0], [x + 6.5, y + 2.0]]
    };
    stroke_lines(img, &pts, 1.2, ink);
}

fn paint_caret(img: &mut Frame, x: i32, y: i32, closed: bool, ink: [u8; 4]) {
    if closed {
        stroke_lines(
            img,
            &[
                [x as f32 + 1.0, y as f32 + 1.5],
                [x as f32 + 4.5, y as f32 + 3.5],
                [x as f32 + 1.0, y as f32 + 5.5],
            ],
            1.2,
            ink,
        );
    } else {
        stroke_lines(
            img,
            &[
                [x as f32 + 0.5, y as f32 + 2.0],
                [x as f32 + 3.5, y as f32 + 5.0],
                [x as f32 + 6.5, y as f32 + 2.0],
            ],
            1.2,
            ink,
        );
    }
}

fn paint_note(img: &mut Frame, x: i32, y: i32, art: i32) {
    let ink = [45, 106, 79, 128];
    let cx = x as f32 + art as f32 * 0.42;
    let cy = y as f32 + art as f32 * 0.62;
    stroke_ellipse(img, cx, cy, 5.0, 3.6, 1.8, ink);
    stroke_line(img, cx + 4.6, cy - 1.0, cx + 4.6, cy - 16.0, 1.8, ink);
    stroke_line(img, cx + 4.6, cy - 16.0, cx + 10.0, cy - 13.0, 1.6, ink);
}

fn dashed_hline(img: &mut Frame, x: f32, y: f32, w: f32, th: f32, color: [u8; 4]) {
    let dash = 3.0f32;
    let gap = 2.0f32;
    let mut cx = x;
    while cx < x + w {
        let dw = (x + w - cx).min(dash);
        fill_box(img, cx, y, dw, th, 0.0, color);
        cx += dash + gap;
    }
}

fn paint_lines(
    img: &mut Frame,
    x: f32,
    y: f32,
    w: f32,
    lines: &[String],
    line_h: f32,
    px: f32,
    weight: i32,
    face: u8,
    tracking_em: f32,
    color: [u8; 4],
) {
    for (i, line) in lines.iter().enumerate() {
        txt(
            img,
            x,
            y + i as f32 * line_h,
            w,
            line,
            color,
            px,
            weight,
            face,
            A_LEFT,
            tracking_em,
            Some(line_h),
        );
    }
}

#[derive(Clone, Copy)]
enum QqIcon {
    Prev,
    Next,
    Play,
    Pause,
}

/// QQ music control glyphs: SVG viewBox 24 scaled to 11px (side) / 10px (play).
fn paint_qq_icon(img: &mut Frame, icon: QqIcon, bx: f32, by: f32, btn: f32, svg: f32, ink: [u8; 4]) {
    let ox = bx + (btn - svg) * 0.5;
    let oy = by + (btn - svg) * 0.5;
    let s = svg / 24.0;
    let p = |vx: f32, vy: f32| [ox + vx * s, oy + vy * s];
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| -> [[f32; 2]; 4] {
        [p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)]
    };
    match icon {
        QqIcon::Prev => {
            fill_polygon(img, &rect(6.0, 6.0, 8.0, 18.0), ink);
            fill_polygon(img, &[p(9.5, 12.0), p(18.0, 6.0), p(18.0, 18.0)], ink);
        }
        QqIcon::Next => {
            fill_polygon(img, &rect(16.0, 6.0, 18.0, 18.0), ink);
            fill_polygon(img, &[p(6.0, 6.0), p(6.0, 18.0), p(14.5, 12.0)], ink);
        }
        QqIcon::Play => {
            fill_polygon(img, &[p(8.0, 5.0), p(8.0, 19.0), p(19.0, 12.0)], ink);
        }
        QqIcon::Pause => {
            fill_polygon(img, &rect(6.0, 5.0, 10.0, 19.0), ink);
            fill_polygon(img, &rect(14.0, 5.0, 18.0, 19.0), ink);
        }
    }
}

/// CSS `linear-gradient(160deg, rgba(45,106,79,0.2), rgba(26,35,50,0.08))` for .qqm-art.
fn music_art_gradient() -> &'static RgbaImage {
    static GRAD: std::sync::OnceLock<RgbaImage> = std::sync::OnceLock::new();
    GRAD.get_or_init(|| {
        let n = 96u32;
        let mut img = RgbaImage::new(n, n);
        let ang = 160.0f32.to_radians();
        let dx = ang.sin();
        let dy = -ang.cos();
        let half = ((dx * n as f32).abs() + (dy * n as f32).abs()) * 0.5;
        let a = [45.0f32, 106.0, 79.0, 51.0];
        let b = [26.0f32, 35.0, 50.0, 20.0];
        let cx = n as f32 * 0.5;
        let cy = n as f32 * 0.5;
        for yy in 0..n {
            for xx in 0..n {
                let t = (((xx as f32 + 0.5 - cx) * dx + (yy as f32 + 0.5 - cy) * dy) / half)
                    .clamp(0.0, 1.0);
                let mut px = [0u8; 4];
                for i in 0..4 {
                    px[i] = (a[i] + (b[i] - a[i]) * t).round() as u8;
                }
                img.put_pixel(xx, yy, image::Rgba(px));
            }
        }
        img
    })
}

fn paint_external_link(img: &mut Frame, bx: i32, by: i32, ink: [u8; 4]) {
    let s = 11.0 / 16.0;
    let ox = bx as f32 + (20.0 - 11.0) / 2.0;
    let oy = by as f32 + (20.0 - 11.0) / 2.0;
    let p = |x: f32, y: f32| [ox + x * s, oy + y * s];
    stroke_lines(
        img,
        &[p(6.5, 3.5), p(4.2, 3.5), p(3.0, 4.7), p(3.0, 11.8), p(4.2, 13.0), p(11.3, 13.0), p(12.5, 11.8), p(12.5, 9.5)],
        1.2,
        ink,
    );
    stroke_lines(img, &[p(9.0, 3.5), p(12.5, 3.5), p(12.5, 7.0)], 1.2, ink);
    stroke_line(img, p(12.5, 3.5)[0], p(12.5, 3.5)[1], p(8.0, 8.0)[0], p(8.0, 8.0)[1], 1.2, ink);
}

fn paint_switch(img: &mut Frame, x: i32, y: i32, on: bool) {
    let bg = if on { ACCENT } else { [26, 35, 50, 46] };
    fill_round_rect(img, x, y, 34, 20, 10, bg);
    let kx = if on { x + 16 } else { x + 2 };
    fill_round_rect(img, kx, y + 2, 16, 16, 8, [255, 255, 255, 255]);
}

fn paint_sys_ring_segs(
    img: &mut Frame,
    ring_x: f32,
    ring_y: f32,
    ring: f32,
    segs: &[(f32, [u8; 4])],
    pct_text: &str,
    sub_text: &str,
    sub_is_app: bool,
) {
    let scale = ring / 78.0;
    let radius = 30.0 * scale;
    let stroke = 6.5 * scale;
    let outer = radius + stroke * 0.5;
    let inner = radius - stroke * 0.5;
    let cx = ring_x + ring * 0.5;
    let cy = ring_y + ring * 0.5;
    let mut start = 0.0f32;
    for (pct, c) in segs {
        let sweep = (pct / 100.0).clamp(0.0, 1.0);
        if sweep <= 0.0 {
            continue;
        }
        fill_ring_f(img, cx, cy, outer, inner, start, sweep, *c);
        start += sweep;
    }
    // center text: inset 7px box (34x34)
    let inset = ring_x + 7.0;
    let cw = ring - 14.0;
    let pct_lh = 10.0 * 1.05;
    let sub_lh = 7.0 * 1.05;
    let block_h = pct_lh + sub_lh;
    let inner_top = ring_y + 7.0;
    let pct_top = inner_top + (ring - 14.0 - block_h) * 0.5;
    txt(
        img,
        inset,
        pct_top,
        cw,
        pct_text,
        INK,
        10.0,
        700,
        FACE_CODE,
        A_CENTER,
        0.0,
        Some(pct_lh),
    );
    let (sub_color, sub_weight) = if sub_is_app {
        (ACCENT, 600)
    } else {
        ([26, 35, 50, 115], 400)
    };
    txt(
        img,
        inset,
        pct_top + pct_lh,
        cw,
        sub_text,
        sub_color,
        7.0,
        sub_weight,
        FACE_CODE,
        A_CENTER,
        0.0,
        Some(sub_lh),
    );
}

fn soft_max(vals: &[f64]) -> f64 {
    let mut s: Vec<f64> = vals
        .iter()
        .copied()
        .filter(|n| n.is_finite() && *n >= 0.0)
        .collect();
    if s.is_empty() {
        return 1.0;
    }
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let peak = *s.last().unwrap_or(&0.0);
    if peak <= 0.0 {
        return 1.0;
    }
    let rank = if s.len() >= 2 {
        ((s.len() - 1) as f64 * 0.85).floor() as usize
    } else {
        0
    }
    .min(s.len().saturating_sub(2));
    let high = s[rank];
    (high * 1.35).max(peak * 0.45).max(1.0)
}

fn smooth_series(series: &[f64]) -> Vec<f64> {
    if series.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(series.len());
    let mut prev = series[0].max(0.0);
    for v in series {
        let n = if v.is_finite() { v.max(0.0) } else { 0.0 };
        prev = prev * 0.65 + n * 0.35;
        out.push(prev);
    }
    out
}

fn spark_points(series: &[f64], w: f32, h: f32, pad_y: f32, max: f64) -> Vec<[f32; 2]> {
    if series.is_empty() {
        return Vec::new();
    }
    let n = series.len();
    let usable = (h - pad_y * 2.0).max(1.0);
    let step = if n <= 1 { 0.0 } else { w / (n as f32 - 1.0) };
    series
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let clipped = v.clamp(0.0, max);
            [
                if n <= 1 { w * 0.5 } else { i as f32 * step },
                h - pad_y - (clipped / max) as f32 * usable,
            ]
        })
        .collect()
}

fn out_last(v: &[[f32; 2]]) -> &[f32; 2] {
    v.last().unwrap_or(&[0.0, 0.0])
}

/// Midpoint quadratic sample (same geometry as the SVG path in sys-res/model.ts).
fn sample_smooth_line(pts: &[[f32; 2]]) -> Vec<[f32; 2]> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    let sub = 6;
    let n = pts.len();
    for i in 1..n - 1 {
        let p = pts[i];
        let nx = pts[i + 1];
        let mid = [(p[0] + nx[0]) * 0.5, (p[1] + nx[1]) * 0.5];
        let end = if i == n - 2 { nx } else { mid };
        let start = *out_last(&out);
        for k in 1..=sub {
            let t = k as f32 / sub as f32;
            let u = 1.0 - t;
            let x = u * u * start[0] + 2.0 * u * t * p[0] + t * t * end[0];
            let y = u * u * start[1] + 2.0 * u * t * p[1] + t * t * end[1];
            out.push([x, y]);
        }
        if i != n - 2 {
            let last = *out_last(&out);
            if (last[0] - mid[0]).abs() > 0.01 || (last[1] - mid[1]).abs() > 0.01 {
                out.push(mid);
            }
        }
    }
    out
}

fn paint_spark(img: &mut Frame, x: f32, y: f32, w: f32, h: f32, down: &[f64], up: &[f64]) {
    let base_y = h - 3.0;
    stroke_line(img, x, y + base_y, x + w, y + base_y, 1.0, [26, 35, 50, 26]);
    let down_s = smooth_series(down);
    let up_s = smooth_series(up);
    if down_s.is_empty() && up_s.is_empty() {
        return;
    }
    let mut all = down_s.clone();
    all.extend(up_s.iter().copied());
    let max = soft_max(&all);
    let dn = spark_points(&down_s, w, h, 3.0, max);
    let un = spark_points(&up_s, w, h, 3.0, max);
    if dn.len() >= 1 {
        let line = sample_smooth_line(&dn);
        if line.len() >= 2 {
            let mut poly = Vec::with_capacity(line.len() + 2);
            for p in &line {
                poly.push([x + p[0], y + p[1]]);
            }
            let first = line[0];
            let last = *line.last().unwrap();
            poly.push([x + last[0], y + base_y]);
            poly.push([x + first[0], y + base_y]);
            fill_polygon(img, &poly, [45, 106, 79, 41]);
            let stroked: Vec<[f32; 2]> =
                line.iter().map(|p| [x + p[0], y + p[1]]).collect();
            stroke_polyline_f(img, &stroked, 1.6, [45, 106, 79, 255]);
        }
    }
    if un.len() >= 1 {
        let line = sample_smooth_line(&un);
        if line.len() >= 2 {
            let stroked: Vec<[f32; 2]> =
                line.iter().map(|p| [x + p[0], y + p[1]]).collect();
            stroke_polyline_f(img, &stroked, 1.35, [82, 183, 136, 230]);
        }
    }
}

fn fence_rows(name: &str, custom: u32) -> u32 {
    if custom > 0 {
        return custom.min(5);
    }
    match name {
        "游戏" | "工具" => 3,
        "工作" | "系统" => 1,
        _ => 2,
    }
}

fn parse_hex(s: &str) -> [u8; 4] {
    let t = s.trim();
    let t = match t {
        "var(--lang-ts)" => "#3178c6",
        "var(--lang-js)" => "#f1e05a",
        "var(--lang-py)" => "#3572a5",
        "var(--lang-rs)" => "#dea584",
        other => other.trim_start_matches('#'),
    };
    let t = t.trim_start_matches('#');
    if t.len() >= 6 {
        let r = u8::from_str_radix(&t[0..2], 16).unwrap_or(128);
        let g = u8::from_str_radix(&t[2..4], 16).unwrap_or(128);
        let b = u8::from_str_radix(&t[4..6], 16).unwrap_or(128);
        [r, g, b, 255]
    } else {
        INK_SOFT
    }
}

fn crop_to_window(src: &RgbaImage, x: i32, y: i32, w: i32, h: i32) -> RgbaImage {
    let screen_w = screen_px().0.max(1) as f32;
    let screen_h = screen_px().1.max(1) as f32;
    let src_w = src.width().max(1) as f32;
    let src_h = src.height().max(1) as f32;
    // Windows wallpaper Fill = cover + center. Crop in source space, then scale.
    let cover = (screen_w / src_w).max(screen_h / src_h);
    let disp_w = src_w * cover;
    let disp_h = src_h * cover;
    let ox = (disp_w - screen_w) * 0.5;
    let oy = (disp_h - screen_h) * 0.5;
    let sx = ((x as f32 + ox) / cover).floor().max(0.0);
    let sy = ((y as f32 + oy) / cover).floor().max(0.0);
    let sw = ((w as f32) / cover).ceil().max(1.0);
    let sh = ((h as f32) / cover).ceil().max(1.0);
    let cx = (sx as u32).min(src.width().saturating_sub(1));
    let cy = (sy as u32).min(src.height().saturating_sub(1));
    let cw = (sw as u32).min(src.width().saturating_sub(cx)).max(1);
    let ch = (sh as u32).min(src.height().saturating_sub(cy)).max(1);
    let cropped = imageops::crop_imm(src, cx, cy, cw, ch).to_image();
    if cropped.width() == w as u32 && cropped.height() == h as u32 {
        cropped
    } else {
        imageops::resize(&cropped, w.max(1) as u32, h.max(1) as u32, imageops::FilterType::Lanczos3)
    }
}

fn screen_px() -> (u32, u32) {
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
        (
            GetSystemMetrics(SM_CXSCREEN).max(1) as u32,
            GetSystemMetrics(SM_CYSCREEN).max(1) as u32,
        )
    }
}

#[cfg(test)]
mod hover_trail_tests {
    use super::*;

    fn cell(i: i32) -> CssRect {
        (i * 44, 8, 40, 42)
    }

    #[test]
    fn sweep_keeps_every_abandoned_cell_in_dirty_rect() {
        let mut t = HoverTrail::new();
        assert!(t.move_to(Some(cell(0))));
        assert!(t.move_to(Some(cell(1))));
        assert!(t.move_to(Some(cell(2))));
        assert_eq!(t.current, Some(cell(2)));
        assert!(!t.is_current(cell(0)));
        assert!(!t.is_current(cell(1)));
        let d = t.dirty().expect("dirty");
        assert!(rects_intersect(d, cell(0)), "A must be redrawn idle");
        assert!(rects_intersect(d, cell(1)), "B must be redrawn idle");
        assert!(rects_intersect(d, cell(2)), "C is the live hover");
        assert_eq!(t.stale, vec![cell(0), cell(1)]);
    }

    #[test]
    fn only_the_current_cell_gets_hover_fill() {
        assert_eq!(fence_hover_bg_alpha(true), 128);
        assert_eq!(fence_hover_bg_alpha(false), 0);
    }

    #[test]
    fn forget_painted_drops_stale_inside_clip_only() {
        let mut t = HoverTrail::new();
        t.move_to(Some(cell(0)));
        t.move_to(Some(cell(1)));
        t.move_to(Some(cell(8)));
        let left = t.dirty().unwrap();
        // clip that covers 0 and 1 but not 8
        let clip = union_rect(Some(expand_rect(cell(0), HOVER_PAD)), expand_rect(cell(1), HOVER_PAD))
            .unwrap();
        t.forget_painted(clip);
        assert!(!t.is_stale(cell(0)));
        assert!(!t.is_stale(cell(1)));
        assert_eq!(t.current, Some(cell(8)));
        let d = t.dirty().unwrap();
        assert!(rects_intersect(d, cell(8)));
        assert!(!rects_intersect(d, cell(0)));
        let _ = left;
    }

    #[test]
    fn reenter_clears_stale_for_that_cell() {
        let mut t = HoverTrail::new();
        t.move_to(Some(cell(0)));
        t.move_to(Some(cell(1)));
        t.move_to(Some(cell(0)));
        assert!(t.is_current(cell(0)));
        assert!(!t.is_stale(cell(0)));
        assert!(t.is_stale(cell(1)));
    }

    #[test]
    fn same_cell_is_not_dirty() {
        let mut t = HoverTrail::new();
        assert!(t.move_to(Some(cell(0))));
        assert!(!t.move_to(Some(cell(0))));
    }
}
