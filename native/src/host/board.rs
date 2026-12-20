//! Coder-preset board: glass + left panels + fence. Reads production JSON; never HideIcons.

#![cfg(windows)]

use super::draw::{
    blit, blit_round, fill_rect, fill_round_rect, overlay_rgba, punch_round_alpha, stroke_round_rect,
    text, text_mono, ACCENT, CARD, GLASS, INK, INK_SOFT, MIST, RIGHT_BG,
};
use crate::domain::cursor::CursorUsage;
use crate::domain::fence::{FenceDto, FenceItemDto};
use crate::domain::github::GithubSnapshotDto;
use crate::domain::leetcode::LeetCodeDaily;
use crate::domain::multica::MulticaSnapshotDto;
use crate::domain::remind::ReminderDto;
use crate::domain::wallpaper::wallpaper_rgba;
use crate::glass::{Glass, GlassParams};
use crate::plugin::{enabled, Slot};
use crate::store::{State, Theme};
use chrono::{Datelike, Local, Timelike};
use image::{imageops, Rgba, RgbaImage};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub const BOARD_W: i32 = 780;
pub const BOARD_H: i32 = 1030;
/// Match `html { zoom: 1.28 }` — layout in CSS px, present scaled to the HWND.
pub const ZOOM: f32 = 1.28;
const RADIUS: i32 = 14;

pub fn to_css(px: i32) -> i32 {
    ((px as f32) / ZOOM).round() as i32
}

fn css_dim(window: i32) -> i32 {
    ((window as f32) / ZOOM).round().max(1.0) as i32
}

const DAYS: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

const CONTRIB: [[u8; 4]; 5] = [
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
    pub avatar: Option<RgbaImage>,
}

#[derive(Clone, Debug)]
pub enum Overlay {
    None,
    Cmdk { query: String, selected: usize },
    RemindAdd { title: String },
    Menu { x: i32, y: i32, path: String, id: String },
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
        avatar: load_avatar(),
    }
}

fn avatar_cache_path() -> Option<std::path::PathBuf> {
    crate::paths::app_data_dir()
        .ok()
        .map(|d| d.join("cache").join("github-avatar"))
}

pub fn load_avatar() -> Option<RgbaImage> {
    let p = avatar_cache_path()?;
    let raw = image::open(&p).ok()?;
    Some(imageops::resize(
        &raw.to_rgba8(),
        28,
        28,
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
    let Ok(text) = std::fs::read_to_string(path) else {
        return State::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub struct Board {
    pub live: Arc<Mutex<Live>>,
    glass: Option<Glass>,
    icons: HashMap<String, RgbaImage>,
    hits: Vec<Hit>,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    theme: Theme,
    tint: bool,
    tint_rgb: (u8, u8, u8),
    disabled: Vec<String>,
    pub overlay: Overlay,
}

impl Board {
    pub fn boot(x: i32, y: i32, w: i32, h: i32, state: &State) -> Self {
        let sample = crate::domain::wallpaper::wallpaper_sample();
        let tint_rgb = (sample.r, sample.g, sample.b);
        let glass = wallpaper_rgba().map(|src| {
            let cropped = crop_to_window(&src, x, y, w, h);
            Glass::from_image(cropped)
        });
        Self {
            live: Arc::new(Mutex::new(load_live())),
            glass,
            icons: HashMap::new(),
            hits: Vec::new(),
            x,
            y,
            w,
            h,
            theme: state.prefs.theme,
            tint: state.prefs.tint,
            tint_rgb,
            disabled: state.layout.disabled.clone(),
            overlay: Overlay::None,
        }
    }

    pub fn hit(&self, px: i32, py: i32) -> Option<Action> {
        self.hits.iter().rev().find(|h| {
            px >= h.x && py >= h.y && px < h.x + h.w && py < h.y + h.h
        }).map(|h| h.action.clone())
    }

    pub fn compose(&mut self) -> RgbaImage {
        self.hits.clear();
        let css_w = css_dim(self.w);
        let css_h = css_dim(self.h);
        let w = css_w.max(1) as u32;
        let h = css_h.max(1) as u32;
        let mut img = if let Some(glass) = self.glass.as_mut() {
            let prepared = glass.ensure(GlassParams {
                theme: self.theme,
                tint: self.tint,
                tint_rgb: self.tint_rgb,
                width: w,
                height: h,
            });
            prepared.pixels.clone()
        } else {
            RgbaImage::from_pixel(w, h, Rgba([232, 236, 240, 255]))
        };
        overlay_rgba(&mut img, GLASS);

        let left_w = ((css_w as f32) * 1.2 / 2.1).round() as i32;
        fill_rect(&mut img, left_w, 0, css_w - left_w, css_h, RIGHT_BG);

        let live = self.live.lock().ok().map(|g| g.clone()).unwrap_or_default();
        self.paint_left(&mut img, &live, left_w);
        self.paint_fence(&mut img, &live, left_w, css_w, css_h);
        self.paint_overlay(&mut img, &live, css_w, css_h);

        stroke_round_rect(&mut img, 0, 0, css_w, css_h, RADIUS, MIST);
        punch_round_alpha(&mut img, RADIUS);
        if css_w == self.w && css_h == self.h {
            img
        } else {
            imageops::resize(
                &img,
                self.w.max(1) as u32,
                self.h.max(1) as u32,
                imageops::FilterType::Triangle,
            )
        }
    }

    fn paint_left(&mut self, img: &mut RgbaImage, live: &Live, left_w: i32) {
        let mut y = 10;
        let x = 11;
        let inner = left_w - 22;
        if enabled("github", &self.disabled) {
            y = self.paint_github(img, live, x, y, inner);
            y += 6;
        }
        if enabled("token-capsule", &self.disabled) {
            y = self.paint_token(img, live, x, y, inner);
            y += 6;
        }
        if enabled("multica", &self.disabled) {
            y = self.paint_multica(img, live, x, y, inner);
            y += 6;
        }
        if enabled("remind", &self.disabled) {
            y = self.paint_remind(img, live, x, y, inner);
            y += 6;
        }
        if enabled("leetcode-daily", &self.disabled) {
            let _ = self.paint_leetcode(img, live, x, y, inner);
        }
        let _ = Slot::Left;
    }

    fn paint_github(&mut self, img: &mut RgbaImage, live: &Live, x: i32, y: i32, w: i32) -> i32 {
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

        fill_round_rect(img, x, y, 28, 28, 14, ACCENT);
        if let Some(av) = live.avatar.as_ref() {
            blit_round(img, av, x, y, 14);
        } else {
            text(img, x, y + 6, 28, 16, &letter, [255, 255, 255, 255], 11, true);
        }
        text(img, x + 36, y, w - 90, 16, &name, INK, 12, true);
        text(img, x + 36, y + 16, w - 90, 14, &handle, INK_SOFT, 10, false);
        text(img, x + 36, y + 30, w - 90, 14, &bio, [90, 104, 120, 255], 10, false);

        let streak = snap.map(|s| s.streak.to_string()).unwrap_or_else(|| "—".into());
        text(img, x + w - 54, y, 54, 18, &streak, ACCENT, 14, true);
        text(img, x + w - 54, y + 18, 54, 12, "day streak", [107, 122, 140, 255], 8, false);

        if !login.is_empty() {
            self.hits.push(Hit {
                x,
                y,
                w,
                h: 44,
                action: Action::OpenUrl(format!("https://github.com/{login}")),
            });
        }

        let now = Local::now();
        let time = format!("{:02}:{:02}", now.hour(), now.minute());
        let date = format!(
            "{} · {} {}",
            DAYS[now.weekday().num_days_from_sunday() as usize],
            MONTHS[now.month0() as usize],
            now.day()
        );
        let cy = y + 48;
        text_mono(img, x, cy, 80, 28, &time, INK, 24, true);
        text(img, x, cy + 28, 80, 12, &date, INK_SOFT, 8, true);
        let year = snap.map(|s| s.year_total.to_string()).unwrap_or_else(|| "—".into());
        text(img, x, cy + 42, 80, 12, &format!("今年 {year}"), INK_SOFT, 9, false);

        let wall_x = x + 90;
        let wall_w = w - 90;
        text(img, wall_x, cy, 80, 12, "CONTRIBUTIONS", INK_SOFT, 8, true);
        if let Some(s) = snap {
            paint_contrib(img, wall_x, cy + 14, wall_w, s);
        }

        let mut py = cy + 64;
        text(img, x, py, w, 12, "PINNED", INK_SOFT, 8, true);
        py += 14;
        if let Some(s) = snap {
            let col_w = (w - 4) / 2;
            for (i, pin) in s.pins.iter().take(4).enumerate() {
                let px = x + (i as i32 % 2) * (col_w + 4);
                let iy = py + (i as i32 / 2) * 48;
                fill_round_rect(img, px, iy, col_w, 44, 6, CARD);
                text(img, px + 6, iy + 4, col_w - 12, 14, &pin.repo, INK, 10, true);
                text(img, px + 6, iy + 18, col_w - 12, 12, &pin.desc, [90, 104, 120, 255], 8, false);
                text(
                    img,
                    px + 6,
                    iy + 30,
                    col_w - 12,
                    12,
                    &format!("{}  ★ {}", pin.lang_name, pin.stars),
                    [107, 122, 140, 255],
                    8,
                    false,
                );
                if !login.is_empty() {
                    self.hits.push(Hit {
                        x: px,
                        y: iy,
                        w: col_w,
                        h: 44,
                        action: Action::OpenUrl(format!("https://github.com/{}", pin.repo)),
                    });
                }
            }
            py += ((s.pins.len().min(4) as i32 + 1) / 2) * 48;
        }

        text(img, x, py + 4, w, 12, "LANGUAGES", INK_SOFT, 8, true);
        py += 18;
        if let Some(s) = snap {
            let mut lx = x;
            for lang in &s.langs {
                let lw = ((w as f32) * (lang.pct as f32) / 100.0).round() as i32;
                let color = parse_hex(&lang.color);
                fill_rect(img, lx, py, lw.max(1), 4, color);
                lx += lw;
            }
            py += 10;
            let mut lx = x;
            for lang in &s.langs {
                let label = format!("{} {}%", lang.name, lang.pct);
                text(img, lx, py, 90, 12, &label, [90, 104, 120, 255], 8, false);
                lx += 90;
            }
            py += 14;
        }
        py + 4
    }

    fn paint_token(&mut self, img: &mut RgbaImage, live: &Live, x: i32, y: i32, w: i32) -> i32 {
        let h = 52;
        fill_round_rect(img, x, y, w, h, 7, CARD);
        stroke_round_rect(img, x, y, w, h, 7, [26, 35, 50, 20]);
        self.hits.push(Hit {
            x,
            y,
            w,
            h,
            action: Action::OpenUrl("https://cursor.com/dashboard?tab=usage".into()),
        });
        match live.cursor.as_ref() {
            Some(u) if u.ok => {
                let used = if u.used_pct > 0.0 {
                    u.used_pct
                } else {
                    u.auto_pct_used
                };
                paint_bar_row(img, x + 6, y + 5, w - 12, "Cursor Models", used);
                paint_bar_row(img, x + 6, y + 28, w - 12, "Other Models", u.api_pct_used);
            }
            Some(u) => {
                let hint = if u.hint.is_empty() {
                    "无法读取用量"
                } else {
                    u.hint.as_str()
                };
                text(img, x + 6, y + 16, w - 12, 16, hint, INK_SOFT, 10, false);
            }
            None => {
                text(img, x + 6, y + 16, w - 12, 16, "Cursor 用量…", INK_SOFT, 10, false);
            }
        }
        y + h
    }

    fn paint_multica(&mut self, img: &mut RgbaImage, live: &Live, x: i32, y: i32, w: i32) -> i32 {
        let snap = live.multica.as_ref();
        let n = snap.map(|s| s.issues.len().min(4).max(1)).unwrap_or(1) as i32;
        let box_h = 12 + 18 + 8 + n * 16 + 18;
        fill_round_rect(img, x, y, w, box_h, 8, CARD);
        stroke_round_rect(img, x, y, w, box_h, 8, [26, 35, 50, 20]);
        let mut y = y + 6;
        let inbox = snap.map(|s| s.inbox.to_string()).unwrap_or_else(|| "—".into());
        let doing = snap.map(|s| s.doing.to_string()).unwrap_or_else(|| "—".into());
        let review = snap.map(|s| s.review.to_string()).unwrap_or_else(|| "—".into());
        fill_round_rect(img, x + 6, y, 70, 18, 9, [180, 83, 9, 31]);
        text(img, x + 14, y + 2, 60, 14, &format!("{inbox} inbox"), [146, 64, 14, 255], 8, true);
        fill_round_rect(img, x + 82, y, 70, 18, 9, [45, 106, 79, 31]);
        text(img, x + 90, y + 2, 60, 14, &format!("{doing} doing"), ACCENT, 8, true);
        fill_round_rect(img, x + 158, y, 78, 18, 9, [26, 35, 50, 15]);
        text(img, x + 166, y + 2, 70, 14, &format!("{review} review"), INK_SOFT, 8, true);
        if let Some(s) = snap {
            if !s.app_url.is_empty() {
                self.hits.push(Hit {
                    x: x + w - 24,
                    y,
                    w: 24,
                    h: 18,
                    action: Action::OpenUrl(s.app_url.clone()),
                });
            }
        }
        y += 22;
        match snap {
            None => {
                text(img, x, y, w, 14, "暂无进行中的 issue", INK_SOFT, 10, false);
                y += 16;
            }
            Some(s) if s.issues.is_empty() => {
                text(img, x, y, w, 14, "暂无进行中的 issue", INK_SOFT, 10, false);
                y += 16;
            }
            Some(s) => {
                for issue in s.issues.iter().take(4) {
                    text(img, x, y, 36, 14, &issue.st, INK_SOFT, 8, true);
                    text(img, x + 40, y, w - 80, 14, &issue.title, INK, 10, false);
                    text(img, x + w - 40, y, 40, 14, &issue.who, INK_SOFT, 8, false);
                    if !s.app_url.is_empty() && !issue.id.is_empty() {
                        let url = format!(
                            "{}/issues/{}",
                            s.app_url.trim_end_matches('/'),
                            issue.id
                        );
                        self.hits.push(Hit {
                            x,
                            y,
                            w,
                            h: 16,
                            action: Action::OpenUrl(url),
                        });
                    }
                    y += 16;
                }
            }
        }
        let live_s = match snap {
            Some(s) if s.runtime_online => "runtime online",
            Some(_) => "runtime offline",
            None => "runtime …",
        };
        text(img, x + 6, y, w - 12, 12, live_s, INK_SOFT, 8, false);
        y + 16
    }

    fn paint_remind(&mut self, img: &mut RgbaImage, live: &Live, x: i32, y: i32, w: i32) -> i32 {
        text(img, x, y, 40, 14, "待办", INK_SOFT, 8, true);
        text(img, x + w - 48, y, 48, 14, "+ 待办", ACCENT, 10, true);
        self.hits.push(Hit {
            x: x + w - 52,
            y,
            w: 52,
            h: 16,
            action: Action::AddRemind,
        });
        let mut y = y + 18;
        if live.remind.is_empty() {
            text(img, x, y, w, 16, "暂无待办", INK_SOFT, 10, false);
            return y + 18;
        }
        for item in live.remind.iter().take(6) {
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
            text(img, x + 18, y, w - 18, 14, &item.title, color, 10, true);
            text(img, x + 18, y + 14, w - 18, 12, &item.rule_label, [107, 122, 140, 255], 8, false);
            self.hits.push(Hit {
                x,
                y,
                w: 16,
                h: 28,
                action: Action::ToggleRemind(item.id.clone()),
            });
            y += 30;
        }
        y
    }

    fn paint_leetcode(&mut self, img: &mut RgbaImage, live: &Live, x: i32, y: i32, w: i32) -> i32 {
        fill_round_rect(img, x, y, w, 28, 7, CARD);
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
                text(img, x + 6, y + 6, w - 70, 16, &title, INK, 11, true);
                text(img, x + w - 60, y + 6, 54, 16, diff.0, diff.1, 10, true);
                self.hits.push(Hit {
                    x,
                    y,
                    w,
                    h: 28,
                    action: Action::OpenUrl(format!(
                        "https://leetcode.cn/problems/{}/",
                        d.title_slug
                    )),
                });
            }
            None => {
                text(img, x + 6, y + 8, w - 12, 14, "加载中…", INK_SOFT, 9, false);
            }
        }
        y + 28
    }

    fn paint_fence(&mut self, img: &mut RgbaImage, live: &Live, left_w: i32, css_w: i32, css_h: i32) {
        let x0 = left_w + 5;
        let y0 = 4;
        let inner_w = css_w - left_w - 10;
        let mut y = y0;
        if !live.recent.is_empty() {
            let recent_items: Vec<FenceItemDto> = live
                .recent
                .iter()
                .filter_map(|id| {
                    live.fences
                        .iter()
                        .flat_map(|f| f.items.iter())
                        .find(|it| &it.id == id)
                        .cloned()
                })
                .collect();
            if !recent_items.is_empty() {
                y = self.paint_fence_block(img, "最近", &recent_items, 1, false, x0, y, inner_w);
            }
        }
        for fence in &live.fences {
            let rows = fence_rows(&fence.name, fence.rows);
            let visible = if fence.collapsed {
                0
            } else {
                (rows as usize) * 4
            };
            let shown = fence.items.len().min(visible);
            let used_rows = if fence.collapsed || shown == 0 {
                0
            } else {
                ((shown as i32) + 3) / 4
            };
            let box_h = 18 + used_rows * 42 + 4;
            fill_round_rect(img, x0, y, inner_w, box_h, 8, CARD);
            stroke_round_rect(img, x0, y, inner_w, box_h, 8, [26, 35, 50, 36]);
            text(
                img,
                x0 + 4,
                y + 2,
                inner_w - 8,
                14,
                &format!("{}  {}", fence.name, fence.items.len()),
                INK_SOFT,
                8,
                true,
            );
            self.hits.push(Hit {
                x: x0,
                y,
                w: inner_w,
                h: 16,
                action: Action::ToggleFence(fence.name.clone()),
            });
            if !fence.collapsed {
                let col_w = (inner_w - 12) / 4;
                for (i, item) in fence.items.iter().take(visible).enumerate() {
                    let col = (i % 4) as i32;
                    let row = (i / 4) as i32;
                    let ix = x0 + 3 + col * col_w;
                    let iy = y + 16 + row * 42;
                    self.paint_fence_item(img, item, ix, iy, col_w);
                }
            }
            y += box_h + 6;
            if y > css_h - 20 {
                break;
            }
        }
    }

    fn paint_fence_block(
        &mut self,
        img: &mut RgbaImage,
        name: &str,
        items: &[FenceItemDto],
        rows: u32,
        collapsed: bool,
        x0: i32,
        y: i32,
        inner_w: i32,
    ) -> i32 {
        let visible = if collapsed { 0 } else { (rows as usize) * 4 };
        let shown = items.len().min(visible);
        let used_rows = if collapsed || shown == 0 {
            0
        } else {
            ((shown as i32) + 3) / 4
        };
        let box_h = 18 + used_rows * 42 + 4;
        fill_round_rect(img, x0, y, inner_w, box_h, 8, [45, 106, 79, 20]);
        stroke_round_rect(img, x0, y, inner_w, box_h, 8, [45, 106, 79, 51]);
        text(
            img,
            x0 + 4,
            y + 2,
            inner_w - 8,
            14,
            &format!("{name}  {}", items.len()),
            INK_SOFT,
            8,
            true,
        );
        if !collapsed {
            let col_w = (inner_w - 12) / 4;
            for (i, item) in items.iter().take(visible).enumerate() {
                let col = (i % 4) as i32;
                let row = (i / 4) as i32;
                let ix = x0 + 3 + col * col_w;
                let iy = y + 16 + row * 42;
                self.paint_fence_item(img, item, ix, iy, col_w);
            }
        }
        y + box_h + 6
    }

    fn paint_fence_item(&mut self, img: &mut RgbaImage, item: &FenceItemDto, x: i32, y: i32, w: i32) {
        let icon_x = x + (w - 24) / 2;
        if let Some(path) = item.icon.as_ref() {
            if let Some(icon) = self.icon(path) {
                blit(img, &icon, icon_x, y + 2);
            } else {
                fill_round_rect(img, icon_x, y + 2, 24, 24, 6, [26, 35, 50, 25]);
            }
        } else {
            fill_round_rect(img, icon_x, y + 2, 24, 24, 6, [26, 35, 50, 25]);
            let ch = item.label.chars().next().unwrap_or('?').to_string();
            text(img, icon_x, y + 6, 24, 16, &ch, INK, 10, true);
        }
        text(img, x, y + 28, w, 12, &item.label, INK_SOFT, 8, false);
        self.hits.push(Hit {
            x,
            y,
            w,
            h: 42,
            action: Action::Launch {
                path: item.path.clone(),
                id: item.id.clone(),
            },
        });
    }

    pub fn cmdk_commands(&self, live: &Live) -> Vec<(String, Action)> {
        let mut out = Vec::new();
        out.push((
            "添加待办".into(),
            Action::AddRemind,
        ));
        if let Some(g) = live.github.as_ref() {
            if !g.login.is_empty() {
                out.push((
                    format!("打开 GitHub · {}", g.login),
                    Action::OpenUrl(format!("https://github.com/{}", g.login)),
                ));
            }
        }
        out.push((
            "打开 Cursor Usage".into(),
            Action::OpenUrl("https://cursor.com/dashboard?tab=usage".into()),
        ));
        if let Some(m) = live.multica.as_ref() {
            if !m.app_url.is_empty() {
                out.push((
                    "打开 Multica 看板".into(),
                    Action::OpenUrl(m.app_url.clone()),
                ));
            }
        }
        for f in &live.fences {
            for it in &f.items {
                out.push((
                    format!("{} · {}", f.name, it.label),
                    Action::Launch {
                        path: it.path.clone(),
                        id: it.id.clone(),
                    },
                ));
            }
        }
        out
    }

    fn paint_overlay(&mut self, img: &mut RgbaImage, live: &Live, css_w: i32, css_h: i32) {
        match self.overlay.clone() {
            Overlay::None => {}
            Overlay::Cmdk { query, selected } => {
                fill_rect(img, 0, 0, css_w, css_h, [14, 18, 24, 71]);
                let pw = (css_w as f32 * 0.72).min(440.0).round() as i32;
                let px = (css_w - pw) / 2;
                let py = (css_h as f32 * 0.12).round() as i32;
                let cmds = self.cmdk_commands(live);
                let q = query.to_lowercase();
                let filtered: Vec<(usize, &(String, Action))> = cmds
                    .iter()
                    .enumerate()
                    .filter(|(_, (t, _))| q.is_empty() || t.to_lowercase().contains(&q))
                    .collect();
                let shown = filtered.len().min(10);
                let ph = 40 + shown as i32 * 22 + 8;
                fill_round_rect(img, px, py, pw, ph, 10, [248, 250, 252, 235]);
                stroke_round_rect(img, px, py, pw, ph, 10, [26, 35, 50, 41]);
                text_mono(img, px + 12, py + 10, 16, 18, ">", ACCENT, 13, true);
                let shown_q = if query.is_empty() { "命令…" } else { query.as_str() };
                text(img, px + 28, py + 10, pw - 40, 18, shown_q, INK, 13, false);
                for (row, (_, (title, action))) in filtered.iter().take(10).enumerate() {
                    let iy = py + 36 + row as i32 * 22;
                    if row == selected.min(shown.saturating_sub(1)) {
                        fill_round_rect(img, px + 6, iy, pw - 12, 20, 4, [45, 106, 79, 36]);
                    }
                    text(img, px + 14, iy + 2, pw - 28, 16, title, INK, 11, false);
                    self.hits.push(Hit {
                        x: px,
                        y: iy,
                        w: pw,
                        h: 22,
                        action: Action::CmdkRow(row),
                    });
                    let _ = action;
                }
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
                self.hits.push(Hit {
                    x: mx,
                    y: my + 6,
                    w: mw,
                    h: 20,
                    action: Action::Launch {
                        path: path.clone(),
                        id: id.clone(),
                    },
                });
                self.hits.push(Hit {
                    x: mx,
                    y: my + 26,
                    w: mw,
                    h: 20,
                    action: Action::Reveal(path),
                });
            }
        }
    }

    fn icon(&mut self, path: &str) -> Option<RgbaImage> {
        if let Some(img) = self.icons.get(path) {
            return Some(img.clone());
        }
        let Ok(raw) = image::open(path) else {
            return None;
        };
        let resized = imageops::resize(&raw.to_rgba8(), 24, 24, imageops::FilterType::Triangle);
        self.icons.insert(path.to_string(), resized.clone());
        Some(resized)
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
        }
    }

    pub fn open_cmdk(&mut self) {
        self.overlay = Overlay::Cmdk {
            query: String::new(),
            selected: 0,
        };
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
        let q = query.to_lowercase();
        let cmds = self.cmdk_commands(&live);
        let filtered: Vec<Action> = cmds
            .into_iter()
            .filter(|(t, _)| q.is_empty() || t.to_lowercase().contains(&q))
            .map(|(_, a)| a)
            .collect();
        if let Some(action) = filtered.get(row).cloned() {
            self.run(action);
        }
    }

    pub fn overlay_key(&mut self, key: OverlayKey) {
        if matches!(key, OverlayKey::Esc) {
            self.close_overlay();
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
            }
            (Overlay::Cmdk { query, selected }, OverlayKey::Backspace) => {
                query.pop();
                *selected = 0;
            }
            (Overlay::Cmdk { selected, .. }, OverlayKey::Up) => {
                *selected = selected.saturating_sub(1);
            }
            (Overlay::Cmdk { selected, .. }, OverlayKey::Down) => {
                *selected = selected.saturating_add(1);
            }
            (Overlay::RemindAdd { title }, OverlayKey::Char(c)) => title.push(c),
            (Overlay::RemindAdd { title }, OverlayKey::Backspace) => {
                title.pop();
            }
            _ => {}
        }
    }

    pub fn hit_item(&self, px: i32, py: i32) -> Option<(String, String)> {
        for h in self.hits.iter().rev() {
            if px >= h.x && py >= h.y && px < h.x + h.w && py < h.y + h.h {
                if let Action::Launch { path, id } = &h.action {
                    return Some((path.clone(), id.clone()));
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

fn paint_bar_row(img: &mut RgbaImage, x: i32, y: i32, w: i32, title: &str, used: f64) {
    let pct = if used.is_finite() { used.clamp(0.0, 100.0) } else { 0.0 };
    text(img, x, y, w - 70, 12, title, INK, 10, true);
    text(
        img,
        x + w - 64,
        y,
        64,
        12,
        &format!("{}% used", pct.round() as i32),
        INK_SOFT,
        10,
        true,
    );
    fill_round_rect(img, x, y + 14, w, 3, 2, [26, 35, 50, 26]);
    let fw = ((w as f64) * pct / 100.0).round() as i32;
    if fw > 0 {
        fill_round_rect(img, x, y + 14, fw, 3, 2, [107, 140, 174, 255]);
    }
}

fn paint_contrib(img: &mut RgbaImage, x: i32, y: i32, w: i32, snap: &GithubSnapshotDto) {
    let cell = 5i32;
    let gap = 2i32;
    let stride = cell + gap;
    let max_cols = (w / stride).max(1) as usize;
    let start = snap.weeks.len().saturating_sub(max_cols);
    for (wi, week) in snap.weeks.iter().skip(start).enumerate() {
        for (d, lv) in week.iter().take(7).enumerate() {
            let c = CONTRIB[(*lv as usize).min(4)];
            fill_rect(
                img,
                x + (wi as i32) * stride,
                y + (d as i32) * stride,
                cell,
                cell,
                c,
            );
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
    let t = s.trim().trim_start_matches('#');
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
    let screen_w = screen_px().0.max(1);
    let screen_h = screen_px().1.max(1);
    let scaled = imageops::resize(src, screen_w, screen_h, imageops::FilterType::Triangle);
    let cx = x.clamp(0, screen_w as i32 - 1) as u32;
    let cy = y.clamp(0, screen_h as i32 - 1) as u32;
    let cw = (w as u32).min(screen_w.saturating_sub(cx)).max(1);
    let ch = (h as u32).min(screen_h.saturating_sub(cy)).max(1);
    imageops::crop_imm(&scaled, cx, cy, cw, ch).to_image()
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
