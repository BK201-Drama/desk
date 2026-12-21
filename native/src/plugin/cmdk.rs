//! Cmdk overlay nav. Mirrors live `navLogic.ts` + `CmdkPanel` extras.
//! Host paints from this list; do not dump fence launches into the idle panel.

use super::contract::load;

#[derive(Clone, Debug, PartialEq)]
pub enum CmdkAction {
    ToggleNight,
    ToggleTint,
    OpenSettings,
    OpenSearch,
    ToggleEdit,
    AddRemind,
    GithubSync,
    OpenMultica,
    ToggleDesktopIcons,
    TogglePlugin(String),
    ApplyPreset(String),
    OpenSettingsPlugin(String),
    ReloadPlugins,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CmdkKind {
    Toggle {
        id: String,
        title: String,
        on: bool,
    },
    Cmd {
        title: String,
        hint: Option<String>,
        action: CmdkAction,
    },
    Plugin {
        id: String,
        title: String,
        on: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct CmdkEntry {
    pub group: String,
    pub kind: CmdkKind,
}

pub fn collect_nav(query: &str, disabled: &[String], night: bool, tint: bool) -> Vec<CmdkEntry> {
    let c = load();
    let q = query.trim().to_lowercase();
    let searching = !q.is_empty();
    let mut items = Vec::new();

    for t in &c.cmdk.appearance {
        if searching && !matches_q(&t.title, &t.id, Some("外观"), &q) {
            continue;
        }
        let on = match t.id.as_str() {
            "night" => night,
            "wallpaper-tint" => tint,
            _ => false,
        };
        items.push(CmdkEntry {
            group: "外观".into(),
            kind: CmdkKind::Toggle {
                id: t.id.clone(),
                title: t.title.clone(),
                on,
            },
        });
    }

    for cmd in &c.cmdk.desk_commands {
        if searching && !matches_q(&cmd.title, &cmd.id, Some(&cmd.group), &q) {
            continue;
        }
        let action = match cmd.id.as_str() {
            "open-settings" => CmdkAction::OpenSettings,
            "focus-fence-search" => CmdkAction::OpenSearch,
            "toggle-edit" => CmdkAction::ToggleEdit,
            _ => continue,
        };
        items.push(CmdkEntry {
            group: cmd.group.clone(),
            kind: CmdkKind::Cmd {
                title: cmd.title.clone(),
                hint: Some(cmd.hint.clone()),
                action,
            },
        });
    }

    if searching {
        for (id, title) in [
            ("github", "设置 GitHub Token"),
            ("stock", "设置股票代码"),
            ("weather-brief", "设置天气城市"),
        ] {
            if matches_q(title, id, Some("设置"), &q) {
                items.push(CmdkEntry {
                    group: "设置".into(),
                    kind: CmdkKind::Cmd {
                        title: title.into(),
                        hint: None,
                        action: CmdkAction::OpenSettingsPlugin(id.into()),
                    },
                });
            }
        }
        if matches_q("重载插件", "reload", Some("Desk"), &q) {
            items.push(CmdkEntry {
                group: "Desk".into(),
                kind: CmdkKind::Cmd {
                    title: "重载插件".into(),
                    hint: None,
                    action: CmdkAction::ReloadPlugins,
                },
            });
        }
        for p in &c.cmdk.presets {
            if matches_q(&p.name, &p.id, Some("布局"), &q) {
                let title = if p.id == "coder" {
                    format!("{} · 默认", p.name)
                } else {
                    p.name.clone()
                };
                items.push(CmdkEntry {
                    group: "布局".into(),
                    kind: CmdkKind::Cmd {
                        title,
                        hint: None,
                        action: CmdkAction::ApplyPreset(p.id.clone()),
                    },
                });
            }
        }
    } else {
        for p in &c.cmdk.pinned {
            let action = match p.id.as_str() {
                "remind:add" => CmdkAction::AddRemind,
                "github:sync" => CmdkAction::GithubSync,
                "multica:open" => CmdkAction::OpenMultica,
                "fence:toggle-desktop-icons" => CmdkAction::ToggleDesktopIcons,
                _ => continue,
            };
            items.push(CmdkEntry {
                group: p.group.clone(),
                kind: CmdkKind::Cmd {
                    title: p.title.clone(),
                    hint: None,
                    action,
                },
            });
        }
    }

    let plugin_ids: Vec<String> = if searching {
        c.cmdk.plugin_labels.keys().cloned().collect()
    } else {
        let mut ids = c.cmdk.main_plugins.clone();
        for id in &c.cmdk.extended_plugins {
            if !disabled.iter().any(|d| d == id) {
                ids.push(id.clone());
            }
        }
        ids
    };
    for id in plugin_ids {
        let Some(title) = c.cmdk.plugin_labels.get(&id).cloned() else {
            continue;
        };
        if searching && !matches_q(&title, &id, Some("插件"), &q) && q != "插件" {
            continue;
        }
        let on = !disabled.iter().any(|d| d == &id);
        items.push(CmdkEntry {
            group: "插件".into(),
            kind: CmdkKind::Plugin { id, title, on },
        });
    }

    items
}

fn matches_q(title: &str, id: &str, group: Option<&str>, q: &str) -> bool {
    title.to_lowercase().contains(q)
        || id.to_lowercase().contains(q)
        || group.map(|g| g.to_lowercase().contains(q)).unwrap_or(false)
}

pub fn chip_label(id: &str) -> String {
    match id {
        "github" => "GitHub",
        "token-capsule" => "Token",
        "multica" => "Multica",
        "remind" => "待办",
        "leetcode-daily" => "力扣",
        "stock" => "股票",
        "fence" => "围栏",
        "qq-music" => "QQ",
        "clock" => "时钟",
        "sys-res" => "资源",
        "weather-brief" => "天气",
        "desk-tidy" => "整理",
        "ops-hud" => "HUD",
        "event-tape" => "磁带",
        "hello" => "Hello",
        "cmdk" => "命令",
        other => other,
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(items: &[CmdkEntry]) -> Vec<String> {
        items
            .iter()
            .map(|e| match &e.kind {
                CmdkKind::Toggle { title, .. } | CmdkKind::Plugin { title, .. } => title.clone(),
                CmdkKind::Cmd { title, .. } => title.clone(),
            })
            .collect()
    }

    #[test]
    fn idle_panel_matches_live_cmdk() {
        let disabled = vec![
            "clock".into(),
            "hello".into(),
            "ops-hud".into(),
            "event-tape".into(),
            "stock".into(),
            "weather-brief".into(),
            "desk-tidy".into(),
            "remind".into(),
        ];
        let items = collect_nav("", &disabled, false, true);
        let t = titles(&items);
        assert_eq!(&t[..2], &["夜间模式".to_string(), "壁纸着色".into()]);
        assert!(t.contains(&"设置".into()));
        assert!(t.contains(&"搜索桌面图标".into()));
        assert!(t.contains(&"切换编辑模式".into()));
        assert!(t.contains(&"添加待办".into()));
        assert!(t.contains(&"同步 GitHub".into()));
        assert!(t.contains(&"打开 Multica 看板".into()));
        assert!(t.contains(&"显示 / 隐藏桌面图标".into()));
        assert!(t.contains(&"GitHub".into()));
        assert!(t.contains(&"围栏".into()));
        assert!(t.contains(&"系统资源".into()));
        assert!(!t.iter().any(|s| s.contains('·') && s.contains("飞书")));
        let github = items
            .iter()
            .find(|e| matches!(&e.kind, CmdkKind::Plugin { id, .. } if id == "github"));
        match github {
            Some(CmdkEntry {
                kind: CmdkKind::Plugin { on, .. },
                ..
            }) => assert!(*on),
            _ => panic!("github plugin row"),
        }
        let remind = items
            .iter()
            .find(|e| matches!(&e.kind, CmdkKind::Plugin { id, .. } if id == "remind"));
        match remind {
            Some(CmdkEntry {
                kind: CmdkKind::Plugin { on, .. },
                ..
            }) => assert!(!*on),
            _ => panic!("remind plugin row"),
        }
        let tint = items
            .iter()
            .find(|e| matches!(&e.kind, CmdkKind::Toggle { id, .. } if id == "wallpaper-tint"));
        match tint {
            Some(CmdkEntry {
                kind: CmdkKind::Toggle { on, .. },
                ..
            }) => assert!(*on),
            _ => panic!("tint"),
        }
        assert!(!t.contains(&"Hello".into()));
    }

    #[test]
    fn search_settings_and_presets() {
        let items = collect_nav("设置", &[], false, false);
        let t = titles(&items);
        assert!(t.contains(&"设置".into()));
        assert!(t.contains(&"设置 GitHub Token".into()));
        let items = collect_nav("程序员", &[], false, false);
        let t = titles(&items);
        assert!(t.iter().any(|s| s.contains("程序员")));
    }
}
