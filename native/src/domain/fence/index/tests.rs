use super::*;

use super::*;
use crate::domain::fence::meta::{Entry, FenceMeta};

fn scratch() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

#[test]
fn scan_skips_desktop_ini() {
    let d = scratch();
    std::fs::write(d.path().join("desktop.ini"), b"").unwrap();
    std::fs::write(d.path().join("a.txt"), b"hi").unwrap();
    let items = scan_root("user", d.path()).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].file_name, "a.txt");
}

#[test]
fn scan_label_strips_extension_for_files_keeps_it_for_dirs() {
    let d = scratch();
    std::fs::write(d.path().join("报表.xlsx"), b"").unwrap();
    std::fs::create_dir(d.path().join("项目资料")).unwrap();
    let items = scan_root("user", d.path()).unwrap();
    let by = |n: &str| items.iter().find(|i| i.file_name == n).unwrap();
    assert_eq!(by("报表.xlsx").label, "报表");
    assert!(!by("报表.xlsx").is_dir);
    assert_eq!(by("项目资料").label, "项目资料");
    assert!(by("项目资料").is_dir);
}

#[test]
fn scan_key_carries_origin() {
    let d = scratch();
    std::fs::write(d.path().join("x.lnk"), b"").unwrap();
    let items = scan_root("public", d.path()).unwrap();
    assert_eq!(items[0].key, "public:x.lnk");
}

#[test]
fn build_places_items_into_meta_fences() {
    let d = scratch();
    std::fs::write(d.path().join("PVZ.lnk"), b"").unwrap();
    std::fs::write(d.path().join("未知物.xyz"), b"").unwrap();
    let items = scan_root("user", d.path()).unwrap();

    let mut m = FenceMeta::default();
    m.entries.insert(
        "user:PVZ.lnk".into(),
        Entry {
            fence: "游戏".into(),
            order: 0,
            mtime: 0,
        },
    );

    let fences = build_fences(&items, &m);
    let games = fences.iter().find(|f| f.name == "游戏").unwrap();
    assert_eq!(games.items.len(), 1);
    assert_eq!(games.items[0].label, "PVZ");
    // 未在 meta 里的落到 guess_fence 的默认分类，不能消失
    let total: usize = fences
        .iter()
        .filter(|f| f.name != "系统")
        .map(|f| f.items.len())
        .sum();
    assert_eq!(total, 2);
}

#[test]
fn build_always_appends_system_fence() {
    let fences = build_fences(&[], &FenceMeta::default());
    assert_eq!(fences.last().unwrap().name, "系统");
}

/// `ui` 是**按围栏名**发下去的：收了「游戏」不该顺手把「工具」也收掉。
/// 顺带钉住默认值 —— 没有任何 ui 记录时每一栏都是 `collapsed: false, rows: 0`。
#[test]
fn build_reads_collapsed_and_rows_per_fence() {
    let d = scratch();
    std::fs::write(d.path().join("PVZ.lnk"), b"").unwrap();
    std::fs::write(d.path().join("Cursor.lnk"), b"").unwrap();
    let items = scan_root("user", d.path()).unwrap();

    let mut m = FenceMeta::default();
    m.entries.insert(
        "user:PVZ.lnk".into(),
        Entry {
            fence: "游戏".into(),
            order: 0,
            mtime: 0,
        },
    );
    m.entries.insert(
        "user:Cursor.lnk".into(),
        Entry {
            fence: "工具".into(),
            order: 0,
            mtime: 0,
        },
    );
    m.ui.collapsed.insert("游戏".into());
    m.ui.rows.insert("工具".into(), 3);
    // 手改过的 json 可能留下越界行数：读取时就夹住，别指到不存在的 CSS 类
    m.ui.rows.insert("系统".into(), 99);

    let fences = build_fences(&items, &m);
    let by = |n: &str| fences.iter().find(|f| f.name == n).unwrap();

    assert!(by("游戏").collapsed);
    assert_eq!(by("游戏").rows, 0, "只收了，没设高度");
    assert!(!by("工具").collapsed, "收的是游戏，不是工具");
    assert_eq!(by("工具").rows, 3);
    assert_eq!(by("系统").rows, ROWS_MAX, "越界行数在读取时被夹住");
}

#[test]
fn rows_max_is_five() {
    assert_eq!(ROWS_MAX, 5);
}

#[test]
fn sys_id_prefix_is_sys_dash() {
    assert_eq!(crate::domain::fence::SYS_ID_PREFIX, "sys-");
}

/// 真机验证 —— `cargo test real_icons -- --ignored --nocapture` 手动跑。
/// 抽取结果写到临时目录，不污染线上图标缓存。
/// ⚠️ 必须连**目录**一起测：目录另走 `SHGetFileInfo`（见 `extract_icon_png`），
/// 只测 `is_file()` 会漏掉唯一那类会失败项。
#[test]
#[ignore]
fn real_icons_extract_from_real_files() {
    // 用 `desktop_roots()` 而不是 `desktop_dir()`：只盯一个根可能一个文件都扫不到。
    let mut targets: Vec<(String, PathBuf)> = Vec::new();
    for (origin, root) in crate::domain::fence::paths::desktop_roots().unwrap() {
        for it in scan_root(&origin, &root).unwrap_or_default() {
            targets.push((it.label, it.path));
        }
    }
    println!("[desktop] 共 {} 项", targets.len());

    let dest_dir = tempfile::tempdir().unwrap();
    let mut dirs = 0usize;
    let mut failed: Vec<String> = Vec::new();
    let mut thin: Vec<String> = Vec::new();
    let mut sizes: Vec<u64> = Vec::new();
    for (i, (name, path)) in targets.iter().enumerate() {
        if path.is_dir() {
            dirs += 1;
        }
        let dest = dest_dir.path().join(format!("{i}.png"));
        if !crate::domain::fence::shell_icons::extract_icon_png(path, &dest) {
            failed.push(name.clone());
            continue;
        }
        // 返回 true 只说明「写盘成功」，不说明写出来的是真图标。尺寸是最省的像素代理，
        // 阈值实测标定过：同一套编码器生成的全透明 64×64 PNG = 146 B，真图标最小 406 B —— 取 400 B。
        let len = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
        sizes.push(len);
        if len < 400 {
            thin.push(format!("{name} ({len} B)"));
        }
    }
    sizes.sort_unstable();
    println!("[desktop] 其中目录 {dirs} 个，抽取失败 {} 个", failed.len());
    println!(
        "[png] {} 个，最小 {} B / 中位 {} B / 最大 {} B",
        sizes.len(),
        sizes.first().copied().unwrap_or(0),
        sizes.get(sizes.len() / 2).copied().unwrap_or(0),
        sizes.last().copied().unwrap_or(0),
    );
    for f in &failed {
        println!("   抽取失败: {f}");
    }
    for f in &thin {
        println!("   疑似空白: {f}");
    }
    // ── 非 ASCII 名的覆盖率 ─────────────────────────────────────────────
    // 「中文路径抽不出图标」这条分支曾因抽取源是纯 ASCII 的 vault 名而**从没被走到过**，
    // 所以现在把它数出来喊一声。**不做成 assert**：用户桌面上可能本来就没有中文名，
    // 断言会变成假失败 —— 那不是「代码坏了」，是「这台机器上验不了这个分支」。
    let non_ascii: Vec<&String> = targets
        .iter()
        .map(|(n, _)| n)
        .filter(|n| !n.is_ascii())
        .collect();
    if non_ascii.is_empty() {
        println!(
            "⚠️ 本次没有覆盖任何非 ASCII 名 —— 「中文路径抽不出图标」那个分支没被验到。\
                 要验它，往桌面放一个中文名的东西再跑这条。"
        );
    } else {
        println!("[non-ascii] {} 个：{:?}", non_ascii.len(), non_ascii);
    }
    // 刻意**不硬编码项数**：桌面是活的，硬编码会变成假失败。要守的是**空集不能算通过**。
    assert!(
        !targets.is_empty(),
        "真桌面上一个项都没扫到 —— 这条测试会「通过」，但它什么都没验"
    );
    assert!(failed.is_empty(), "有条目抽不出图标 → 看板上是空白方块");
    assert!(
        thin.is_empty(),
        "png 太小，多半是全透明空图 → 看板上是空白方块"
    );
}
