use super::*;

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
    let raw = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64).unwrap();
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
    let legacy: serde_json::Value = serde_json::from_str(r#"{"apiKey":"crsr_x"}"#).unwrap();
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
