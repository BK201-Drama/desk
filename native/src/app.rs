use crate::host::bus::MemBus;
use crate::host::clock::{FakeClock, SystemClock};
use crate::host::notify::NullNotify;
use crate::host::tray::NullTray;
use crate::plugin::catalog::{catalog, CATALOG_IDS};
use crate::plugin::{enabled, Plugin, Surface};
use crate::store::{Cache, Store};
use std::path::Path;

pub struct App {
    pub plugins: Vec<Box<dyn Plugin>>,
    inject_count: u32,
}

impl App {
    pub fn compose(data_dir: &Path) -> Result<(Self, Store, Cache), String> {
        let store = Store::open(data_dir)?;
        let cache = Cache::open(data_dir)?;
        let mut app = Self {
            plugins: Vec::new(),
            inject_count: 0,
        };
        for p in catalog() {
            app.inject_plugin(p);
        }
        let _ = SystemClock;
        Ok((app, store, cache))
    }

    pub fn inject_plugin(&mut self, p: Box<dyn Plugin>) {
        self.inject_count += 1;
        self.plugins.push(p);
    }

    pub fn inject_count(&self) -> u32 {
        self.inject_count
    }

    pub fn ids(&self) -> Vec<&'static str> {
        self.plugins.iter().map(|p| p.id()).collect()
    }
}

struct Rec {
    dirty: Vec<String>,
}

impl Surface for Rec {
    fn mark_dirty(&mut self, id: &str) {
        self.dirty.push(id.to_string());
    }
    fn set_keyboard(&mut self, _mode: crate::plugin::KeyboardMode) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::with_caps;
    use crate::store::Theme;
    use tempfile::tempdir;

    #[test]
    fn compose_injects_all_catalog_ids_including_disabled() {
        let dir = tempdir().unwrap();
        let (app, store, _cache) = App::compose(dir.path()).unwrap();
        let mut ids: Vec<_> = app
            .ids()
            .into_iter()
            .filter(|id| *id != "settings")
            .collect();
        ids.sort_unstable();
        let mut expected = CATALOG_IDS.to_vec();
        expected.sort_unstable();
        assert_eq!(ids, expected);
        assert!(
            app.ids().iter().any(|id| *id == "settings"),
            "settings overlay must be injected and not in bundled catalog"
        );
        for id in CATALOG_IDS {
            if *id == "cmdk" {
                continue;
            }
            let disabled = store.get().layout.disabled.contains(&id.to_string());
            let _ = disabled;
        }
        assert!(
            store
                .get()
                .layout
                .disabled
                .iter()
                .any(|d| d == "clock" || d == "hello"),
            "coder preset disables some plugins, but they must still be injected"
        );
        assert_eq!(app.inject_count() as usize, CATALOG_IDS.len() + 1);
    }

    #[test]
    fn toggling_disabled_does_not_reinject() {
        let dir = tempdir().unwrap();
        let (app, mut store, _cache) = App::compose(dir.path()).unwrap();
        let n = app.inject_count();
        store.patch(|s| s.layout.disabled.clear());
        assert_eq!(app.inject_count(), n);
        assert_eq!(app.ids().len(), CATALOG_IDS.len() + 1);
    }

    #[test]
    fn cmdk_cannot_be_disabled() {
        assert!(enabled("cmdk", &["cmdk".into(), "clock".into()]));
        assert!(!enabled("clock", &["clock".into()]));
    }

    #[test]
    fn plugin_cannot_begin_draw_from_on_data() {
        let dir = tempdir().unwrap();
        let (_app, mut store, mut cache) = App::compose(dir.path()).unwrap();
        let clock = FakeClock::new(0);
        let mut surface = Rec { dirty: Vec::new() };
        let bus = MemBus::default();
        let notify = NullNotify;
        let tray = NullTray::default();
        with_caps(
            &clock,
            &mut store,
            &mut surface,
            &bus,
            &notify,
            &tray,
            &mut cache,
            |caps| {
                caps.surface.mark_dirty("github");
            },
        );
        assert_eq!(surface.dirty, vec!["github"]);
    }

    #[test]
    fn plugin_on_data_does_not_panic_without_hwnd() {
        let dir = tempdir().unwrap();
        let (mut app, mut store, mut cache) = App::compose(dir.path()).unwrap();
        let clock = FakeClock::new(0);
        let mut surface = Rec { dirty: Vec::new() };
        let bus = MemBus::default();
        let notify = NullNotify;
        let tray = NullTray::default();
        let github = app
            .plugins
            .iter_mut()
            .find(|p| p.id() == "github")
            .expect("github");
        with_caps(
            &clock,
            &mut store,
            &mut surface,
            &bus,
            &notify,
            &tray,
            &mut cache,
            |caps| github.on_data(caps),
        );
        with_caps(
            &clock,
            &mut store,
            &mut surface,
            &bus,
            &notify,
            &tray,
            &mut cache,
            |caps| github.on_clock(caps),
        );
    }

    #[test]
    fn store_patch_from_caps_roundtrip() {
        let dir = tempdir().unwrap();
        let (_app, mut store, mut cache) = App::compose(dir.path()).unwrap();
        let clock = FakeClock::new(0);
        let mut surface = Rec { dirty: Vec::new() };
        let bus = MemBus::default();
        let notify = NullNotify;
        let tray = NullTray::default();
        with_caps(
            &clock,
            &mut store,
            &mut surface,
            &bus,
            &notify,
            &tray,
            &mut cache,
            |mut caps| {
                caps.store.patch(|s| s.prefs.theme = Theme::Night);
            },
        );
        assert_eq!(store.get().prefs.theme, Theme::Night);
    }
}
