use super::*;
use super::*;

fn scratch() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

fn fakes(dir: &Path) -> Vec<(String, PathBuf)> {
    vec![("user".to_string(), dir.to_path_buf())]
}

#[test]
fn locate_accepts_a_direct_child_of_the_root() {
    let d = scratch();
    let f = d.path().join("a.txt");
    std::fs::write(&f, b"x").unwrap();
    let (key, name) = locate(&f, &fakes(d.path())).unwrap();
    assert_eq!(key, "user:a.txt");
    assert_eq!(name, "a.txt");
}

#[test]
fn locate_refuses_nested_paths() {
    let d = scratch();
    let sub = d.path().join("sub");
    std::fs::create_dir(&sub).unwrap();
    let f = sub.join("a.txt");
    std::fs::write(&f, b"x").unwrap();
    assert!(locate(&f, &fakes(d.path())).is_err());
}

#[test]
fn locate_refuses_the_root_itself() {
    let d = scratch();
    assert!(locate(d.path(), &fakes(d.path())).is_err());
}

#[test]
fn locate_refuses_a_path_outside_every_root() {
    let d = scratch();
    let other = scratch();
    let f = other.path().join("a.txt");
    std::fs::write(&f, b"x").unwrap();
    assert!(locate(&f, &fakes(d.path())).is_err());
}

#[test]
fn check_name_rejects_windows_hostile_names() {
    for bad in [
        "", "  ", ".", "..", "a/b", r"a\b", "a:b", "a*b", "a?b", "a.b.",
    ] {
        assert!(check_name(bad).is_err(), "{bad:?} 应该被拒");
    }
    assert!(check_name("新建文件夹").is_ok());
    assert!(check_name("a.b").is_ok());
}

#[test]
fn split_name_keeps_a_leading_dot_as_part_of_the_name() {
    assert_eq!(split_name("a.txt"), ("a".into(), "txt".into()));
    assert_eq!(split_name("新建文件夹"), ("新建文件夹".into(), "".into()));
    assert_eq!(split_name(".gitignore"), (".gitignore".into(), "".into()));
}

#[test]
fn create_folder_lands_and_suffixes_on_collision() {
    let d = scratch();
    let a = create_in(d.path(), "新建文件夹", "folder", None).unwrap();
    assert!(a.is_dir());
    let b = create_in(d.path(), "新建文件夹", "folder", None).unwrap();
    assert_eq!(b.file_name().unwrap().to_string_lossy(), "新建文件夹 (2)");
    assert!(b.is_dir());
}

#[test]
fn create_txt_does_not_double_the_extension() {
    let d = scratch();
    let a = create_in(d.path(), "简历", "txt", None).unwrap();
    let b = create_in(d.path(), "简历.txt", "txt", None).unwrap();
    assert_eq!(a.file_name().unwrap().to_string_lossy(), "简历.txt");
    assert_eq!(b.file_name().unwrap().to_string_lossy(), "简历 (2).txt");
    assert!(a.exists() && a.metadata().unwrap().len() == 0);
}

#[test]
fn create_lnk_without_a_target_is_an_error_not_a_placeholder() {
    let d = scratch();
    assert!(create_in(d.path(), "快捷方式", "lnk", None).is_err());
    assert!(create_in(d.path(), "快捷方式", "lnk", Some("   ")).is_err());
}

#[test]
fn create_rejects_an_unknown_kind() {
    let d = scratch();
    assert!(create_in(d.path(), "x", "zip", None).is_err());
}

#[test]
fn rename_moves_the_file_and_refuses_collisions() {
    let d = scratch();
    let a = d.path().join("a.txt");
    std::fs::write(&a, b"x").unwrap();
    std::fs::write(d.path().join("b.txt"), b"y").unwrap();

    let dest = rename_in(&a, "c.txt").unwrap();
    assert!(dest.exists() && !a.exists());

    assert!(rename_in(&dest, "b.txt").is_err());
    assert!(dest.exists());
}

#[test]
fn rename_rejects_a_name_with_a_separator() {
    let d = scratch();
    let a = d.path().join("a.txt");
    std::fs::write(&a, b"x").unwrap();
    assert!(rename_in(&a, r"sub\b.txt").is_err());
    assert!(a.exists());
}

#[test]
fn recycle_sends_the_item_to_the_bin() {
    // 唯一一个真的走 `SHFileOperationW` 的测试。代价是回收站里会留下带进程号的探针 ——
    // **不测它的话，那个「双 \0 结尾」的缓冲区就完全没有机器判据**。
    let pid = std::process::id();
    let d = scratch();

    let f = d.path().join(format!("desk-recycle-probe-{pid}.txt"));
    std::fs::write(&f, b"x").unwrap();
    recycle(&f).unwrap();
    assert!(!f.exists(), "文件应该已经进回收站");

    let sub = d.path().join(format!("desk-recycle-probe-dir-{pid}"));
    std::fs::create_dir(&sub).unwrap();
    recycle(&sub).unwrap();
    assert!(!sub.exists(), "目录也应该已经进回收站");
}

#[test]
fn recycle_reports_an_error_for_a_path_that_is_not_there() {
    let d = scratch();
    let ghost = d.path().join("不存在的东西.txt");
    assert!(recycle(&ghost).is_err());
}

#[test]
fn hdrop_layout_is_what_the_shell_expects() {
    let paths = vec![PathBuf::from(r"C:\a\b.txt"), PathBuf::from(r"C:\c")];
    let buf = hdrop_bytes(&paths);

    // buf[0..4]=pFiles（路径列表的起点偏移）；buf[16..20]=fWide（必须为真，否则系统按 ANSI 读）
    let off = u32::from_le_bytes(buf[0..4].try_into().unwrap()) as usize;
    assert_eq!(
        off,
        std::mem::size_of::<windows::Win32::UI::Shell::DROPFILES>()
    );
    assert_eq!(u32::from_le_bytes(buf[16..20].try_into().unwrap()), 1);

    let wide: Vec<u16> = buf[off..]
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    assert!(wide.len() >= 2);
    assert_eq!(&wide[wide.len() - 2..], &[0, 0]);

    let text = String::from_utf16_lossy(&wide[..wide.len() - 2]);
    assert_eq!(
        text.split('\0').collect::<Vec<_>>(),
        vec![r"C:\a\b.txt", r"C:\c"]
    );
}

#[test]
fn hdrop_of_one_path_is_still_double_terminated() {
    let buf = hdrop_bytes(&[PathBuf::from(r"C:\x")]);
    let off = u32::from_le_bytes(buf[0..4].try_into().unwrap()) as usize;
    let tail = &buf[buf.len() - 4..];
    assert_eq!(tail, &[0, 0, 0, 0]);
    assert!(off < buf.len());
}

#[test]
fn copy_into_walks_a_directory_tree() {
    let d = scratch();
    let src = d.path().join("src");
    std::fs::create_dir_all(src.join("inner")).unwrap();
    std::fs::write(src.join("a.txt"), b"a").unwrap();
    std::fs::write(src.join("inner").join("b.txt"), b"b").unwrap();

    let dest = d.path().join("dest");
    copy_into(&src, &dest).unwrap();
    assert_eq!(std::fs::read(dest.join("a.txt")).unwrap(), b"a");
    assert_eq!(
        std::fs::read(dest.join("inner").join("b.txt")).unwrap(),
        b"b"
    );
    assert!(src.join("a.txt").exists());
}

// ---- 真造 .lnk / .zip：各起一次 PowerShell，慢，但不碰真桌面 ----

#[test]
fn create_shortcut_writes_a_real_lnk() {
    let d = scratch();
    let target = d.path().join("目标文件夹");
    std::fs::create_dir(&target).unwrap();
    let lnk = d.path().join("指过去.lnk");

    create_shortcut(&target.to_string_lossy(), &lnk).unwrap();
    assert!(lnk.exists(), "WScript.Shell 应该造出一个 .lnk");
    assert!(lnk.metadata().unwrap().len() > 0);
}

#[test]
fn compress_produces_a_zip_next_to_the_item() {
    let d = scratch();
    let src = d.path().join("要压缩.txt");
    std::fs::write(&src, b"hello").unwrap();
    let zip = d.path().join("要压缩.zip");

    let script = format!(
        "$ErrorActionPreference='Stop';Compress-Archive -LiteralPath '{}' -DestinationPath '{}'",
        psq(&src.to_string_lossy()),
        psq(&zip.to_string_lossy())
    );
    run_ps(&script).unwrap();
    assert!(zip.exists());
    assert!(zip.metadata().unwrap().len() > 0);
}
