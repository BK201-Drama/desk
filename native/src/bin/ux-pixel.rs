//! Pixel UI/UX gate against master `desk.exe`.
//!
//!   cargo run --release --bin ux-pixel -- capture-gold
//!   cargo run --release --bin ux-pixel -- dump
//!   cargo run --release --bin ux-pixel -- check

fn main() {
    #[cfg(not(windows))]
    {
        eprintln!("ux-pixel is Windows-only");
        std::process::exit(1);
    }
    #[cfg(windows)]
    {
        let arg = std::env::args().nth(1).unwrap_or_else(|| "check".into());
        if let Err(e) = run(&arg) {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}

#[cfg(windows)]
fn run(cmd: &str) -> Result<(), String> {
    use desk_native::ux_pixel::{
        capture_gold, check, dump_native_to, gold_dir,
    };
    match cmd {
        "capture-gold" => {
            let dir = capture_gold()?;
            println!("gold → {}", dir.display());
            Ok(())
        }
        "dump" => {
            let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/ux-check");
            dump_native_to(&dir)?;
            println!("dump → {}", dir.display());
            Ok(())
        }
        "check" => {
            let gold = gold_dir();
            let cand =
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/ux-check");
            if !cand.join("board.png").exists() {
                dump_native_to(&cand)?;
            }
            let report = check(&gold, &cand)?;
            write_report(&report)?;
            print_report(&report);
            if !report.passed {
                return Err("pixel gate failed".into());
            }
            Ok(())
        }
        other => Err(format!(
            "unknown command {other}; use capture-gold | dump | check"
        )),
    }
}

#[cfg(windows)]
fn write_report(report: &desk_native::ux_pixel::GateReport) -> Result<(), String> {
    use desk_native::ux_pixel::report_path;
    let path = report_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(report).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    println!("report → {}", path.display());
    Ok(())
}

#[cfg(windows)]
fn print_report(report: &desk_native::ux_pixel::GateReport) {
    println!(
        "source: {}\npassed: {}",
        report.source, report.passed
    );
    for s in &report.surfaces {
        println!(
            "  [{}] passed={} mae={:.1} fail_tiles={}/{} ({:.1}%)",
            s.id,
            s.passed,
            s.mean_mae,
            s.failed_tiles,
            s.tiles,
            s.fail_ratio * 100.0
        );
        for t in s.worst.iter().take(8) {
            println!(
                "      tile ({},{}) mae={:.1} {}",
                t.x, t.y, t.mae, t.region
            );
        }
    }
}
