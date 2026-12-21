use super::*;

use super::{
    exit_skips_shell_refresh, flag_exists_at, hide_icons_from_dword, set_flag_at, RefreshMode,
};

// ── 关机路径契约 ──────────────────────────────────────────────────────

#[test]
fn exit_path_must_skip_shell_refresh() {
    assert!(exit_skips_shell_refresh(RefreshMode::None));
    assert!(!exit_skips_shell_refresh(RefreshMode::Full));
}

#[test]
fn dword_zero_means_visible() {
    assert!(!hide_icons_from_dword(0));
    assert!(hide_icons_from_dword(1));
    assert!(hide_icons_from_dword(2));
}

// ── 优先级（#4）────────────────────────────────────────────────────────
// 把两个 `if` 调个位置 → 这里必红。

/// 输入空间就是 `flag × owned` 这 4 种（注册表不是参数，见 `classify` 的注释）。
#[test]
fn classify_covers_all_inputs() {
    use super::{classify, HideIntent::*};
    assert_eq!(classify(true, true), UserWantsVisible);
    assert_eq!(classify(true, false), UserWantsVisible);
    assert_eq!(classify(false, true), OwnedByUs);
    assert_eq!(classify(false, false), Unclaimed);
}

/// **标志文件优先**：`owned` 是过期的 true 时也必须让位，否则逃生口就是失效的。
#[test]
fn flag_beats_ownership() {
    use super::{classify, HideIntent};
    for owned in [true, false] {
        assert_eq!(
            classify(true, owned),
            HideIntent::UserWantsVisible,
            "标志文件在时必须压过 owned={owned}"
        );
    }
}

/// `may_hide()` 那条窄路径不许和完整 `classify` 漂移 —— 两个入口读的是同一份状态。
#[test]
fn narrow_path_matches_full_classify() {
    use super::{classify, flag_allows_hiding};
    for flag in [true, false] {
        for owned in [true, false] {
            assert_eq!(
                flag_allows_hiding(flag),
                classify(flag, owned).allows_hiding(),
                "flag={flag} owned={owned} 时两个入口结论不一致"
            );
        }
    }
}

/// `apply_user_choice` 写完之后的 flag/owned 必须落在同一个「有主」结论上：
/// visible=true → UserWantsVisible；visible=false → OwnedByUs。
#[test]
fn user_choice_lands_in_a_claimed_state() {
    use super::{classify, HideIntent};
    for visible in [true, false] {
        let after = classify(visible, !visible);
        assert_ne!(
            after,
            HideIntent::Unclaimed,
            "visible={visible} 写完之后不该是无人认领态"
        );
        assert_eq!(after.allows_hiding(), !visible);
    }
}

/// 逃生口标志的读写契约。全程只碰临时目录，不碰真实的 icons-visible。
#[test]
fn flag_round_trip() {
    let dir = std::env::temp_dir().join(format!("desk-flag-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let p = dir.join("nested").join("icons-visible");

    // 缺省 = 没要求（连父目录都不存在时也必须安全返回 false）
    assert!(!flag_exists_at(&p));
    // 置位要顺手建父目录，否则首次点击会失败
    set_flag_at(&p, true).expect("set true");
    assert!(flag_exists_at(&p));
    set_flag_at(&p, false).expect("set false");
    assert!(!flag_exists_at(&p));
    // 幂等：重复清一个不存在的标志不算错
    set_flag_at(&p, false).expect("clear twice");

    let _ = std::fs::remove_dir_all(&dir);
}
