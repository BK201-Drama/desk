//! Plugin-owned IO. Host ticks call `Plugin::on_data`; this module spawns workers.

#![cfg(windows)]

use crate::domain::qqmusic::QqmusicNowPlaying;
use crate::host::board::Live;
use crate::host::window;
use std::sync::{Arc, Mutex, Once};

fn block_on<T>(fut: impl std::future::Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio")
        .block_on(fut)
}

fn live() -> Option<Arc<Mutex<Live>>> {
    window::with_board(|b| b.live.clone())
}

pub(crate) fn mark_plugin(id: &str) {
    let ok = window::with_board(|b| b.dirty_plugin(id)).unwrap_or(false);
    if ok {
        window::request_partial();
    } else {
        window::request_repaint();
    }
}

pub(crate) fn mark_clock() {
    let next = crate::host::clock::wall_clock_key(chrono::Local::now());
    let skip = window::with_board(|b| {
        let mut g = b.live.lock().ok()?;
        if crate::host::clock::clock_unchanged(g.last_clock_key.as_deref(), &next) {
            return Some(true);
        }
        g.last_clock_key = Some(next.clone());
        Some(false)
    })
    .flatten()
    .unwrap_or(false);
    if skip {
        return;
    }
    let ok = window::with_board(|b| b.dirty_clock()).unwrap_or(false);
    if ok {
        window::request_partial();
    } else {
        window::request_repaint();
    }
}

pub(crate) fn music_unchanged(prev: Option<&QqmusicNowPlaying>, next: &QqmusicNowPlaying) -> bool {
    prev.is_some_and(|p| p == next)
}

/// Fence watch, remind ticker, icon prefetch. Not a data-lane tick.
pub fn kick_host_watchers() {
    let Some(live) = live() else {
        return;
    };
    spawn_icons(live.clone());
    kick_fence_watch(live.clone());
    let live_remind = live;
    crate::domain::remind::start_scheduler(move || {
        if let Ok(items) = crate::domain::remind::remind_list() {
            if let Ok(mut g) = live_remind.lock() {
                g.remind = items;
            }
            mark_plugin("remind");
        }
    });
}

pub fn kick_github() {
    if let Some(live) = live() {
        kick_github_on(live);
    }
}

pub fn kick_github_on(live: Arc<Mutex<Live>>) {
    spawn_github(live);
}

pub fn kick_token() {
    if let Some(live) = live() {
        spawn_cursor(live);
    }
}

pub fn kick_multica() {
    if let Some(live) = live() {
        spawn_multica(live);
    }
}

pub fn kick_leetcode() {
    if let Some(live) = live() {
        spawn_leetcode(live);
    }
}

pub fn kick_remind() {
    if let Some(live) = live() {
        spawn_remind(live);
    }
}

pub fn kick_fences() {
    if let Some(live) = live() {
        spawn_fences(live);
    }
}

pub(crate) use crate::domain::qqmusic::MusicControl;

static MUSIC_SINK: Once = Once::new();

/// Starts the event-driven SMTC listener on first call (and registers the one
/// snapshot sink). Further ticks are lifecycle no-ops, not metadata polls.
pub fn kick_music() {
    if let Some(live) = live() {
        MUSIC_SINK.call_once(move || {
            crate::domain::qqmusic::set_snapshot_sink(move |np| apply_music_snapshot(&live, np));
        });
    }
    if MUSIC_SINK.is_completed() {
        crate::domain::qqmusic::music_watch();
    }
}

/// Non-blocking: queues the transport command on the SMTC worker thread.
pub(crate) fn control_music(cmd: MusicControl) {
    let _ = crate::domain::qqmusic::control_music(cmd);
}

pub fn kick_sys() {
    if let Some(live) = live() {
        spawn_sys(live);
    }
}

fn kick_fence_watch(live: Arc<Mutex<Live>>) {
    let live_cb = live.clone();
    if let Err(e) = crate::domain::fence::watch::start(move |f| {
        if let Ok(mut g) = live_cb.lock() {
            g.fences = f;
        }
        window::request_repaint();
    }) {
        eprintln!("desk: fence watch: {e}");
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
                if fp == last {
                    continue;
                }
                last = fp;
                if let Ok(mut g) = live.lock() {
                    g.fences = f;
                }
                window::request_repaint();
            }
        });
    }
}

fn spawn_github(live: Arc<Mutex<Live>>) {
    std::thread::spawn(move || {
        if let Ok(snap) = block_on(crate::domain::github::github_snapshot()) {
            if !snap.avatar_url.is_empty() {
                crate::host::board::fetch_avatar(&snap.avatar_url);
            }
            let skip = live
                .lock()
                .ok()
                .and_then(|g| g.github.clone())
                .is_some_and(|old| old == snap);
            if skip {
                return;
            }
            if let Ok(mut g) = live.lock() {
                g.github = Some(snap);
                g.avatar = crate::host::board::load_avatar().map(std::sync::Arc::new);
            }
            mark_plugin("github");
        }
    });
}

fn spawn_cursor(live: Arc<Mutex<Live>>) {
    std::thread::spawn(move || {
        if let Ok(u) = block_on(crate::domain::cursor::cursor_usage()) {
            if let Ok(mut g) = live.lock() {
                g.cursor = Some(u);
            }
            mark_plugin("token-capsule");
        }
    });
}

fn spawn_multica(live: Arc<Mutex<Live>>) {
    std::thread::spawn(move || {
        if let Ok(s) = block_on(crate::domain::multica::multica_snapshot()) {
            if let Ok(mut g) = live.lock() {
                g.multica = Some(s);
            }
            mark_plugin("multica");
        }
    });
}

fn spawn_leetcode(live: Arc<Mutex<Live>>) {
    std::thread::spawn(move || {
        if let Ok(d) = block_on(crate::domain::leetcode::leetcode_daily()) {
            if let Ok(mut g) = live.lock() {
                g.leetcode = Some(d);
            }
            mark_plugin("leetcode-daily");
        }
    });
}

fn spawn_remind(live: Arc<Mutex<Live>>) {
    std::thread::spawn(move || {
        if let Ok(items) = crate::domain::remind::remind_list() {
            if let Ok(mut g) = live.lock() {
                g.remind = items;
            }
            mark_plugin("remind");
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

/// Runs on the SMTC worker thread via the snapshot sink.
fn apply_music_snapshot(live: &Arc<Mutex<Live>>, np: QqmusicNowPlaying) {
    let skip = live
        .lock()
        .ok()
        .and_then(|g| g.music.clone())
        .is_some_and(|old| music_unchanged(Some(&old), &np));
    if skip {
        return;
    }
    let art = np
        .artwork_path
        .as_ref()
        .and_then(|p| image::open(p).ok())
        .map(|im| {
            let px = (44.0 * crate::ux_css::zoom()).round().max(44.0) as u32;
            image::imageops::resize(
                &im.to_rgba8(),
                px,
                px,
                image::imageops::FilterType::Triangle,
            )
        });
    if let Ok(mut g) = live.lock() {
        g.music = Some(np);
        g.music_art = art.map(std::sync::Arc::new);
    }
    mark_plugin("qq-music");
}

fn spawn_sys(live: Arc<Mutex<Live>>) {
    std::thread::spawn(move || {
        let snap = crate::domain::sys_res::sys_res_snapshot_now();
        let skip = live.lock().ok().is_some_and(|g| {
            crate::domain::sys_res::sys_unchanged(
                g.sys.as_ref(),
                &snap,
                &g.net_down,
                &g.net_up,
            )
        });
        if skip {
            return;
        }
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
        mark_plugin("sys-res");
    });
}

fn spawn_icons(live: Arc<Mutex<Live>>) {
    std::thread::spawn(move || {
        crate::domain::fence::prefetch_icons();
        if let Ok(f) = crate::domain::fence::collect_fences() {
            for fence in &f {
                for item in &fence.items {
                    if let Some(path) = item.icon.as_deref() {
                        crate::host::board::icon_load::enqueue(path);
                    }
                }
            }
            if let Ok(mut g) = live.lock() {
                g.fences = f;
            }
            mark_plugin("fence");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn np(title: &str) -> QqmusicNowPlaying {
        QqmusicNowPlaying {
            active: true,
            app_id: "x".into(),
            title: title.into(),
            artist: "a".into(),
            album: "b".into(),
            status: "paused".into(),
            artwork_path: None,
            can_play_pause: true,
            can_next: true,
            can_prev: true,
            installed: true,
            install_path: None,
            hint: String::new(),
        }
    }

    #[test]
    fn music_equal_snapshot_skips_dirty() {
        let a = np("song");
        let b = np("song");
        assert!(music_unchanged(Some(&a), &b));
        assert!(!music_unchanged(Some(&a), &np("other")));
        assert!(!music_unchanged(None, &b));
    }
}
