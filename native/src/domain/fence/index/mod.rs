//! 桌面目录 → 围栏 DTO。**全程只读**：不移动、不创建、不删除任何文件（INV-1）。

use super::classify::guess_fence;
use super::meta::{key as meta_key, FenceMeta};
use super::{system_shell_items, FenceDto, FenceItemDto};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone)]
pub(crate) struct ScannedItem {
    /// `{origin}:{文件名}` —— 既是 `fence.json` 的 entry key，也是看板上的 item id；
    /// 要判断一个项属于哪个桌面根，看 key 的前缀即可。
    pub key: String,
    pub file_name: String,
    pub label: String,
    pub path: PathBuf,
    pub is_dir: bool,
    /// 抽取图标那一刻的文件时间。设计 §「icons」要求「`mtime` 不一致则重抽」，但**这条还没接线**
    /// （`ensure_icons` 只看 png 在不在），所以暂时没有读者 —— 删了就得从 git 里捞回来。
    #[allow(dead_code)]
    pub mtime: i64,
}

/// 围栏显示顺序。改动会让用户的既有布局换位置。
const FENCE_ORDER: [&str; 5] = ["游戏", "工具", "工作", "文件夹", "其它"];

/// 自定义高度上界（行）。手改 `fence.json` 越界时在读取时夹住。
pub(crate) const ROWS_MAX: u32 = 5;

/// 一个围栏在 `ui` 里的显示偏好。读时就地收敛：`rows` 超界夹到 `ROWS_MAX`，0 与缺键同义。
fn ui_of(name: &str, meta: &FenceMeta) -> (bool, u32) {
    (
        meta.ui.collapsed.contains(name),
        meta.ui.rows.get(name).copied().unwrap_or(0).min(ROWS_MAX),
    )
}

/// 图标文件名：meta key 含 `:` 等 Windows 非法字符，转义一次。
/// 用可读名而不是哈希 —— 出问题时能一眼看出这个 png 属于谁。
pub(crate) fn icon_file(key: &str) -> PathBuf {
    let safe: String = key
        .chars()
        .map(|c| match c {
            ':' | '\\' | '/' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c => c,
        })
        .collect();
    match super::paths::icons_dir() {
        Ok(d) => d.join(format!("{safe}.png")),
        Err(_) => PathBuf::new(),
    }
}

/// 枚举一个桌面根目录。纯读。跳过 desktop.ini 与 desk 自身的快捷方式。
///
/// ⚠️ **读不到根目录是 `Err`，不是空列表** —— 「一时读不到」和「本来就是空的」在调用方眼里
/// 不能长得一样，否则一次读失败会被当成「这些 key 真的没了」，清掉整栏分类偏好
/// 且**不会自己回来**。调用方能区分了，`scan_desktop_checked` 才有条件说「没扫到的 key 是真的没了」。
///
/// 条目级的读失败（`rd.flatten()` 丢掉的）依然静默跳过：一个坏项不该让整次扫描失败。
pub(crate) fn scan_root(origin: &str, root: &Path) -> Result<Vec<ScannedItem>, String> {
    let rd =
        std::fs::read_dir(root).map_err(|e| format!("读不到桌面目录 {}：{e}", root.display()))?;
    let mut out = Vec::new();
    for ent in rd.flatten() {
        let file_name = ent.file_name().to_string_lossy().to_string();
        if file_name.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }
        if super::classify::is_self_desk_shortcut(&file_name) {
            continue;
        }
        let path = ent.path();
        let is_dir = path.is_dir();
        let label = if is_dir {
            file_name.clone()
        } else {
            path.file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| file_name.clone())
        };
        let mtime = ent
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        out.push(ScannedItem {
            key: meta_key(origin, &file_name),
            file_name,
            label,
            path,
            is_dir,
            mtime,
        });
    }
    Ok(out)
}

/// 归属判定：meta 里有记录就用记录，否则用 guess_fence 兜底。
/// **永远返回非空围栏名** —— 任何项都不允许因为「没分类」而从看板上消失。
fn fence_of(it: &ScannedItem, meta: &FenceMeta) -> String {
    if let Some(e) = meta.entries.get(&it.key) {
        if !e.fence.is_empty() {
            return e.fence.clone();
        }
    }
    if it.is_dir {
        return "文件夹".into();
    }
    guess_fence(&it.file_name).to_string()
}

/// 把扫描结果按 meta 偏好分组，末尾追加「系统」围栏。
pub(crate) fn build_fences(items: &[ScannedItem], meta: &FenceMeta) -> Vec<FenceDto> {
    let mut buckets: BTreeMap<String, Vec<(u32, String, FenceItemDto)>> = BTreeMap::new();

    for it in items {
        let name = fence_of(it, meta);
        let order = meta
            .entries
            .get(&it.key)
            .map(|e| e.order)
            .unwrap_or(u32::MAX);
        let icon_path = icon_file(&it.key);
        let icon = if icon_path.as_os_str().is_empty() || !icon_path.exists() {
            None
        } else {
            Some(icon_path.to_string_lossy().to_string())
        };
        buckets.entry(name).or_default().push((
            order,
            it.label.clone(),
            FenceItemDto {
                id: it.key.clone(),
                label: it.label.clone(),
                path: it.path.to_string_lossy().to_string(),
                icon,
                is_dir: it.is_dir,
            },
        ));
    }

    for v in buckets.values_mut() {
        v.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    }

    let mut fences: Vec<FenceDto> = Vec::new();
    for name in FENCE_ORDER {
        if let Some(v) = buckets.remove(name) {
            if !v.is_empty() {
                let (collapsed, rows) = ui_of(name, meta);
                fences.push(FenceDto {
                    name: name.to_string(),
                    items: v.into_iter().map(|(_, _, d)| d).collect(),
                    collapsed,
                    rows,
                });
            }
        }
    }
    for (name, v) in buckets {
        if !v.is_empty() {
            let (collapsed, rows) = ui_of(&name, meta);
            fences.push(FenceDto {
                name,
                items: v.into_iter().map(|(_, _, d)| d).collect(),
                collapsed,
                rows,
            });
        }
    }

    if let Ok(icons) = super::paths::icons_dir() {
        let (collapsed, rows) = ui_of("系统", meta);
        fences.push(FenceDto {
            name: "系统".into(),
            items: system_shell_items(&icons),
            collapsed,
            rows,
        });
    }
    fences
}

/// 为尚无图标缓存的项抽取图标。返回本次抽取数量。缺什么补什么，文件换了位置也能自愈。
pub(crate) fn ensure_icons(items: &[ScannedItem]) -> usize {
    let mut n = 0;
    for it in items {
        let dest = icon_file(&it.key);
        if dest.as_os_str().is_empty() || dest.exists() {
            continue;
        }
        if super::shell_icons::extract_icon_png(&it.path, &dest) {
            n += 1;
        }
    }
    n
}

#[cfg(test)]
mod tests;
