//! Machine-readable UX contract. Source of truth for catalog / settings / order.
//! Live desk.exe + Settings Hub + spec §5. Not a pixel gold.

use serde::Deserialize;

pub const UX_CONTRACT_JSON: &str = include_str!("../../ux-contract.json");

#[derive(Debug, Deserialize)]
pub struct Contract {
    pub catalog: Vec<CatalogEntry>,
    pub paint_order: Vec<String>,
    pub overlays: Vec<String>,
    pub hotkeys: Vec<Hotkey>,
    pub settings: SettingsContract,
}

#[derive(Debug, Deserialize)]
pub struct CatalogEntry {
    pub id: String,
    pub slot: String,
    #[serde(default)]
    pub wants_clock: bool,
    #[serde(default)]
    pub disable: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct Hotkey {
    pub id: String,
    pub keys: Vec<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct SettingsField {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub label: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct SettingsNav {
    #[serde(rename = "pluginId")]
    pub plugin_id: String,
    pub title: String,
    pub fields: Vec<SettingsField>,
}

#[derive(Debug, Deserialize)]
pub struct SettingsContract {
    pub title: String,
    pub close: String,
    pub escape: bool,
    pub entry: Vec<String>,
    pub in_disabled_list: bool,
    pub host_prefs: Vec<String>,
    pub nav: Vec<SettingsNav>,
}

pub fn load() -> Contract {
    serde_json::from_str(UX_CONTRACT_JSON).expect("ux-contract.json")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::catalog::{catalog, CATALOG_IDS};
    use crate::plugin::{ids_from_snapshot, ALL_KNOWN};
    use crate::store::coder_disabled;

    #[test]
    fn contract_parses() {
        let c = load();
        assert!(!c.catalog.is_empty());
        assert_eq!(c.settings.title, "设置");
        assert_eq!(c.settings.close, "关闭");
        assert!(c.settings.escape);
        assert!(!c.settings.in_disabled_list);
    }

    #[test]
    fn catalog_ids_match_contract() {
        let c = load();
        let mut from_json: Vec<&str> = c.catalog.iter().map(|e| e.id.as_str()).collect();
        from_json.sort_unstable();
        let mut from_code = CATALOG_IDS.to_vec();
        from_code.sort_unstable();
        assert_eq!(from_json, from_code);
    }

    #[test]
    fn catalog_inject_covers_contract() {
        let c = load();
        let injected: Vec<&'static str> = catalog().into_iter().map(|p| p.id()).collect();
        for e in &c.catalog {
            assert!(
                injected.contains(&e.id.as_str()),
                "missing inject {}",
                e.id
            );
        }
    }

    #[test]
    fn paint_order_matches_live_scheme_logic() {
        let c = load();
        assert_eq!(
            c.paint_order.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            ALL_KNOWN
        );
    }

    #[test]
    fn cmdk_cannot_be_in_disabled_and_settings_neither() {
        let c = load();
        let cmdk = c.catalog.iter().find(|e| e.id == "cmdk").unwrap();
        assert_eq!(cmdk.disable, Some(false));
        assert!(!c.settings.in_disabled_list);
        assert!(!coder_disabled().iter().any(|d| d == "settings" || d == "cmdk"));
    }

    #[test]
    fn settings_nav_matches_live_hub() {
        let c = load();
        let ids: Vec<_> = c.settings.nav.iter().map(|n| n.plugin_id.as_str()).collect();
        assert_eq!(ids, ["github", "stock", "weather-brief", "multica"]);
        assert_eq!(c.settings.nav[0].fields[0].label, "Personal Access Token");
        assert_eq!(c.settings.nav[1].fields.len(), 3);
        assert_eq!(c.settings.nav[2].fields[0].label, "城市");
        assert_eq!(c.settings.nav[3].fields[0].kind, "status");
    }

    #[test]
    fn host_prefs_required_by_spec() {
        let c = load();
        for key in ["theme", "tint", "autostart"] {
            assert!(c.settings.host_prefs.iter().any(|k| k == key), "{key}");
        }
    }

    #[test]
    fn overlays_and_hotkeys() {
        let c = load();
        for id in ["cmdk", "settings", "fence-menu"] {
            assert!(c.overlays.iter().any(|o| o == id), "{id}");
        }
        let cmdk = c.hotkeys.iter().find(|h| h.id == "cmdk").unwrap();
        assert!(cmdk.keys.iter().any(|k| k == "Ctrl+Shift+K"));
    }

    #[test]
    fn compose_injects_settings_overlay() {
        let dir = tempfile::tempdir().unwrap();
        let (app, _, _) = crate::app::App::compose(dir.path()).unwrap();
        assert!(app.ids().iter().any(|id| *id == "settings"));
        assert!(!app.ids().iter().filter(|id| **id == "settings").count() != 1);
    }

    #[test]
    fn ids_from_snapshot_skips_disabled_keeps_order() {
        let disabled = vec!["remind".into(), "stock".into()];
        let order = vec![
            "github".into(),
            "multica".into(),
            "token-capsule".into(),
            "fence".into(),
        ];
        let ids = ids_from_snapshot(&disabled, &order);
        assert_eq!(&ids[..4], &["github", "multica", "token-capsule", "fence"]);
        assert!(!ids.iter().any(|id| id == "remind" || id == "stock"));
        assert!(ids.iter().any(|id| id == "sys-res"));
    }
}
