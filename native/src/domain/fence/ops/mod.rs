//! 桌面项的**写操作**（新建 / 改名 / 删除 / 剪贴板 / 发送到 / 压缩 / 属性 / 打开方式 / 定位）：
//! 整个 fence 子系统里唯一会动**用户文件**的模块。
//!
//! ⚠️ **输入必须先过闸。** `path` 来自前端，拼错一次就是 `SHFileOperationW` 删掉用户别处
//! 的目录 —— 每个接受 `path` 的命令第一件事都是 `locate()`，只放行桌面根的**直接**子项。
//! ⚠️ **先写 `fence.json` 再动文件**（理由见 `fence_rename`）；破坏性动作一律可撤销。
//! 不用 `IFileOperation` / OLE 是刻意的：COM 要求调用线程有 apartment，而 Tauri 命令跑在哪个
//! 线程上不是能一口咬定的。删除用 `SHFileOperationW`、剪贴板用 `CF_HDROP`，零 COM 语义相同。

use super::meta::{self, key as meta_key};
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------- 护栏

/// 把 `path` 认到一个桌面根的**直接**子项上，返回 `(meta key, 项的文件名)`。
/// 用 `canonicalize` 后的文件名而不是原参数：key 必须和 `index::scan_root` 扫出来的那份
/// **逐字节相同**（NTFS 大小写不敏感但保持原样），否则 meta 记账会对不上。
pub(crate) fn locate(path: &Path, roots: &[(String, PathBuf)]) -> Result<(String, String), String> {
    let real = path
        .canonicalize()
        .map_err(|e| format!("路径无法解析（{}）：{e}", path.display()))?;
    for (origin, root) in roots {
        let Ok(r) = root.canonicalize() else { continue };
        // parent 而不是 starts_with：**嵌套路径不放行**（看板只显示顶层项）。
        if real.parent() == Some(r.as_path()) {
            let name = real
                .file_name()
                .ok_or_else(|| "路径没有文件名".to_string())?
                .to_string_lossy()
                .to_string();
            return Ok((meta_key(origin, &name), name));
        }
    }
    Err(format!("只允许操作桌面上的顶层项：{}", path.display()))
}

/// 命令入口的统一第一句。桌面根读不出来时直接失败 —— 认不出路径就不许动它。
/// `pub(crate)` 是给真机测试用的：真桌面才有 tempdir 造不出的形状（junction / 8.3 短名）。
pub(crate) fn gate(path: &Path) -> Result<(String, String), String> {
    locate(path, &super::paths::desktop_roots()?)
}

/// 新建 / 改名用的名字检查。
pub(crate) fn check_name(name: &str) -> Result<(), String> {
    let n = name.trim();
    if n.is_empty() {
        return Err("名字不能为空".into());
    }
    if n == "." || n == ".." {
        return Err("名字不合法".into());
    }
    if n.chars()
        .any(|c| matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
    {
        return Err(r#"名字里不能出现 \ / : * ? " < > |"#.into());
    }
    // Windows 会**悄悄**吃掉结尾的点和空格（`a.` → `a`），直接拒掉好过让用户看到不符的结果。
    if n.ends_with('.') || n.ends_with(' ') {
        return Err("名字不能以点或空格结尾".into());
    }
    Ok(())
}

/// `.gitignore` → `(".gitignore", "")`：开头的点是名字的一部分，不是扩展名。
pub(crate) fn split_name(name: &str) -> (String, String) {
    match name.rfind('.') {
        Some(i) if i > 0 => (name[..i].to_string(), name[i + 1..].to_string()),
        _ => (name.to_string(), String::new()),
    }
}

/// 重名时按资源管理器的习惯加 ` (2)` / ` (3)`…，**绝不覆盖**已有项。
pub(crate) fn unique_name(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = split_name(name);
    for i in 2..10_000 {
        let cand = if ext.is_empty() {
            format!("{stem} ({i})")
        } else {
            format!("{stem} ({i}).{ext}")
        };
        let p = dir.join(cand);
        if !p.exists() {
            return p;
        }
    }
    first // 一万个重名，随便挑一个让上层去撞错误信息
}

// ---------------------------------------------------------------- PowerShell

/// 跑一段内联 PowerShell 脚本，成功返回 `()`。
/// 用 `-Command` 而不是 `-File`：`-File` 要求脚本**纯 ASCII**（PS 5.1 按 ANSI 解码无 BOM
/// 文件），而这里必然要带用户的中文路径；`-Command` 走 `CreateProcessW`，是 UTF-16。
pub(crate) fn run_ps(script: &str) -> Result<(), String> {
    let out = crate::domain::proc::command("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .output()
        .map_err(|e| format!("起 PowerShell 失败：{e}"))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let err = err.trim();
        return Err(if err.is_empty() {
            "PowerShell 执行失败".into()
        } else {
            err.to_string()
        });
    }
    Ok(())
}

/// PS 单引号字符串转义。
pub(crate) fn psq(s: &str) -> String {
    s.replace('\'', "''")
}

/// 造一个 `.lnk`。`fence_create(kind="lnk")` 与 `fence_send_to` 共用这一份实现。
pub(crate) fn create_shortcut(target: &str, lnk: &Path) -> Result<(), String> {
    let script = format!(
        "$ErrorActionPreference='Stop';\
         $w=New-Object -ComObject WScript.Shell;\
         $s=$w.CreateShortcut('{}');\
         $s.TargetPath='{}';\
         $s.Save()",
        psq(&lnk.to_string_lossy()),
        psq(target)
    );
    run_ps(&script)
}

// ---------------------------------------------------------------- 新建 / 改名

/// `fence_create` 的实现主体。`dir` 是注入的，测试才好在 tempdir 上跑。
pub(crate) fn create_in(
    dir: &Path,
    name: &str,
    kind: &str,
    target: Option<&str>,
) -> Result<PathBuf, String> {
    check_name(name)?;
    let path = match kind {
        "folder" => {
            let p = unique_name(dir, name);
            std::fs::create_dir(&p).map_err(|e| format!("新建文件夹失败：{e}"))?;
            p
        }
        "txt" => {
            let n = with_ext(name, "txt");
            let p = unique_name(dir, &n);
            std::fs::write(&p, b"").map_err(|e| format!("新建文本文档失败：{e}"))?;
            p
        }
        "lnk" => {
            // 没有目标就只能是个空壳：**不**造指到桌面的占位符 —— 那是替用户编一个他没要求的意思。
            let t = target
                .filter(|t| !t.trim().is_empty())
                .ok_or("快捷方式需要一个目标")?;
            let n = with_ext(name, "lnk");
            let p = unique_name(dir, &n);
            create_shortcut(t, &p)?;
            p
        }
        other => return Err(format!("不认识的新建类型：{other}")),
    };
    Ok(path)
}

/// 用户输入 `简历` 也要能建出 `简历.txt`，输入 `简历.txt` 不该变成 `简历.txt.txt`。
pub(crate) fn with_ext(name: &str, ext: &str) -> String {
    if name.to_ascii_lowercase().ends_with(&format!(".{ext}")) {
        name.to_string()
    } else {
        format!("{name}.{ext}")
    }
}

/// `fence_rename` 的实现主体（只做文件系统那一半，meta 由调用方按顺序处理）。
pub(crate) fn rename_in(path: &Path, new_name: &str) -> Result<PathBuf, String> {
    check_name(new_name)?;
    let parent = path.parent().ok_or("路径没有父目录")?;
    let dest = parent.join(new_name);
    if dest.exists() {
        return Err(format!("已存在同名项：{new_name}"));
    }
    std::fs::rename(path, &dest).map_err(|e| format!("改名失败：{e}"))?;
    Ok(dest)
}

// ---------------------------------------------------------------- 删除

/// 进回收站（可撤销），不抹掉。
pub(crate) fn recycle(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE,
        SHFILEOPSTRUCTW,
    };

    // ⚠️ `SHFileOperationW` 要的是**双 \0 结尾**的路径列表 —— 只有一个路径也要多补一个 \0。
    // 这是这个 API 最经典的坑：少补一个它就读到缓冲区外面去了。
    let mut buf: Vec<u16> = path.as_os_str().encode_wide().collect();
    buf.push(0);
    buf.push(0);

    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(buf.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_SILENT | FOF_NOCONFIRMATION | FOF_NOERRORUI).0 as u16,
        ..Default::default()
    };

    let rc = unsafe { SHFileOperationW(&mut op) };
    if rc != 0 {
        return Err(format!("删除失败（错误码 {rc}）"));
    }
    if op.fAnyOperationsAborted.as_bool() {
        return Err("删除被中止".into());
    }
    Ok(())
}

// ---------------------------------------------------------------- 剪贴板

/// `CF_HDROP` 的内存布局：`DROPFILES` 头 + 宽字符路径列表（每项各自 \0）+ 收尾的 \0。
/// 抽成纯函数是为了能测 —— 一个字节错位就是「粘贴出来是乱码/空」，而系统剪贴板是全局资源。
mod clip;
mod cmd;

pub(crate) use clip::*;
pub(crate) use cmd::*;

#[cfg(test)]
mod tests;
