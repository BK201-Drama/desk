use super::*;
use super::*;

#[test]
fn thresholds_are_tight() {
    assert!(TILE_MAE_MAX <= 16.0);
    assert!(FAIL_TILE_RATIO_MAX <= 0.05);
    assert_eq!(SURFACES.len(), 3);
}

#[test]
fn gold_dir_is_under_native() {
    let d = gold_dir();
    assert!(d.ends_with("ux-gold"));
    assert!(d.parent().unwrap().ends_with("native"));
}

#[test]
fn gold_pngs_captured_from_live_desk() {
    for s in SURFACES {
        let p = gold_dir().join(s.gold_name);
        assert!(
            p.exists(),
            "missing {}; run: cargo run --bin ux-pixel -- capture-gold",
            p.display()
        );
        let img = image::open(&p).expect("png");
        assert_eq!(img.width(), BOARD_W, "{}", s.id);
        assert_eq!(img.height(), BOARD_H, "{}", s.id);
    }
}
