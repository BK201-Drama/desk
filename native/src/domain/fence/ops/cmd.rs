use super::*;

pub fn fence_create(name: String, kind: String, target: Option<String>) -> Result<String, String> {
    let p = create_in(
        &super::super::paths::desktop_dir()?,
        &name,
        &kind,
        target.as_deref(),
    )?;
    Ok(p.to_string_lossy().to_string())
}

/// 改名。**围栏归属跟着走**（`meta::rename_key`），所以改名后项不会跳到别的围栏（spec §11-3）。
///
/// ⚠️ 顺序是**先 meta、再动文件**，不能反 —— 反过来的话，watcher 的 250 ms 防抖窗口里可能
/// 已经完成一次重扫并推送，那一帧新名字还没有 meta 记录、会被算进 `guess_fence` 猜的围栏，
/// 而**推送之后指纹就稳定了，第二拍不会再来** —— 用户看得见且永远不会自己回来的错分栏。
pub fn fence_rename(path: String, new_name: String) -> Result<String, String> {
    let p = PathBuf::from(&path);
    let (old_key, _) = gate(&p)?;
    check_name(&new_name)?;

    let mut m = meta::load()?;
    let new_key = old_key
        .split_once(':')
        .map(|(origin, _)| meta_key(origin, &new_name))
        .ok_or("meta key 形状不对")?;
    let moved = meta::rename_key(&mut m, &old_key, &new_key);
    if moved {
        meta::save(&m)?;
    }

    match rename_in(&p, &new_name) {
        Ok(dest) => {
            // 图标缓存按 key 命名，旧 key 那张 png 没人引用了；不删也不算错，删掉更干净。
            let _ = std::fs::remove_file(super::super::index::icon_file(&old_key));
            Ok(dest.to_string_lossy().to_string())
        }
        Err(e) => {
            if moved {
                // 回滚：文件没动，meta 也不该动。
                if let Ok(mut m2) = meta::load() {
                    meta::rename_key(&mut m2, &new_key, &old_key);
                    let _ = meta::save(&m2);
                }
            }
            Err(e)
        }
    }
}

/// 删除。走回收站（`FOF_ALLOWUNDO`），可撤销。
/// 和 `fence_rename` 同样**先 meta、再动文件**，失败回滚。用**单键 `remove`** 而不是
/// `meta::prune` —— 「刚删的是谁」是调用方自己知道的，不该靠一次扫描去反推。
pub fn fence_delete(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    let (key, _) = gate(&p)?;

    let mut m = meta::load()?;
    let backup = m.entries.remove(&key);
    if backup.is_some() {
        meta::save(&m)?;
    }

    match recycle(&p) {
        Ok(()) => {
            let _ = std::fs::remove_file(super::super::index::icon_file(&key));
            Ok(())
        }
        Err(e) => {
            if let Some(e2) = backup {
                if let Ok(mut m2) = meta::load() {
                    m2.entries.insert(key, e2);
                    let _ = meta::save(&m2);
                }
            }
            Err(e)
        }
    }
}

/// 系统的「属性」对话框。用**原路径**而不是 canonicalize 过的：`\\?\` 那套扩展长度形式 shell 不认。
pub fn fence_properties(path: String) -> Result<(), String> {
    use windows::core::{w, HSTRING};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let p = PathBuf::from(&path);
    gate(&p)?;

    let h = HSTRING::from(path.as_str());
    let rc = unsafe {
        ShellExecuteW(
            HWND::default(),
            w!("properties"),
            &h,
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    ok_shell(rc.0 as usize)
}

/// 「打开方式」对话框。
/// 不用 `ShellExecuteW` 的 `openas` verb —— 它在 Win10 上不可靠（常常直接按默认程序打开、
/// 根本不弹选择框）；`OpenAs_RunDLL` 才是实际入口。
pub fn fence_open_with(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    gate(&p)?;

    crate::domain::proc::command("rundll32.exe")
        .args(["shell32.dll,OpenAs_RunDLL", &path])
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("打开「打开方式」失败：{e}"))
}

/// 在资源管理器中定位（选中该项）。
pub fn fence_reveal(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    gate(&p)?;

    crate::domain::proc::command("explorer")
        .arg(format!("/select,{path}"))
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("定位失败：{e}"))
}

/// 发送到 ▸ 桌面快捷方式：在桌面上造一个指向 `path` 的 `.lnk`。
pub fn fence_send_to(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    gate(&p)?;

    let label = p
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .ok_or("路径没有名字")?;
    let lnk = unique_name(
        &super::super::paths::desktop_dir()?,
        &format!("{label} - 快捷方式.lnk"),
    );
    create_shortcut(&p.to_string_lossy(), &lnk)
}

/// 发送到 ▸ 压缩包：在旁边生成 `<名字>.zip`。
/// 不用 shell 的 `Compress` verb（没文档化、随系统版本漂移），`Compress-Archive` 是文档化 cmdlet。
pub fn fence_compress(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    gate(&p)?;

    let name = p
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .ok_or("路径没有名字")?;
    let (stem, _) = split_name(&name);
    let parent = p.parent().ok_or("路径没有父目录")?;
    let zip = unique_name(parent, &format!("{stem}.zip"));

    let script = format!(
        "$ErrorActionPreference='Stop';Compress-Archive -LiteralPath '{}' -DestinationPath '{}'",
        psq(&p.to_string_lossy()),
        psq(&zip.to_string_lossy())
    );
    run_ps(&script)
}

/// `ShellExecuteW` 的返回值约定：**> 32 才算成功**（≤ 32 的是错误码，跟 `GetLastError` 不是一套）。
pub(crate) fn ok_shell(rc: usize) -> Result<(), String> {
    if rc <= 32 {
        Err(format!("调用失败（错误码 {rc}）"))
    } else {
        Ok(())
    }
}
