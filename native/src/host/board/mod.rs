//! Coder-preset board: glass + left panels + fence. Reads production JSON; never HideIcons.

#![cfg(windows)]

pub(super) use super::d2d::Frame;
pub(super) use super::draw::{
    asc_css, baseline_offset, fill_polygon, fill_rect, fill_round_rect, fill_round_rect_f,
    force_opaque_interior, line_height_normal, measure_f, pop_clip, punch_round_alpha, push_clip,
    stroke_arc_butt_f, stroke_arc_f, stroke_ellipse, stroke_inside_round_rect_f, stroke_line,
    stroke_lines, stroke_path_f, stroke_polyline_f, stroke_round_rect, text, text_ex, text_tracked,
    x_height_css, ACCENT, CARD, FACE_CODE, FACE_MONO, FACE_SYMBOL, FACE_UI, GLASS, INK, INK_SOFT,
    MIST, RIGHT_BG,
};
pub(super) use crate::domain::cursor::CursorUsage;
pub(super) use crate::domain::fence::{FenceDto, FenceItemDto};
pub(super) use crate::domain::github::GithubSnapshotDto;
pub(super) use crate::domain::leetcode::LeetCodeDaily;
pub(super) use crate::domain::multica::MulticaSnapshotDto;
pub(super) use crate::domain::qqmusic::QqmusicNowPlaying;
pub(super) use crate::domain::remind::ReminderDto;
pub(super) use crate::domain::sys_res::SysResSnapshotDto;
pub(super) use crate::domain::wallpaper::wallpaper_rgba;
pub(super) use crate::glass::{Glass, GlassParams};
pub(super) use crate::plugin::{enabled, ids_from_snapshot, is_left_slot};
pub(super) use crate::store::{LayoutScheme, State, Theme};
pub(super) use chrono::{Datelike, Local, Timelike};
pub(super) use image::{imageops, RgbaImage};
pub(super) use std::collections::HashMap;
pub(super) use std::sync::{Arc, Mutex};
pub(super) use std::time::{Duration, Instant};

mod action;
pub(crate) mod cmdk;
mod compose;
mod ctx;
mod dirty;
pub(crate) mod fence;
mod geom;
pub(crate) mod github;
mod hit;
pub(crate) mod icon_load;
pub(crate) mod leetcode;
mod left;
pub(crate) mod multica;
pub(crate) mod music;
mod overlay;
mod paint;
pub(crate) mod remind;
pub(crate) mod settings;
mod style;
pub(crate) mod sys;
pub(crate) mod token;

pub use action::OverlayKey;
pub use ctx::{PaintCtx, SlotGeom};
pub use geom::CssRect;
pub(super) use geom::*;
pub(super) use hit::*;
pub use hit::{Action, Hit};
pub(super) use paint::*;
pub(super) use style::*;

pub const BOARD_W: i32 = 780;
pub const BOARD_H: i32 = 1030;
/// Effective zoom from master CSS capture (`native/ux-css/layout.json`).
/// `html, body { zoom: 1.28 }` compounds — do not hardcode 1.28.
pub fn zoom() -> f32 {
    crate::ux_css::zoom()
}

pub fn to_css(px: i32) -> i32 {
    crate::ux_css::css_px(px)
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
    pub last_clock_key: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Overlay {
    None,
    Cmdk {
        query: String,
        selected: usize,
    },
    RemindAdd {
        title: String,
        rule: String,
    },
    Menu {
        x: i32,
        y: i32,
        path: String,
        id: String,
    },
    FenceSearch {
        query: String,
        selected: usize,
    },
    ConfirmRestore,
    Settings {
        tab: usize,
        draft: String,
    },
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
        last_clock_key: None,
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
                if modified
                    .elapsed()
                    .map(|d| d.as_secs() < 86_400)
                    .unwrap_or(false)
                {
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
            if let Ok(mut state) = serde_json::from_str::<State>(&text) {
                let migrated = crate::store::refresh::migrate_old_factory_refresh(&mut state.refresh)
                    | crate::store::refresh::migrate_idle_sys_res(&mut state.refresh)
                    | crate::store::refresh::migrate_sys_res_1s(&mut state.refresh);
                if migrated {
                    if let Ok(out) = serde_json::to_string_pretty(&state) {
                        let _ = std::fs::write(&path, out);
                    }
                }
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
    clock_rect: Option<CssRect>,
    need_full: bool,
    collect_hits: bool,
    collect_layer: u8,
    partial_hits_layer: Option<u8>,
    pub compare: bool,
    gpu: Option<Frame>,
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

/// Crop the wallpaper to the board. `--compare` still samples the daily slot
/// so the frost isn't a bright strip of the wrong desktop.
pub(super) fn load_glass_crop(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    compare: bool,
) -> Option<RgbaImage> {
    let glass_x = if compare { x.saturating_sub(w + 24) } else { x };
    crate::domain::wallpaper::capture_desktop_rect(glass_x, y, w, h)
        .or_else(|| wallpaper_rgba().map(|src| crop_to_window(&src, glass_x, y, w, h)))
}

impl Board {
    pub fn boot(x: i32, y: i32, w: i32, h: i32, state: &State, compare: bool) -> Self {
        dlog(&format!("boot {} {},{} {}x{}", compare, x, y, w, h));
        let sample = crate::domain::wallpaper::wallpaper_sample();
        let tint_rgb = (sample.r, sample.g, sample.b);
        dlog("boot: crop glass");
        let glass = load_glass_crop(x, y, w, h, compare).map(Glass::from_image);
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
            clock_rect: None,
            need_full: false,
            collect_hits: true,
            collect_layer: 255,
            partial_hits_layer: None,
            compare,
            gpu: None,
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
}
