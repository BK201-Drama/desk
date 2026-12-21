use crate::host::clock::Clock;
use crate::store::{Cache, Store, StoreHandle};
use serde_json::Value;

pub mod cards;
pub mod catalog;
pub mod cmdk;
pub mod contract;
#[cfg(windows)]
pub mod fetch;
pub mod settings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Left,
    Right,
    Overlay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardMode {
    None,
    Text,
    Ime,
}

#[cfg(windows)]
pub use crate::host::d2d::Frame;
#[cfg(not(windows))]
pub struct Frame;

pub trait Surface {
    fn mark_dirty(&mut self, id: &str);
    fn set_keyboard(&mut self, mode: KeyboardMode);
}

pub trait Bus {
    fn emit(&self, ty: &str, source: &str, detail: Value);
}

pub trait Notify {
    fn toast(&self, title: &str, body: &str);
}

pub trait Tray {
    fn set_autostart(&self, on: bool) -> Result<(), String>;
    fn autostart(&self) -> bool;
}

pub struct Caps<'a> {
    pub clock: &'a dyn Clock,
    pub store: StoreHandle<'a>,
    pub surface: &'a mut dyn Surface,
    pub bus: &'a dyn Bus,
    pub notify: &'a dyn Notify,
    pub tray: &'a dyn Tray,
    pub cache: &'a mut Cache,
    pub editing: bool,
}

pub struct Command {
    pub id: &'static str,
    pub title: &'static str,
    pub hint: Option<&'static str>,
    pub group: Option<&'static str>,
}

pub struct Input;

pub trait Plugin: Send {
    fn id(&self) -> &'static str;
    fn slot(&self) -> Slot;
    fn wants_clock(&self) -> bool {
        false
    }
    fn commands(&self) -> &'static [Command] {
        &[]
    }
    fn on_clock(&mut self, _caps: Caps<'_>) {}
    fn on_data(&mut self, _caps: Caps<'_>) {}
    fn on_event(&mut self, _caps: Caps<'_>, _ty: &str, _detail: &Value) {}
    fn paint(&self, _frame: &mut Frame, _caps: Caps<'_>) {}
    fn hit(&mut self, _caps: Caps<'_>, _ev: Input) -> bool {
        false
    }

    /// Draw this plugin's subtree and register hits. Host only supplies slot geometry.
    /// Default: occupy no space / paint nothing.
    #[cfg(windows)]
    fn paint_tree(
        &self,
        ctx: &mut crate::host::board::PaintCtx<'_>,
        geom: crate::host::board::SlotGeom,
    ) -> f32 {
        let _ = (ctx, geom);
        geom.y
    }
}

pub fn enabled(id: &str, disabled: &[String]) -> bool {
    id == "cmdk" || !disabled.iter().any(|d| d == id)
}

/// Same order as live `ALL_KNOWN_PLUGINS` in `schemeLogic.ts`.
pub const ALL_KNOWN: &[&str] = &[
    "github",
    "token-capsule",
    "multica",
    "remind",
    "leetcode-daily",
    "stock",
    "fence",
    "qq-music",
    "clock",
    "sys-res",
    "weather-brief",
    "desk-tidy",
    "ops-hud",
    "event-tape",
    "hello",
];

/// `idsFromSnapshot`: honor `order`, then append remaining known plugins.
pub fn ids_from_snapshot(disabled: &[String], order: &[String]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for id in order {
        if id == "cmdk" || disabled.iter().any(|d| d == id) || !seen.insert(id.clone()) {
            continue;
        }
        out.push(id.clone());
    }
    for id in ALL_KNOWN {
        if disabled.iter().any(|d| d == *id) || !seen.insert((*id).into()) {
            continue;
        }
        out.push((*id).into());
    }
    out
}

pub fn is_left_slot(id: &str) -> bool {
    matches!(
        id,
        "github"
            | "token-capsule"
            | "multica"
            | "remind"
            | "leetcode-daily"
            | "stock"
            | "qq-music"
            | "clock"
            | "sys-res"
            | "weather-brief"
            | "desk-tidy"
            | "hello"
    )
}

/// Test/host helper so `on_data` can patch without a Frame (compile-time Caps shape).
pub fn with_caps<R>(
    clock: &dyn Clock,
    store: &mut Store,
    surface: &mut dyn Surface,
    bus: &dyn Bus,
    notify: &dyn Notify,
    tray: &dyn Tray,
    cache: &mut Cache,
    f: impl FnOnce(Caps<'_>) -> R,
) -> R {
    f(Caps {
        clock,
        store: StoreHandle { store },
        surface,
        bus,
        notify,
        tray,
        cache,
        editing: false,
    })
}
