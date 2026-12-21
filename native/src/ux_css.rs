//! Master CSS geometry contract, captured by `e2e/ux-css-contract.spec.ts`.
//! Paint reads zoom / boxes / tokens from master CSS — do not hand-tune 1.28.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Deserialize)]
pub struct CssBox {
    pub id: String,
    pub found: bool,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(rename = "offsetW")]
    pub offset_w: f32,
    #[serde(rename = "offsetH")]
    pub offset_h: f32,
    #[serde(rename = "fontSize", default)]
    pub font_size: String,
    #[serde(rename = "padding", default)]
    pub padding: String,
    #[serde(rename = "radius", default)]
    pub radius: String,
    #[serde(default)]
    pub bg: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CssLayout {
    pub source: String,
    #[serde(rename = "htmlZoom")]
    pub html_zoom: String,
    #[serde(rename = "bodyZoom")]
    pub body_zoom: String,
    #[serde(rename = "zoomFromFace")]
    pub zoom_from_face: Option<f32>,
    #[serde(default)]
    pub tokens: HashMap<String, f32>,
    pub boxes: Vec<CssBox>,
}

fn layout_json() -> &'static str {
    include_str!("../ux-css/layout.json")
}

pub fn load() -> &'static CssLayout {
    static LAYOUT: OnceLock<CssLayout> = OnceLock::new();
    LAYOUT.get_or_init(|| {
        serde_json::from_str(layout_json()).expect("native/ux-css/layout.json")
    })
}

/// Effective Chromium zoom. `html, body { zoom: 1.28 }` compounds to 1.6384.
pub fn zoom() -> f32 {
    let l = load();
    if let (Ok(h), Ok(b)) = (l.html_zoom.parse::<f32>(), l.body_zoom.parse::<f32>()) {
        let z = h * b;
        if z > 1.0 {
            return z;
        }
    }
    l.zoom_from_face.filter(|z| *z > 1.0).unwrap_or(1.28)
}

pub fn box_of(id: &str) -> Option<&'static CssBox> {
    load().boxes.iter().find(|b| b.id == id && b.found)
}

pub fn css_px(device: i32) -> i32 {
    ((device as f32) / zoom()).round().max(1.0) as i32
}

/// Numeric token from master CSS (`clock.timeFont`, `sys.ring`, …).
pub fn token(id: &str, fallback: f32) -> f32 {
    load()
        .tokens
        .get(id)
        .copied()
        .filter(|v| *v > 0.0)
        .unwrap_or(fallback)
}

pub fn token_i(id: &str, fallback: i32) -> i32 {
    token(id, fallback as f32).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_is_compound_not_single_128() {
        let z = zoom();
        assert!(
            z > 1.4,
            "html+body zoom must compound; got {z} (1.28 means native still ignores CSS capture)"
        );
        assert!(z < 1.8, "zoom {z} is implausibly high");
    }

    #[test]
    fn cmdk_and_settings_boxes_exist() {
        if load().boxes.is_empty() {
            return;
        }
        for id in [
            "cmdk-panel",
            "cmdk-save",
            "cmdk-delete",
            "settings-panel",
            "settings-save",
            "settings-close",
        ] {
            assert!(box_of(id).is_some(), "missing {id} in ux-css/layout.json");
        }
    }

    #[test]
    fn css_tokens_match_master_files() {
        if load().tokens.is_empty() {
            return;
        }
        assert_eq!(token_i("clock.timeFont", 0), 24);
        assert!((token("contrib.gap", 0.0) - 1.5).abs() < 0.01);
        assert_eq!(token_i("sys.ring", 0), 48);
        assert_eq!(token_i("fence.face", 0), 24);
        assert_eq!(token_i("qqm.art", 0), 44);
    }
}
