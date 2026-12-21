//! GitHub live panel: profile, contribution wall, pins, languages.

use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GithubPinDto {
    pub repo: String,
    pub desc: String,
    pub lang: String,
    pub lang_name: String,
    pub stars: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GithubLangDto {
    pub name: String,
    pub pct: u32,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct ContribCellDto {
    pub date: String,
    pub count: u32,
    pub level: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GithubSnapshotDto {
    pub login: String,
    pub name: String,
    pub bio: String,
    pub avatar_url: String,
    pub streak: u32,
    pub year_total: u32,
    /// Weeks left→right (old→new, last column = this week). Each column: Sun..Sat top→bottom.
    pub weeks: Vec<Vec<u8>>,
    /// Flat grid cells in render order (column-major weeks × Sun..Sat rows).
    #[serde(default)]
    pub contrib_cells: Vec<ContribCellDto>,
    /// Cache/schema version for contribution grid layout.
    #[serde(default)]
    pub contrib_layout: u32,
    pub pins: Vec<GithubPinDto>,
    pub langs: Vec<GithubLangDto>,
    pub cached: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct GithubConfig {
    token: Option<String>,
}

fn config_path() -> Result<PathBuf, String> {
    Ok(crate::paths::app_data_dir()?.join("github.json"))
}

fn cache_path() -> Result<PathBuf, String> {
    Ok(crate::paths::app_data_dir()?.join("github-cache.json"))
}

fn load_config() -> GithubConfig {
    let Ok(p) = config_path() else {
        return GithubConfig::default();
    };
    let Ok(s) = fs::read_to_string(p) else {
        return GithubConfig::default();
    };
    serde_json::from_str(&s).unwrap_or_default()
}

fn save_cache(snap: &GithubSnapshotDto) -> Result<(), String> {
    let p = cache_path()?;
    let s = serde_json::to_string_pretty(snap).map_err(|e| e.to_string())?;
    fs::write(p, s).map_err(|e| e.to_string())
}

fn load_cache() -> Option<GithubSnapshotDto> {
    let p = cache_path().ok()?;
    let s = fs::read_to_string(p).ok()?;
    let snap: GithubSnapshotDto = serde_json::from_str(&s).ok()?;
    if snap.contrib_layout != CONTRIB_LAYOUT {
        return None;
    }
    Some(snap)
}

fn resolve_token() -> Result<String, String> {
    if let Some(t) = load_config().token {
        let t = t.trim().to_string();
        if !t.is_empty() {
            return Ok(t);
        }
    }
    for key in ["GITHUB_TOKEN", "GH_TOKEN"] {
        if let Ok(t) = std::env::var(key) {
            let t = t.trim().to_string();
            if !t.is_empty() {
                return Ok(t);
            }
        }
    }
    let output = crate::domain::proc::command("gh")
        .args(["auth", "token"])
        .output();

    match output {
        Ok(o) if o.status.success() => {
            let t = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if t.is_empty() {
                Err("gh auth token returned empty".into())
            } else {
                Ok(t)
            }
        }
        Ok(o) => Err(format!(
            "gh auth token failed: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        Err(e) => Err(format!(
            "no GitHub token: set %LOCALAPPDATA%\\desk\\github.json or install gh ({e})"
        )),
    }
}

mod contrib;
mod fetch;

pub(crate) use contrib::*;
use fetch::*;

/// Save personal token to `%LOCALAPPDATA%/desk/github.json`.
pub fn github_set_token(token: String) -> Result<(), String> {
    let token = token.trim().to_string();
    if token.is_empty() {
        return Err("empty token".into());
    }
    let cfg = GithubConfig { token: Some(token) };
    let p = config_path()?;
    let s = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
    fs::write(p, s).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize)]
pub struct GithubTokenStatusDto {
    pub configured: bool,
    /// `file` | `env` | `gh` | null
    pub source: Option<String>,
    /// 是否已写入 desk 的 github.json（设置中心口径）
    pub in_settings_file: bool,
}

fn token_source_label() -> GithubTokenStatusDto {
    let file_token = load_config()
        .token
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());
    if file_token.is_some() {
        return GithubTokenStatusDto {
            configured: true,
            source: Some("file".into()),
            in_settings_file: true,
        };
    }
    for key in ["GITHUB_TOKEN", "GH_TOKEN"] {
        if let Ok(t) = std::env::var(key) {
            if !t.trim().is_empty() {
                return GithubTokenStatusDto {
                    configured: true,
                    source: Some("env".into()),
                    in_settings_file: false,
                };
            }
        }
    }
    let output = crate::domain::proc::command("gh")
        .args(["auth", "token"])
        .output();
    if let Ok(o) = output {
        if o.status.success() {
            let t = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if !t.is_empty() {
                return GithubTokenStatusDto {
                    configured: true,
                    source: Some("gh".into()),
                    in_settings_file: false,
                };
            }
        }
    }
    GithubTokenStatusDto {
        configured: false,
        source: None,
        in_settings_file: false,
    }
}

pub fn github_token_status() -> GithubTokenStatusDto {
    token_source_label()
}

/// 把当前 resolve 得到的 token（gh / env / 已有文件）写入 `github.json`，收进设置口径。
pub fn github_adopt_current_token() -> Result<GithubTokenStatusDto, String> {
    let token = resolve_token()?;
    github_set_token(token)?;
    Ok(token_source_label())
}

/// 冷启动用：只读本地 cache，不触网、不跑 `gh auth`。
pub fn github_cached() -> Option<GithubSnapshotDto> {
    let mut c = load_cache()?;
    c.cached = true;
    Some(c)
}

/// Fetch live GitHub snapshot; on failure return last cache if any.
pub async fn github_snapshot() -> Result<GithubSnapshotDto, String> {
    let token = match crate::compat::spawn_blocking(resolve_token)
        .await
        .map_err(|e| e.to_string())?
    {
        Ok(t) => t,
        Err(e) => {
            if let Some(mut c) = load_cache() {
                c.cached = true;
                c.error = Some(e);
                return Ok(c);
            }
            return Err(e);
        }
    };

    match fetch_snapshot(&token).await {
        Ok(snap) => {
            let _ = save_cache(&snap);
            Ok(snap)
        }
        Err(e) => {
            if let Some(mut c) = load_cache() {
                c.cached = true;
                c.error = Some(e);
                Ok(c)
            } else {
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests;
