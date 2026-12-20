//! Domain copied from `src-tauri/src`. May do IO and spawn threads.
//! Plugins must not `use crate::store` from here.

pub mod cursor;
pub mod desk_tidy;
pub mod fence;
pub mod github;
pub mod leetcode;
pub mod multica;
pub mod proc;
pub mod qqmusic;
pub mod recent;
pub mod remind;
pub mod stock;
pub mod sys_res;
pub mod wallpaper;
