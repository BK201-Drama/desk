//! Authoritative `state.json`. Domain must not import this module.

mod cache;
pub mod layout;
mod migrate;
pub mod refresh;

pub use cache::Cache;
pub use migrate::from_legacy;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use refresh::{default_clock_ms, default_data_ms, default_zorder_ms, FLUSH_DEBOUNCE_MS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    Day,
    Night,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prefs {
    pub theme: Theme,
    pub tint: bool,
    pub autostart: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            theme: Theme::Day,
            tint: false,
            autostart: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Refresh {
    pub clock_ms: u64,
    pub zorder_ms: u64,
    pub data: BTreeMap<String, u64>,
}

impl Default for Refresh {
    fn default() -> Self {
        Self {
            clock_ms: default_clock_ms(),
            zorder_ms: default_zorder_ms(),
            data: default_data_ms(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutScheme {
    pub id: String,
    pub name: String,
    pub disabled: Vec<String>,
    #[serde(default)]
    pub order: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    pub active_preset: String,
    pub active_scheme_id: Option<String>,
    pub disabled: Vec<String>,
    pub order: Vec<String>,
    pub schemes: Vec<LayoutScheme>,
}

pub fn coder_disabled() -> Vec<String> {
    vec![
        "clock".into(),
        "hello".into(),
        "ops-hud".into(),
        "event-tape".into(),
        "qq-music".into(),
        "stock".into(),
        "sys-res".into(),
        "weather-brief".into(),
        "desk-tidy".into(),
    ]
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            active_preset: "coder".into(),
            active_scheme_id: None,
            disabled: coder_disabled(),
            order: Vec::new(),
            schemes: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Secrets {
    pub github_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ReminderItem {
    pub id: String,
    pub title: String,
    pub rule: String,
    #[serde(alias = "rule_label")]
    pub rule_label: String,
    pub done: bool,
    #[serde(alias = "created_at")]
    pub created_at: u64,
    #[serde(default, alias = "next_fire_at")]
    pub next_fire_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Reminders {
    pub items: Vec<ReminderItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Recent {
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub schema_version: u32,
    pub prefs: Prefs,
    pub refresh: Refresh,
    pub layout: Layout,
    pub secrets: Secrets,
    pub reminders: Reminders,
    pub recent: Recent,
    #[serde(default)]
    pub plugin: BTreeMap<String, Value>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            schema_version: 1,
            prefs: Prefs::default(),
            refresh: Refresh::default(),
            layout: Layout::default(),
            secrets: Secrets::default(),
            reminders: Reminders::default(),
            recent: Recent::default(),
            plugin: BTreeMap::new(),
        }
    }
}

pub struct StoreHandle<'a> {
    pub(crate) store: &'a mut Store,
}

impl StoreHandle<'_> {
    pub fn get(&self) -> &State {
        self.store.get()
    }

    pub fn patch<F: FnOnce(&mut State)>(&mut self, f: F) {
        self.store.patch(f);
    }
}

pub struct Store {
    dir: PathBuf,
    state: State,
    dirty_at: Option<Instant>,
}

impl Store {
    pub fn open(dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let path = dir.join("state.json");
        let state = if path.exists() {
            let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
            serde_json::from_str(&text).map_err(|e| e.to_string())?
        } else {
            State::default()
        };
        Ok(Self {
            dir: dir.to_path_buf(),
            state,
            dirty_at: None,
        })
    }

    pub fn get(&self) -> &State {
        &self.state
    }

    pub fn patch<F: FnOnce(&mut State)>(&mut self, f: F) {
        f(&mut self.state);
        if self.dirty_at.is_none() {
            self.dirty_at = Some(Instant::now());
        }
    }

    pub fn flush_if_due(&mut self, now: Instant) -> Result<(), String> {
        let Some(dirty_at) = self.dirty_at else {
            return Ok(());
        };
        let elapsed = now.saturating_duration_since(dirty_at);
        if elapsed < Duration::from_millis(FLUSH_DEBOUNCE_MS) {
            return Ok(());
        }
        self.flush()
    }

    pub fn flush(&mut self) -> Result<(), String> {
        let path = self.dir.join("state.json");
        let text = serde_json::to_string_pretty(&self.state).map_err(|e| e.to_string())?;
        fs::write(&path, text).map_err(|e| e.to_string())?;
        self.dirty_at = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn now_plus_ms(ms: u64) -> Instant {
        Instant::now() + Duration::from_millis(ms)
    }

    #[test]
    fn patch_does_not_write_until_debounce() {
        let dir = tempdir().unwrap();
        let mut store = Store::open(dir.path()).unwrap();
        store.patch(|s| s.prefs.theme = Theme::Night);
        let path = dir.path().join("state.json");
        assert!(
            !path.exists(),
            "patch must not write until the 300ms debounce flush"
        );
        store.flush_if_due(Instant::now()).unwrap();
        assert!(
            !path.exists(),
            "flush_if_due before 300ms must still skip the write"
        );
        store.flush_if_due(now_plus_ms(300)).unwrap();
        let loaded = Store::open(dir.path()).unwrap();
        assert_eq!(loaded.get().prefs.theme, Theme::Night);
    }

    #[test]
    fn state_json_uses_spec_field_names() {
        let dir = tempdir().unwrap();
        let mut store = Store::open(dir.path()).unwrap();
        store.patch(|s| s.prefs.tint = true);
        store.flush().unwrap();
        let text = fs::read_to_string(dir.path().join("state.json")).unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["schemaVersion"], 1);
        assert_eq!(v["prefs"]["theme"], "day");
        assert_eq!(v["refresh"]["clockMs"], 3000);
        assert!(v["layout"]["activePreset"].is_string());
    }
}
