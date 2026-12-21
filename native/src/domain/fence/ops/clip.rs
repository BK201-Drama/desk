use super::*;

pub(crate) fn hdrop_bytes(paths: &[PathBuf]) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::Shell::DROPFILES;

    let mut wide: Vec<u16> = Vec::new();
    for p in paths {
        wide.extend(p.as_os_str().encode_wide());
        wide.push(0);
    }
    wide.push(0); // 列表结束

    let head = DROPFILES {
        pFiles: std::mem::size_of::<DROPFILES>() as u32,
        pt: Default::default(),
        fNC: false.into(),
        fWide: true.into(), // 必须是真，否则系统按 ANSI 去读我们写的 UTF-16
    };

    let mut out = Vec::with_capacity(head.pFiles as usize + wide.len() * 2);
    // DROPFILES 是 `repr(C, packed(1))`，不是对齐结构 —— 逐字节抄，别用 transmute。
    let bytes = unsafe {
        std::slice::from_raw_parts(
            &head as *const _ as *const u8,
            std::mem::size_of::<DROPFILES>(),
        )
    };
    out.extend_from_slice(bytes);
    for c in wide {
        out.extend_from_slice(&c.to_le_bytes());
    }
    out
}

pub(crate) fn clipboard_put(paths: &[PathBuf], cut: bool) -> Result<(), String> {
    use windows::core::w;
    use windows::Win32::Foundation::{HANDLE, HWND};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::System::Ole::{CF_HDROP, DROPEFFECT_COPY, DROPEFFECT_MOVE};

    if paths.is_empty() {
        return Err("没有要复制的项".into());
    }

    let bytes = hdrop_bytes(paths);
    let hmem = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len()) }
        .map_err(|e| format!("分配剪贴板内存失败：{e}"))?;
    unsafe {
        let p = GlobalLock(hmem);
        if p.is_null() {
            return Err("锁定剪贴板内存失败".into());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p as *mut u8, bytes.len());
        let _ = GlobalUnlock(hmem);
    }

    unsafe { OpenClipboard(HWND::default()) }.map_err(|e| format!("打不开剪贴板：{e}"))?;
    let out = (|| -> Result<(), String> {
        unsafe {
            EmptyClipboard().map_err(|e| format!("清空剪贴板失败：{e}"))?;
            // SetClipboardData 成功之后这块内存**归系统所有**，我们不能再释放它。
            SetClipboardData(CF_HDROP.0 as u32, HANDLE(hmem.0))
                .map_err(|e| format!("写剪贴板失败：{e}"))?;

            // 「是剪切吗」靠 Preferred DropEffect —— 少了它系统一律按「复制」处理。
            let fmt = RegisterClipboardFormatW(w!("Preferred DropEffect"));
            if fmt != 0 {
                let eff = if cut {
                    DROPEFFECT_MOVE.0
                } else {
                    DROPEFFECT_COPY.0
                };
                if let Ok(hm) = GlobalAlloc(GMEM_MOVEABLE, 4) {
                    let pe = GlobalLock(hm);
                    if !pe.is_null() {
                        *(pe as *mut u32) = eff;
                        let _ = GlobalUnlock(hm);
                        // 这一步失败不该让整个复制失败：退化成「复制」是可接受的。
                        let _ = SetClipboardData(fmt, HANDLE(hm.0));
                    }
                }
            }
        }
        Ok(())
    })();
    unsafe {
        let _ = CloseClipboard();
    }
    out
}

pub(crate) fn clipboard_take() -> Result<(Vec<PathBuf>, bool), String> {
    use windows::core::w;
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
        RegisterClipboardFormatW,
    };
    use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    use windows::Win32::System::Ole::{CF_HDROP, DROPEFFECT_MOVE};
    use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

    unsafe {
        if IsClipboardFormatAvailable(CF_HDROP.0 as u32).is_err() {
            return Err("剪贴板里没有文件".into());
        }
        OpenClipboard(windows::Win32::Foundation::HWND::default())
            .map_err(|e| format!("打不开剪贴板：{e}"))?;

        let out = (|| -> Result<(Vec<PathBuf>, bool), String> {
            let h =
                GetClipboardData(CF_HDROP.0 as u32).map_err(|e| format!("读剪贴板失败：{e}"))?;
            let hdrop = HDROP(h.0);

            // u32::MAX = 「给我个数」，标准两趟调用。
            let n = DragQueryFileW(hdrop, u32::MAX, None);
            let mut paths = Vec::with_capacity(n as usize);
            for i in 0..n {
                let len = DragQueryFileW(hdrop, i, None) as usize;
                let mut buf = vec![0u16; len + 1];
                let got = DragQueryFileW(hdrop, i, Some(&mut buf)) as usize;
                buf.truncate(got);
                paths.push(PathBuf::from(String::from_utf16_lossy(&buf)));
            }

            let cut = {
                let fmt = RegisterClipboardFormatW(w!("Preferred DropEffect"));
                let mut cut = false;
                if fmt != 0 {
                    if let Ok(hm) = GetClipboardData(fmt) {
                        // GetClipboardData 给的是 HANDLE、GlobalLock 要 HGLOBAL：包的都是
                        // `*mut c_void` 但类型不同，得显式转。
                        let hg = HGLOBAL(hm.0);
                        let p = GlobalLock(hg);
                        if !p.is_null() {
                            cut = (*(p as *const u32)) & DROPEFFECT_MOVE.0 != 0;
                            let _ = GlobalUnlock(hg);
                        }
                    }
                }
                cut
            };
            Ok((paths, cut))
        })();

        let _ = CloseClipboard();
        out
    }
}

/// 递归复制（`fs::copy` 只管单个文件）。自己写十行比多一个 `walkdir` 依赖划算。
pub(crate) fn copy_into(src: &Path, dest: &Path) -> Result<(), String> {
    if src.is_dir() {
        std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
        for ent in std::fs::read_dir(src).map_err(|e| e.to_string())? {
            let ent = ent.map_err(|e| e.to_string())?;
            copy_into(&ent.path(), &dest.join(ent.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(src, dest)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

/// Cross-volume fallback: rename, else copy+delete. Folders that cannot rename fail hard
/// (same contract as the former `fence::migrate::move_path`; vault migrate is not on this path).
pub(crate) fn move_path(src: &Path, dest: &Path) -> Result<(), std::io::Error> {
    match std::fs::rename(src, dest) {
        Ok(()) => Ok(()),
        Err(_) => {
            if src.is_dir() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "无法移动文件夹（权限不足）",
                ));
            }
            std::fs::copy(src, dest)?;
            std::fs::remove_file(src)?;
            Ok(())
        }
    }
}

// ---------------------------------------------------------------- 命令

/// 在**用户桌面**新建一项。返回新项的完整路径。
/// 只在用户桌面建：公共桌面写进去要管理员权限。
pub fn fence_clipboard(paths: Vec<String>, cut: bool) -> Result<(), String> {
    if paths.is_empty() {
        return Err("没有选中任何项".into());
    }
    let roots = super::super::paths::desktop_roots()?;
    let mut ps = Vec::with_capacity(paths.len());
    for s in &paths {
        let p = PathBuf::from(s);
        locate(&p, &roots)?;
        ps.push(p);
    }
    clipboard_put(&ps, cut)
}

/// 把剪贴板里的项贴到桌面上，返回落点。
/// **不主动清空剪贴板**：什么时候算「粘贴完」不该由我们猜，让系统按它自己的约定处理。
pub fn fence_paste() -> Result<Vec<String>, String> {
    let (srcs, cut) = clipboard_take()?;
    if srcs.is_empty() {
        return Err("剪贴板里没有可粘贴的项".into());
    }
    let desktop = super::super::paths::desktop_dir()?;
    let mut placed = Vec::new();
    let mut failed = Vec::new();

    for src in srcs {
        if !src.exists() {
            continue; // 剪贴板里可能留着早就删掉的路径，跳过而不是报错
        }
        let name = match src.file_name() {
            Some(n) => n.to_string_lossy().to_string(),
            None => continue,
        };
        // 剪切的源本来就在这个桌面上 → 原地不动，别自己跟自己较劲
        if cut && src.parent() == Some(desktop.as_path()) {
            continue;
        }
        let dest = unique_name(&desktop, &name);
        let r = if cut {
            move_path(&src, &dest).map_err(|e| e.to_string())
        } else {
            copy_into(&src, &dest)
        };
        match r {
            Ok(()) => placed.push(dest.to_string_lossy().to_string()),
            Err(e) => failed.push(format!("{name}: {e}")),
        }
    }

    if !failed.is_empty() {
        if placed.is_empty() {
            return Err(failed.join("；"));
        }
        // 部分成功：落点照常返回，失败的记一笔（前端拿不到逐项结果，但至少不进也不藏）
        eprintln!("desk: paste 部分失败：{}", failed.join("；"));
    }
    Ok(placed)
}
