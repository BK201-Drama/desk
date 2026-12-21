//! Background data pulls. Each plugin has its own thread; they do not wait on each other.

#![cfg(windows)]

use super::board::Live;
use super::tick::Tick;
use super::window;
use std::sync::{Arc, Mutex};

fn block_on<T>(fut: impl std::future::Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio")
        .block_on(fut)
}

pub fn kick_boot_fetches(live: Arc<Mutex<Live>>) {
    spawn_github(live.clone());
    spawn_cursor(live.clone());
    spawn_multica(live.clone());
    spawn_leetcode(live.clone());
    spawn_icons(live.clone());
    spawn_music(live.clone());
    spawn_sys(live.clone());
    kick_fence_watch(live);
}

pub fn on_tick(tick: &Tick, live: Arc<Mutex<Live>>) {
    match tick {
        Tick::Clock(_) => window::request_repaint(),
        Tick::Data(id) => match id.as_str() {
            "github" => spawn_github(live),
            "token-capsule" => spawn_cursor(live),
            "multica" => spawn_multica(live),
            "leetcode-daily" => spawn_leetcode(live),
            "remind" => spawn_remind(live),
            "fence" => spawn_fences(live),
            "qq-music" => spawn_music(live),
            "sys-res" => spawn_sys(live),
            _ => {}
        },
        Tick::ZOrder => {}
    }
}

pub fn kick_fence_watch(live: Arc<Mutex<Live>>) {
    std::thread::spawn(move || {
        let mut last = String::new();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(1500));
            let Ok(f) = crate::domain::fence::collect_fences() else {
                continue;
            };
            let fp: String = f
                .iter()
                .flat_map(|x| {
                    std::iter::once(x.name.clone()).chain(x.items.iter().map(|i| i.id.clone()))
                })
                .collect();
            if fp != last {
                last = fp;
                if let Ok(mut g) = live.lock() {
                    g.fences = f;
                }
                window::request_repaint();
            }
        }
    });
}

fn spawn_github(live: Arc<Mutex<Live>>) {
    std::thread::spawn(move || {
        if let Ok(snap) = block_on(crate::domain::github::github_snapshot()) {
            if !snap.avatar_url.is_empty() {
                crate::host::board::fetch_avatar(&snap.avatar_url);
            }
            if let Ok(mut g) = live.lock() {
                g.github = Some(snap);
                g.avatar = crate::host::board::load_avatar().map(std::sync::Arc::new);
            }
            window::request_repaint();
        }
    });
}

fn spawn_cursor(live: Arc<Mutex<Live>>) {
    std::thread::spawn(move || {
        if let Ok(u) = block_on(crate::domain::cursor::cursor_usage()) {
            if let Ok(mut g) = live.lock() {
                g.cursor = Some(u);
            }
            window::request_repaint();
        }
    });
}

fn spawn_multica(live: Arc<Mutex<Live>>) {
    std::thread::spawn(move || {
        if let Ok(s) = block_on(crate::domain::multica::multica_snapshot()) {
            if let Ok(mut g) = live.lock() {
                g.multica = Some(s);
            }
            window::request_repaint();
        }
    });
}

fn spawn_leetcode(live: Arc<Mutex<Live>>) {
    std::thread::spawn(move || {
        if let Ok(d) = block_on(crate::domain::leetcode::leetcode_daily()) {
            if let Ok(mut g) = live.lock() {
                g.leetcode = Some(d);
            }
            window::request_repaint();
        }
    });
}

fn spawn_remind(live: Arc<Mutex<Live>>) {
    std::thread::spawn(move || {
        if let Ok(items) = crate::domain::remind::remind_list() {
            if let Ok(mut g) = live.lock() {
                g.remind = items;
            }
            window::request_repaint();
        }
    });
}

fn spawn_fences(live: Arc<Mutex<Live>>) {
    std::thread::spawn(move || {
        if let Ok(f) = crate::domain::fence::collect_fences() {
            if let Ok(mut g) = live.lock() {
                g.fences = f;
            }
            window::request_repaint();
        }
    });
}

fn spawn_music(live: Arc<Mutex<Live>>) {
    std::thread::spawn(move || {
        let np = block_on(crate::domain::qqmusic::qqmusic_now_playing());
        let art = np
            .artwork_path
            .as_ref()
            .and_then(|p| image::open(p).ok())
            .map(|im| {
                let px = (44.0 * crate::ux_css::zoom()).round().max(44.0) as u32;
                image::imageops::resize(&im.to_rgba8(), px, px, image::imageops::FilterType::Triangle)
            });
        if let Ok(mut g) = live.lock() {
            g.music = Some(np);
            g.music_art = art.map(std::sync::Arc::new);
        }
        window::request_repaint();
    });
}

fn spawn_sys(live: Arc<Mutex<Live>>) {
    std::thread::spawn(move || {
        let snap = crate::domain::sys_res::sys_res_snapshot_now();
        if let Ok(mut g) = live.lock() {
            g.net_down.push(snap.net_down_bps);
            g.net_up.push(snap.net_up_bps);
            if g.net_down.len() > 28 {
                g.net_down.remove(0);
            }
            if g.net_up.len() > 28 {
                g.net_up.remove(0);
            }
            g.sys = Some(snap);
        }
        window::request_repaint();
    });
}

fn spawn_icons(live: Arc<Mutex<Live>>) {
    std::thread::spawn(move || {
        crate::domain::fence::prefetch_icons();
        if let Ok(f) = crate::domain::fence::collect_fences() {
            if let Ok(mut g) = live.lock() {
                g.fences = f;
            }
            window::request_repaint();
        }
    });
}
