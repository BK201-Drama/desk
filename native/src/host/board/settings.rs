//! Settings hub overlay.
#![cfg(windows)]

use super::*;
pub(crate) enum VField {
    Status {
        label: String,
        lines: Vec<String>,
        ok: bool,
    },
    Secret {
        label: String,
        placeholder: String,
        hint1: String,
        hint2: Option<Vec<String>>,
        adopt: Option<String>,
    },
    Strings(Vec<(String, String, String)>),
}

pub(crate) fn paint_settings(
    ctx: &mut PaintCtx<'_>,
    css_w: i32,
    css_h: i32,
    tab: usize,
    draft: &str,
) {
    let contract = crate::plugin::contract::load();
    let t = ctx.board.overlay_t();
    fill_rect(
        ctx.frame,
        0,
        0,
        css_w,
        css_h,
        [14, 18, 24, (102.0 * t).round() as u8],
    );
    ctx.board.push_hit(Hit {
        x: 0,
        y: 0,
        w: css_w,
        h: css_h,
        action: Action::CloseOverlay,
    });
    let b = bp(ctx.frame);
    let pw = (css_w as f32 * 0.92).min(560.0);
    let px = (css_w as f32 - pw) * 0.5;
    let py = (css_h as f32 * 0.10).round();
    let title_px = 13.0f32;
    let title_lh = lh_of(ctx.frame, title_px, FACE_CODE);
    let close_px = 11.0f32;
    let close_lh = lh_of(ctx.frame, close_px, FACE_CODE);
    let close_w = measure_f(
        ctx.frame,
        &contract.settings.close,
        close_px,
        400,
        FACE_CODE,
        0.0,
    ) + 16.0
        + b * 2.0;
    let close_h = close_lh + 4.0 + b * 2.0;
    let head_content_h = title_lh.max(close_h);
    let head_h = 20.0 + head_content_h + b;

    let nav_w = 132.0f32;
    let main_x = px + b + nav_w;
    let main_w = pw - b * 2.0 - nav_w;
    let content_x = main_x + 14.0;
    let content_w = main_w - 28.0;
    let label_px = 11.0f32;
    let label_lh = lh_of(ctx.frame, label_px, FACE_CODE);
    let hint_px = 11.0f32;
    let hint_lh = hint_px * 1.4;
    let input_px = 12.0f32;
    let input_lh = lh_of(ctx.frame, input_px, FACE_CODE);
    let input_h = input_lh + 14.0 + b * 2.0;
    let btn_px = 12.0f32;
    let btn_lh = lh_of(ctx.frame, btn_px, FACE_CODE);
    let btn_h0 = btn_lh + 12.0;
    let btn_hb = btn_lh + 12.0 + b * 2.0;
    let status_px = 12.0f32;
    let status_lh = status_px * 1.5;
    let sec_title_px = 13.0f32;
    let sec_title_lh = lh_of(ctx.frame, sec_title_px, FACE_CODE);

    let items: Vec<(String, String)> = contract
        .settings
        .nav
        .iter()
        .map(|n| (n.plugin_id.clone(), n.title.clone()))
        .collect();
    let tab = if items.is_empty() {
        0
    } else {
        tab.min(items.len() - 1)
    };

    // ContributionBody order: statuses, secrets, strings (grouped).
    let mut views: Vec<VField> = Vec::new();
    if let Some(nav_item) = items
        .get(tab)
        .and_then(|(id, _)| contract.settings.nav.iter().find(|n| &n.plugin_id == id))
    {
        let plugin_id = nav_item.plugin_id.as_str();
        for field in nav_item.fields.iter().filter(|f| f.kind == "status") {
            let (msg, ok) = if plugin_id == "multica" && field.id == "config" {
                let exists = dirs::home_dir()
                    .map(|h| h.join(".multica").join("config.json").exists())
                    .unwrap_or(false);
                (
                    if exists {
                        "已找到 ~/.multica/config.json".to_string()
                    } else {
                        "未找到 ~/.multica/config.json".to_string()
                    },
                    exists,
                )
            } else if let Some(m) = ctx.data.multica.as_ref() {
                (
                    if let Some(err) = m.error.as_ref() {
                        format!("无法检测：{err}")
                    } else {
                        "已连接".to_string()
                    },
                    m.error.is_none(),
                )
            } else {
                ("检测中…".to_string(), true)
            };
            let lines = wrap_lines(ctx.frame, &msg, status_px, 400, FACE_CODE, 0.0, content_w);
            views.push(VField::Status {
                label: field.label.clone(),
                lines,
                ok,
            });
        }
        for field in nav_item.fields.iter().filter(|f| f.kind == "secret") {
            let configured = plugin_id == "github" && ctx.board.github_configured;
            let hint1 = if configured {
                "状态：已配置（不显示明文）"
            } else {
                "状态：未配置"
            }
            .to_string();
            let hint2_raw: Option<&str> = match plugin_id {
                "github" if configured => Some("来源：desk 设置文件（github.json）"),
                "github" => Some("来源：未找到 github.json"),
                "multica" if configured => {
                    Some("写入目标：~/.multica/config.json（与 Multica 应用共用）")
                }
                "multica" => Some("未配置；保存后会写入 ~/.multica/config.json"),
                _ => None,
            };
            let hint2 = hint2_raw
                .map(|s| wrap_lines(ctx.frame, s, hint_px, 400, FACE_CODE, 0.0, content_w));
            let placeholder = match plugin_id {
                "github" => "ghp_… 或 github_pat_…",
                "multica" => "粘贴 Multica token",
                _ => "",
            }
            .to_string();
            let adopt = if plugin_id == "github" {
                Some("把现有 Token 收进设置".to_string())
            } else {
                None
            };
            views.push(VField::Secret {
                label: field.label.clone(),
                placeholder,
                hint1,
                hint2,
                adopt,
            });
        }
        let mut strings: Vec<(String, String, String)> = Vec::new();
        for field in nav_item.fields.iter().filter(|f| f.kind == "string") {
            let placeholder = match (plugin_id, field.id.as_str()) {
                ("stock", "code1") => "例：1.518880（沪市）",
                ("stock", "code2") => "例：0.000066（深市）",
                ("stock", "code3") => "例：1.605378",
                ("weather-brief", "city") => "Shanghai",
                _ => "",
            };
            strings.push((
                field.label.clone(),
                placeholder.to_string(),
                field.id.clone(),
            ));
        }
        if !strings.is_empty() {
            views.push(VField::Strings(strings));
        }
    }

    let mut content_h = 0.0f32;
    if views.is_empty() {
        content_h += hint_lh;
    }
    for v in &views {
        match v {
            VField::Status { lines, .. } => {
                content_h += label_lh + 6.0 + lines.len() as f32 * status_lh + 16.0;
            }
            VField::Secret { hint2, adopt, .. } => {
                let mut h = label_lh + 6.0 + hint_lh + 8.0;
                if let Some(l) = hint2 {
                    h += l.len() as f32 * hint_lh + 8.0;
                }
                h += input_h + 8.0;
                let actions_h = if adopt.is_some() { btn_hb } else { btn_h0 };
                h += actions_h + 16.0;
                content_h += h;
            }
            VField::Strings(fields) => {
                for _ in fields {
                    content_h += label_lh + 6.0 + input_h + 16.0;
                }
                content_h += 4.0 + btn_h0;
            }
        }
    }
    let main_h = 12.0 + sec_title_lh + 12.0 + content_h + 16.0;
    // .settings-hub-body { min-height: 240px; max-height: calc(78vh - 48px) }
    let max_body = ((css_h as f32) * 0.78 - 48.0).max(240.0);
    let body_h = main_h.max(240.0).min(max_body);
    let ph = b * 2.0 + head_h + body_h;

    fill_box(ctx.frame, px, py, pw, ph, 10.0, [248, 250, 252, 245]);
    box_border(ctx.frame, px, py, pw, ph, 10.0, [26, 35, 50, 41], false);
    ctx.board.push_hit(Hit {
        x: px.round() as i32,
        y: py.round() as i32,
        w: pw.round() as i32,
        h: ph.round() as i32,
        action: Action::Noop,
    });

    let head_top = py + b + 10.0;
    let title_y = head_top + (head_content_h - title_lh) * 0.5;
    txt(
        ctx.frame,
        px + b + 14.0,
        title_y,
        pw - 40.0,
        &contract.settings.title,
        INK,
        13.0,
        600,
        FACE_CODE,
        A_LEFT,
        0.0,
        None,
    );
    let cx0 = px + pw - b - 14.0 - close_w;
    let cy0 = head_top + (head_content_h - close_h) * 0.5;
    box_border(
        ctx.frame,
        cx0,
        cy0,
        close_w,
        close_h,
        6.0,
        [26, 35, 50, 38],
        false,
    );
    txt_vc(
        ctx.frame,
        cx0,
        cy0,
        close_w,
        close_h,
        &contract.settings.close,
        [26, 35, 50, 191],
        11.0,
        400,
        FACE_CODE,
        A_CENTER,
        0.0,
    );
    ctx.board.push_hit(Hit {
        x: cx0.round() as i32,
        y: cy0.round() as i32,
        w: close_w.round() as i32,
        h: close_h.round() as i32,
        action: Action::CloseOverlay,
    });
    let body_top = py + b + head_h;
    fill_box(
        ctx.frame,
        px + b,
        body_top - b,
        pw - b * 2.0,
        b,
        0.0,
        [26, 35, 50, 26],
    );

    if items.is_empty() {
        ctx.board.settings_nav_rect = None;
        ctx.board.settings_main_rect = None;
        ctx.board.settings_nav_max = 0.0;
        ctx.board.settings_main_max = 0.0;
        txt(
            ctx.frame,
            content_x,
            body_top + 12.0,
            content_w,
            "暂无可配置项",
            [26, 35, 50, 140],
            hint_px,
            400,
            FACE_CODE,
            A_LEFT,
            0.0,
            None,
        );
        return;
    }

    nav::paint_settings_nav(
        ctx,
        &items,
        &views,
        tab,
        draft,
        px,
        b,
        nav_w,
        main_x,
        main_w,
        body_top,
        body_h,
        main_h,
        content_x,
        content_w,
        label_px,
        label_lh,
        status_px,
        status_lh,
        hint_px,
        hint_lh,
        input_h,
        input_px,
        btn_px,
        btn_h0,
        btn_hb,
        sec_title_px,
        sec_title_lh,
    );
}

pub(crate) mod fields;
pub(crate) mod nav;
