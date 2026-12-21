//! One-shot legacy → State. Production directory is T12 only; tests use temp dirs.

use super::{Layout, LayoutScheme, Recent, ReminderItem, Reminders, Secrets, State};
use serde::Deserialize;
use serde_json::Value;
use std::fs;
use std::path::Path;

#[derive(Debug, Deserialize, Default)]
struct LegacyPlugins {
    #[serde(default = "default_preset", alias = "activePreset")]
    active_preset: String,
    #[serde(default, alias = "activeSchemeId")]
    active_scheme_id: Option<String>,
    #[serde(default = "default_disabled")]
    disabled: Vec<String>,
    #[serde(default)]
    order: Vec<String>,
    #[serde(default)]
    schemes: Vec<LayoutScheme>,
}

fn default_preset() -> String {
    "coder".into()
}

fn default_disabled() -> Vec<String> {
    crate::store::coder_disabled()
}

#[derive(Debug, Deserialize, Default)]
struct LegacyGithub {
    token: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct LegacyReminders {
    #[serde(default)]
    items: Vec<ReminderItem>,
}

#[derive(Debug, Deserialize, Default)]
struct LegacyRecent {
    #[serde(default)]
    ids: Vec<String>,
}

/// Build State from a legacy `%LOCALAPPDATA%/desk` tree. Does not write `state.json`.
pub fn from_legacy(dir: &Path) -> Result<State, String> {
    let mut state = State::default();

    if let Some(cfg) = read_json::<LegacyPlugins>(dir, "plugins.json")? {
        state.layout = Layout {
            active_preset: cfg.active_preset,
            active_scheme_id: cfg.active_scheme_id,
            disabled: cfg.disabled,
            order: cfg.order,
            schemes: cfg.schemes,
        };
    }

    if let Some(gh) = read_json::<LegacyGithub>(dir, "github.json")? {
        state.secrets = Secrets {
            github_token: gh.token,
        };
    }

    if let Some(r) = read_json::<LegacyReminders>(dir, "reminders.json")? {
        state.reminders = Reminders { items: r.items };
    }

    if let Some(r) = read_json::<LegacyRecent>(dir, "recent-launches.json")? {
        state.recent = Recent { ids: r.ids };
    }

    if dir.join("autostart-off").exists() {
        state.prefs.autostart = false;
    } else {
        state.prefs.autostart = true;
    }

    let plugin_root = dir.join("plugin-data");
    if plugin_root.is_dir() {
        for ent in fs::read_dir(&plugin_root).map_err(|e| e.to_string())? {
            let ent = ent.map_err(|e| e.to_string())?;
            if !ent.path().is_dir() {
                continue;
            }
            let id = ent.file_name().to_string_lossy().to_string();
            let mut obj = serde_json::Map::new();
            for f in fs::read_dir(ent.path()).map_err(|e| e.to_string())? {
                let f = f.map_err(|e| e.to_string())?;
                let p = f.path();
                if p.extension().and_then(|x| x.to_str()) != Some("json") {
                    continue;
                }
                let stem = p
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                let text = fs::read_to_string(&p).map_err(|e| e.to_string())?;
                let v: Value = serde_json::from_str(&text).unwrap_or(Value::String(text));
                obj.insert(stem, v);
            }
            if !obj.is_empty() {
                state.plugin.insert(id, Value::Object(obj));
            }
        }
    }

    Ok(state)
}

fn read_json<T: for<'de> Deserialize<'de>>(dir: &Path, name: &str) -> Result<Option<T>, String> {
    let p = dir.join(name);
    if !p.exists() {
        return Ok(None);
    }
    let text = fs::read_to_string(&p).map_err(|e| e.to_string())?;
    Ok(Some(
        serde_json::from_str(&text).map_err(|e| e.to_string())?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn migrate_from_legacy_dir() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fs::write(
            root.join("plugins.json"),
            r#"{
                "active_preset": "minimal",
                "active_scheme_id": null,
                "disabled": ["github"],
                "order": ["fence"],
                "schemes": []
            }"#,
        )
        .unwrap();
        fs::write(root.join("github.json"), r#"{"token":"ghp_test"}"#).unwrap();
        fs::write(
            root.join("reminders.json"),
            r#"{"items":[{"id":"r1","title":"pay rent","rule":"1m","rule_label":"每 1 月","done":false,"created_at":1,"next_fire_at":2}]}"#,
        )
        .unwrap();
        fs::write(
            root.join("recent-launches.json"),
            r#"{"ids":["user:Foo.lnk"]}"#,
        )
        .unwrap();
        fs::write(root.join("autostart-off"), b"").unwrap();

        let state = from_legacy(root).unwrap();
        assert_eq!(state.layout.active_preset, "minimal");
        assert_eq!(state.layout.disabled, vec!["github"]);
        assert_eq!(state.layout.order, vec!["fence"]);
        assert_eq!(state.secrets.github_token.as_deref(), Some("ghp_test"));
        assert_eq!(state.reminders.items.len(), 1);
        assert_eq!(state.reminders.items[0].title, "pay rent");
        assert_eq!(state.recent.ids, vec!["user:Foo.lnk"]);
        assert!(!state.prefs.autostart);
        assert!(
            !root.join("state.json").exists(),
            "from_legacy must not write"
        );
    }
}
