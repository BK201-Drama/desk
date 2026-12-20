//! desk-native library. Domain is copied from `src-tauri` and stripped of Tauri IPC.
//! Host / store / plugins land in later tasks. Do not import `tauri`.
//!
//! Copied command fns are unused until T5+ injects them; keep the warnings off
//! so domain compile stays the gate, not “who called fence_list yet”.
#![allow(dead_code)]

pub mod app;
pub mod domain;
pub mod glass;
pub mod host;
pub mod paths;
pub mod plugin;
pub mod store;

pub(crate) mod compat;
