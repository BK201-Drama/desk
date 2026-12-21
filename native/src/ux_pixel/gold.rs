#![cfg(windows)]

use super::*;

pub fn capture_gold() -> Result<PathBuf, String> {
    let live = live_hwnd()?;
    let dir = gold_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    send_escape();
    sleep_ms(200);
    let board = capture_hwnd(live.hwnd)?;
    let board_path = dir.join("board.png");
    board.save(&board_path).map_err(|e| e.to_string())?;

    send_open_cmdk();
    sleep_ms(450);
    let cmdk = capture_hwnd(live.hwnd)?;
    let cmdk_path = dir.join("cmdk.png");
    cmdk.save(&cmdk_path).map_err(|e| e.to_string())?;

    type_text("设置");
    sleep_ms(200);
    send_enter();
    sleep_ms(400);
    let settings = capture_hwnd(live.hwnd)?;
    let settings_path = dir.join("settings.png");
    settings.save(&settings_path).map_err(|e| e.to_string())?;

    send_escape();
    sleep_ms(150);
    send_escape();

    let _ = (board_path, cmdk_path, settings_path);
    Ok(dir)
}

pub fn dump_native_to(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    crate::host::dump_png(&dir.join("board.png"))?;
    // dump_png also writes cmdk-dump.png / settings-dump.png next to board.png
    let cmdk_src = dir.join("cmdk-dump.png");
    let settings_src = dir.join("settings-dump.png");
    if cmdk_src.exists() {
        std::fs::rename(&cmdk_src, dir.join("cmdk.png")).map_err(|e| e.to_string())?;
    }
    if settings_src.exists() {
        std::fs::rename(&settings_src, dir.join("settings.png")).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn check(gold: &Path, cand: &Path) -> Result<GateReport, String> {
    let mut surfaces = Vec::new();
    for s in SURFACES {
        let gpath = gold.join(s.gold_name);
        let cpath = cand.join(s.gold_name);
        if !gpath.exists() {
            return Err(format!("missing gold {}", gpath.display()));
        }
        if !cpath.exists() {
            return Err(format!("missing candidate {}", cpath.display()));
        }
        let g = load_png(&gpath)?;
        let c = load_png(&cpath)?;
        let mut rep = compare(&g, &c, s.id);
        rep.gold = gpath.display().to_string();
        rep.candidate = cpath.display().to_string();
        let diff = cand.join(format!("{}-diff.png", s.id));
        write_diff(&g, &c, &diff)?;
        surfaces.push(rep);
    }
    let passed = surfaces.iter().all(|s| s.passed);
    Ok(GateReport {
        source: "master desk.exe PrintWindow gold vs native dump",
        passed,
        surfaces,
    })
}
