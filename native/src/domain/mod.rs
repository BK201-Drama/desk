//! Domain IO and workers. Plugins must not `use crate::store` from here.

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
mod sys_census;
pub mod sys_res;
pub mod wallpaper;
