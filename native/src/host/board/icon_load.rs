//! Decode fence icons off the UI thread. Never `image::open` in `paint_*`.
#![cfg(windows)]

use super::load_icon_image;
use image::RgbaImage;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};

static READY: OnceLock<Mutex<HashMap<String, Option<RgbaImage>>>> = OnceLock::new();
static PENDING: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
static DRAIN: AtomicBool = AtomicBool::new(false);
static TX: OnceLock<Sender<String>> = OnceLock::new();

fn ready() -> &'static Mutex<HashMap<String, Option<RgbaImage>>> {
    READY.get_or_init(|| Mutex::new(HashMap::new()))
}

fn pending() -> &'static Mutex<HashSet<String>> {
    PENDING.get_or_init(|| Mutex::new(HashSet::new()))
}

fn worker_tx() -> Sender<String> {
    TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<String>();
        let _ = std::thread::Builder::new()
            .name("desk-icons".into())
            .spawn(move || {
                while let Ok(path) = rx.recv() {
                    let img = load_icon_image(&path);
                    if let Ok(mut g) = ready().lock() {
                        g.insert(path.clone(), img);
                    }
                    if let Ok(mut p) = pending().lock() {
                        p.remove(&path);
                    }
                    DRAIN.store(true, Ordering::SeqCst);
                    crate::host::window::request_partial();
                }
            });
        tx
    })
    .clone()
}

pub(crate) fn enqueue(path: &str) {
    if path.is_empty() {
        return;
    }
    {
        let pending_g = pending().lock().ok();
        let ready_g = ready().lock().ok();
        if pending_g.as_ref().is_some_and(|p| p.contains(path)) {
            return;
        }
        if ready_g.as_ref().is_some_and(|r| r.contains_key(path)) {
            return;
        }
    }
    if let Ok(mut p) = pending().lock() {
        p.insert(path.to_string());
    }
    let _ = worker_tx().send(path.to_string());
}

pub(crate) fn drain_into(icons: &mut HashMap<String, Option<RgbaImage>>) {
    let Ok(mut g) = ready().lock() else {
        return;
    };
    for (k, v) in g.drain() {
        icons.insert(k, v);
    }
}

pub(crate) fn take_drain() -> bool {
    DRAIN.swap(false, Ordering::SeqCst)
}
