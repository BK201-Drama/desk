//! Layout presets. Single copy of MAX_SCHEMES / coder disabled lists.

pub const MAX_SCHEMES: usize = 3;

pub use super::coder_disabled;

pub fn minimal_disabled() -> Vec<String> {
    vec![
        "github".into(),
        "token-capsule".into(),
        "multica".into(),
        "remind".into(),
        "hello".into(),
        "ops-hud".into(),
        "event-tape".into(),
        "qq-music".into(),
        "stock".into(),
        "sys-res".into(),
        "weather-brief".into(),
        "desk-tidy".into(),
        "leetcode-daily".into(),
    ]
}

pub fn fence_only_disabled() -> Vec<String> {
    vec![
        "clock".into(),
        "github".into(),
        "token-capsule".into(),
        "multica".into(),
        "remind".into(),
        "hello".into(),
        "ops-hud".into(),
        "event-tape".into(),
        "qq-music".into(),
        "stock".into(),
        "sys-res".into(),
        "weather-brief".into(),
        "desk-tidy".into(),
        "leetcode-daily".into(),
    ]
}
