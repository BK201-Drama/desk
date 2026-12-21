//! desk native shell. Direct2D board; no WebView / Tauri.

pub mod app;
pub mod domain;
pub mod glass;
pub mod host;
pub mod paths;
pub mod plugin;
pub mod store;
pub mod ux_css;
#[cfg(windows)]
pub mod ux_pixel;

pub(crate) mod compat;
