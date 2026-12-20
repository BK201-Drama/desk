use crate::host::clock::Clock;
use crate::store::{Cache, Store, StoreHandle};
use serde_json::Value;

pub mod catalog;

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
}

pub fn enabled(id: &str, disabled: &[String]) -> bool {
    id == "cmdk" || !disabled.iter().any(|d| d == id)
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
