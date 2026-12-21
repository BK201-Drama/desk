use super::*;

use super::*;

fn cell(i: i32) -> CssRect {
    (i * 44, 8, 40, 42)
}

#[test]
fn sweep_keeps_every_abandoned_cell_in_dirty_rect() {
    let mut t = HoverTrail::new();
    assert!(t.move_to(Some(cell(0))));
    assert!(t.move_to(Some(cell(1))));
    assert!(t.move_to(Some(cell(2))));
    assert_eq!(t.current, Some(cell(2)));
    assert!(!t.is_current(cell(0)));
    assert!(!t.is_current(cell(1)));
    let d = t.dirty().expect("dirty");
    assert!(rects_intersect(d, cell(0)), "A must be redrawn idle");
    assert!(rects_intersect(d, cell(1)), "B must be redrawn idle");
    assert!(rects_intersect(d, cell(2)), "C is the live hover");
    assert_eq!(t.stale, vec![cell(0), cell(1)]);
}

#[test]
fn only_the_current_cell_gets_hover_fill() {
    assert_eq!(fence_hover_bg_alpha(true), 128);
    assert_eq!(fence_hover_bg_alpha(false), 0);
}

#[test]
fn forget_painted_drops_stale_inside_clip_only() {
    let mut t = HoverTrail::new();
    t.move_to(Some(cell(0)));
    t.move_to(Some(cell(1)));
    t.move_to(Some(cell(8)));
    let left = t.dirty().unwrap();
    // clip that covers 0 and 1 but not 8
    let clip = union_rect(
        Some(expand_rect(cell(0), HOVER_PAD)),
        expand_rect(cell(1), HOVER_PAD),
    )
    .unwrap();
    t.forget_painted(clip);
    assert!(!t.is_stale(cell(0)));
    assert!(!t.is_stale(cell(1)));
    assert_eq!(t.current, Some(cell(8)));
    let d = t.dirty().unwrap();
    assert!(rects_intersect(d, cell(8)));
    assert!(!rects_intersect(d, cell(0)));
    let _ = left;
}

#[test]
fn reenter_clears_stale_for_that_cell() {
    let mut t = HoverTrail::new();
    t.move_to(Some(cell(0)));
    t.move_to(Some(cell(1)));
    t.move_to(Some(cell(0)));
    assert!(t.is_current(cell(0)));
    assert!(!t.is_stale(cell(0)));
    assert!(t.is_stale(cell(1)));
}

#[test]
fn same_cell_is_not_dirty() {
    let mut t = HoverTrail::new();
    assert!(t.move_to(Some(cell(0))));
    assert!(!t.move_to(Some(cell(0))));
}

#[test]
fn fence_and_buttons_use_pointer_backdrop_does_not() {
    assert!(Action::Launch {
        path: "x".into(),
        id: "x".into()
    }
    .uses_pointer());
    assert!(Action::OpenCmdk.uses_pointer());
    assert!(Action::MusicToggle.uses_pointer());
    assert!(Action::CmdkRow(0).uses_pointer());
    assert!(!Action::Noop.uses_pointer());
    assert!(!Action::CloseOverlay.uses_pointer());
    assert!(Action::OpenUrl("https://github.com/x".into()).uses_pointer());
}

#[test]
fn retain_hits_outside_keeps_other_plugins() {
    let mut hits = vec![
        Hit {
            x: 10,
            y: 20,
            w: 5,
            h: 5,
            action: Action::OpenUrl("https://github.com/a?from=1&to=1".into()),
        },
        Hit {
            x: 0,
            y: 200,
            w: 200,
            h: 40,
            action: Action::OpenUrl("https://cursor.com".into()),
        },
    ];
    let mut clips = vec![None, None];
    let mut dirty = vec![None, None];
    Board::retain_hits_outside(&mut hits, &mut clips, &mut dirty, (0, 10, 400, 80));
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].y, 200);
}
