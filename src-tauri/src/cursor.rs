//! Cursor 用量：从本机 state.vscdb 读会话 token，再打 Dashboard API。
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CursorUsage {
    pub ok: bool,
    pub remaining_pct: f64,
    pub used_pct: f64,
    /// Cursor Models（auto / Composer 等）
    pub auto_pct_used: f64,
    /// Other Models（API / named）
    pub api_pct_used: f64,
    pub included_limit_usd: f64,
    pub included_used_usd: f64,
    pub included_remaining_usd: f64,
    pub total_spend_usd: f64,
    pub message: String,
    pub auto_message: String,
    pub api_message: String,
    pub billing_cycle_end_ms: Option<i64>,
    pub hit_limit: bool,
    pub hint: String,
}

fn empty(hint: impl Into<String>) -> CursorUsage {
    CursorUsage {
        ok: false,
        remaining_pct: 0.0,
        used_pct: 0.0,
        auto_pct_used: 0.0,
        api_pct_used: 0.0,
        included_limit_usd: 0.0,
        included_used_usd: 0.0,
        included_remaining_usd: 0.0,
        total_spend_usd: 0.0,
        message: String::new(),
        auto_message: String::new(),
        api_message: String::new(),
        billing_cycle_end_ms: None,
        hit_limit: false,
        hint: hint.into(),
    }
}

fn roaming_cli_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("cursor"))
}

fn roaming_cli_auth() -> Option<PathBuf> {
    Some(roaming_cli_dir()?.join("auth.json"))
}

fn load_cli_api_key() -> Option<String> {
    let text = fs::read_to_string(roaming_cli_auth()?).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let key = v.get("apiKey")?.as_str()?.trim();
    if key.starts_with("crsr_") {
        Some(key.to_string())
    } else {
        None
    }
}

/// Cursor CLI ≥2026.11 把登录放进 `%APPDATA%\cursor\auth.dpapi`，
/// `auth.json` 只剩 `{"storedIn":"os-secret-store"}`。不读 DPAPI 就永远拿不到 JWT，
/// 只能 401 后回退到过期的 `cursor-cache.json`。
fn load_cli_dpapi_access_token() -> Option<String> {
    #[cfg(windows)]
    {
        let dir = roaming_cli_dir()?;
        let marker: Value = serde_json::from_str(&fs::read_to_string(dir.join("auth.json")).ok()?).ok()?;
        if marker.get("storedIn").and_then(|x| x.as_str()) != Some("os-secret-store") {
            return None;
        }
        let file: Value =
            serde_json::from_str(&fs::read_to_string(dir.join("auth.dpapi")).ok()?).ok()?;
        if file.get("version").and_then(|x| x.as_i64()) != Some(1) {
            return None;
        }
        let b64 = file.get("dpapi")?.as_str()?;
        let cipher = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64).ok()?;
        let plain = dpapi_unprotect(&cipher)?;
        let creds: Value = serde_json::from_slice(&plain).ok()?;
        let token = creds
            .get("accessToken")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())?;
        Some(token.to_string())
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
fn dpapi_unprotect(cipher: &[u8]) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::LocalFree;
    use windows::Win32::Security::Cryptography::{CryptUnprotectData, CRYPT_INTEGER_BLOB};

    if cipher.is_empty() {
        return None;
    }
    unsafe {
        let mut input = CRYPT_INTEGER_BLOB {
            cbData: cipher.len() as u32,
            pbData: cipher.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        CryptUnprotectData(&mut input, None, None, None, None, 0, &mut output).ok()?;
        if output.pbData.is_null() || output.cbData == 0 {
            return None;
        }
        let bytes =
            std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(windows::Win32::Foundation::HLOCAL(output.pbData as *mut _));
        Some(bytes)
    }
}

async fn exchange_cli_token(client: &reqwest::Client, api_key: &str) -> Result<String, String> {
    let res = client
        .post("https://api2.cursor.sh/auth/exchange_user_api_key")
        .header("Authorization", format!("Bearer {api_key}"))
        .header("Content-Type", "application/json")
        .body("{}")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("exchange {}", res.status()));
    }
    let v: Value = res.json().await.map_err(|e| e.to_string())?;
    v.get("accessToken")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .ok_or_else(|| "exchange missing accessToken".into())
}

fn state_db_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| {
        d.join("Cursor")
            .join("User")
            .join("globalStorage")
            .join("state.vscdb")
    })
}

/// Windows 上 URI/`\\?\` 路径容易炸，统一复制到 temp 再普通打开。
fn read_access_token(db: &Path) -> Result<String, String> {
    let tmp_dir = std::env::temp_dir().join(format!("desk-cursor-{}", std::process::id()));
    fs::create_dir_all(&tmp_dir).map_err(|e| format!("temp dir: {e}"))?;
    let tmp = tmp_dir.join("state.vscdb");

    fs::copy(db, &tmp).map_err(|e| format!("copy state.vscdb: {e}"))?;
    // WAL 模式下尽量带上 sidecar，避免只读到半截
    for suffix in ["-wal", "-shm"] {
        let src = PathBuf::from(format!("{}{suffix}", db.display()));
        if src.exists() {
            let dst = PathBuf::from(format!("{}{suffix}", tmp.display()));
            let _ = fs::copy(&src, &dst);
        }
    }

    let result = (|| -> Result<String, String> {
        let conn = Connection::open(&tmp).map_err(|e| format!("open state.vscdb: {e}"))?;
        let val: String = conn
            .query_row(
                "SELECT value FROM ItemTable WHERE key = ?1",
                ["cursorAuth/accessToken"],
                |row| {
                    row.get::<_, String>(0).or_else(|_| {
                        let b: Vec<u8> = row.get(0)?;
                        Ok(String::from_utf8_lossy(&b).into_owned())
                    })
                },
            )
            .map_err(|_| "未找到 cursorAuth/accessToken（请先登录 Cursor）".to_string())?;
        let s = val.trim().trim_matches('"').to_string();
        if s.is_empty() {
            return Err("accessToken 为空".into());
        }
        Ok(s)
    })();

    let _ = fs::remove_dir_all(&tmp_dir);
    result
}

fn cents_to_usd(v: &Value) -> f64 {
    v.as_f64()
        .or_else(|| v.as_i64().map(|n| n as f64))
        .unwrap_or(0.0)
        / 100.0
}

fn parse_ms(v: &Value) -> Option<i64> {
    if let Some(n) = v.as_i64() {
        return Some(n);
    }
    v.as_str()?.parse().ok()
}

fn map_usage(v: Value) -> CursorUsage {
    let plan = v.get("planUsage").cloned().unwrap_or(Value::Null);
    let used_pct = plan
        .get("totalPercentUsed")
        .and_then(|x| x.as_f64())
        .unwrap_or(0.0)
        .clamp(0.0, 999.0);
    let auto_pct = plan
        .get("autoPercentUsed")
        .and_then(|x| x.as_f64())
        .unwrap_or(used_pct)
        .clamp(0.0, 999.0);
    let api_pct = plan
        .get("apiPercentUsed")
        .and_then(|x| x.as_f64())
        .unwrap_or(0.0)
        .clamp(0.0, 999.0);
    let remaining_pct = (100.0 - used_pct).clamp(0.0, 100.0);
    let limit_usd = cents_to_usd(plan.get("limit").unwrap_or(&Value::Null));
    let included_used = cents_to_usd(plan.get("includedSpend").unwrap_or(&Value::Null));
    let total_spend = cents_to_usd(plan.get("totalSpend").unwrap_or(&Value::Null));
    let included_remaining = (limit_usd - included_used).max(0.0);
    let auto_message = v
        .get("autoModelSelectedDisplayMessage")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let api_message = v
        .get("namedModelSelectedDisplayMessage")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let msg = if !auto_message.is_empty() {
        auto_message.clone()
    } else {
        v.get("displayMessage")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string()
    };
    let hit = v
        .get("displayMessage")
        .and_then(|x| x.as_str())
        .map(|s| s.to_ascii_lowercase().contains("limit"))
        .unwrap_or(false)
        || used_pct >= 100.0
        || auto_pct >= 100.0
        || included_remaining <= 0.0 && limit_usd > 0.0;

    CursorUsage {
        ok: true,
        remaining_pct,
        used_pct,
        auto_pct_used: auto_pct,
        api_pct_used: api_pct,
        included_limit_usd: limit_usd,
        included_used_usd: included_used,
        included_remaining_usd: included_remaining,
        total_spend_usd: total_spend,
        message: msg,
        auto_message,
        api_message,
        billing_cycle_end_ms: parse_ms(v.get("billingCycleEnd").unwrap_or(&Value::Null)),
        hit_limit: hit,
        hint: String::new(),
    }
}

#[tauri::command]
pub fn cursor_cached() -> Option<CursorUsage> {
    load_cache().filter(|c| c.ok)
}

#[tauri::command]
pub async fn cursor_usage() -> Result<CursorUsage, String> {
    let db = state_db_path().ok_or_else(|| "找不到 Cursor 配置目录".to_string())?;
    if !db.exists() {
        if let Some(c) = load_cache().filter(|c| c.ok) {
            return Ok(c);
        }
        return Ok(empty("未检测到 Cursor（缺 state.vscdb）"));
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .user_agent("desk-cursor-capsule/0.1")
        .build()
        .map_err(|e| e.to_string())?;

    // 鉴权优先级：
    // 1) CLI auth.dpapi 里的 JWT（Windows os-secret-store）
    // 2) 明文 auth.json 的 crsr_ key → exchange
    // 3) IDE state.vscdb（常是 cursor-safe-storage 密文 / 非 JWT，容易 401）
    let token = if let Some(token) = load_cli_dpapi_access_token() {
        token
    } else if let Some(api_key) = load_cli_api_key() {
        match exchange_cli_token(&client, &api_key).await {
            Ok(token) => token,
            Err(e) => match read_access_token(&db) {
                Ok(token) => token,
                Err(_) => {
                    if let Some(c) = load_cache().filter(|c| c.ok) {
                        return Ok(c);
                    }
                    return Ok(empty(e));
                }
            },
        }
    } else {
        match read_access_token(&db) {
            Ok(token) => token,
            Err(e) => {
                if let Some(c) = load_cache().filter(|c| c.ok) {
                    return Ok(c);
                }
                return Ok(empty(e));
            }
        }
    };

    let res = client
        .post("https://api2.cursor.sh/aiserver.v1.DashboardService/GetCurrentPeriodUsage")
        .header("Authorization", format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .header("Connect-Protocol-Version", "1")
        .body("{}")
        .send()
        .await
        .map_err(|e| e.to_string())?;

    let status = res.status();
    let text = res.text().await.map_err(|e| e.to_string())?;
    if status.as_u16() == 401 || status.as_u16() == 403 {
        if let Some(c) = load_cache().filter(|c| c.ok) {
            return Ok(c);
        }
        return Ok(empty("暂时没有新的用量数据"));
    }
    if !status.is_success() {
        if let Some(c) = load_cache().filter(|c| c.ok) {
            return Ok(c);
        }
        return Ok(empty(format!("Cursor API {status}")));
    }
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let usage = map_usage(v);
    if usage.ok {
        let _ = save_cache(&usage);
    }
    Ok(usage)
}

fn cache_path() -> Result<PathBuf, String> {
    Ok(crate::paths::app_data_dir()?.join("cursor-cache.json"))
}

fn load_cache() -> Option<CursorUsage> {
    let s = fs::read_to_string(cache_path().ok()?).ok()?;
    serde_json::from_str(&s).ok()
}

fn save_cache(usage: &CursorUsage) -> Result<(), String> {
    let p = cache_path()?;
    let s = serde_json::to_string_pretty(usage).map_err(|e| e.to_string())?;
    fs::write(p, s).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn auth_dpapi_file_shape_is_version1_base64() {
        let sample = serde_json::json!({
            "version": 1,
            "dpapi": base64::Engine::encode(
                &base64::engine::general_purpose::STANDARD,
                b"not-real-cipher"
            ),
        });
        assert_eq!(sample.get("version").and_then(|x| x.as_i64()), Some(1));
        let b64 = sample.get("dpapi").and_then(|x| x.as_str()).unwrap();
        let raw =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64).unwrap();
        assert_eq!(raw, b"not-real-cipher");
    }

    #[test]
    fn os_secret_store_marker_is_exact() {
        let marker: serde_json::Value =
            serde_json::from_str(r#"{"storedIn":"os-secret-store"}"#).unwrap();
        assert_eq!(
            marker.get("storedIn").and_then(|x| x.as_str()),
            Some("os-secret-store")
        );
        let legacy: serde_json::Value =
            serde_json::from_str(r#"{"apiKey":"crsr_x"}"#).unwrap();
        assert_ne!(
            legacy.get("storedIn").and_then(|x| x.as_str()),
            Some("os-secret-store")
        );
    }

    /// 真机：本机已 `agent` 登录时，应能从 auth.dpapi 解出 JWT。
    #[test]
    #[ignore]
    fn real_dpapi_reads_jwt_access_token() {
        let token = super::load_cli_dpapi_access_token().expect("auth.dpapi JWT");
        assert!(
            token.starts_with("eyJ"),
            "expected JWT, got prefix {:?}",
            &token[..token.len().min(8)]
        );
    }
}
