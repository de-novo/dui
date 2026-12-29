use super::*;

#[test]
fn only_a_proven_move_commits_viewport_state() {
    assert_eq!(dui_scroll_viewport(-0., 5., AUTO), MOVE);
    assert!(dui_scroll_view(0).is_sign_positive());
    assert!(dui_scroll_clip(-0., 0.).is_sign_positive());
    assert!(dui_scroll_clip(1., -0.).is_sign_positive());
    assert_eq!(dui_scroll_viewport(-2., 5., AUTO), STAY);
    assert_eq!(dui_scroll_view(0), 0.);
    assert_eq!(dui_scroll_view(1), 5.);
    assert_eq!(dui_scroll_viewport(0., 5., SMOOTH), STAY);
    assert_eq!(dui_scroll_viewport(0., 10., SMOOTH), UNKNOWN);
    assert_eq!(dui_scroll_viewport(0., f64::NAN, INSTANT), UNKNOWN);
    assert_eq!(dui_scroll_viewport(0., 10., 8), INVALID);
    assert_eq!(dui_scroll_view(1), 5.);
    assert_eq!(dui_scroll_unresolved(), 1);
    assert_eq!(dui_scroll_unresolved(), 2);
    assert_eq!(dui_scroll_extent(10., false, false, 9., 2.), 11.);
    assert_eq!(dui_scroll_extent(10., false, true, 9., 2.), 10.);
    assert_eq!(dui_scroll_extent(10., true, false, 9., 2.), 10.);
    assert_eq!(dui_scroll_extent(10., false, false, f64::INFINITY, 2.), 10.);
}

#[test]
fn alignment_and_clipping_respect_nested_and_oversized_rectangles() {
    let at = |start, size, align| dui_scroll_destination(start, size, 50., 100., align, 400.);
    assert_eq!(at(-20., 100., START), 0.);
    assert_eq!(at(500., 10., END), 300.);
    assert_eq!(at(120., 20., CENTER), 80.);
    assert_eq!(at(60., 20., NEAREST), 50.);
    assert_eq!(at(40., 120., NEAREST), 50.);
    assert_eq!(at(40., 20., NEAREST), 40.);
    assert_eq!(at(70., 120., NEAREST), 70.);
    assert_eq!(at(140., 20., NEAREST), 60.);
    assert_eq!(at(20., 120., NEAREST), 40.);
    assert!(at(10., 2., u32::MAX).is_nan());
    assert!(dui_scroll_bound(10., 11.).is_nan());
    assert!(dui_scroll_bound(10., -1.).is_nan());
    assert!(dui_scroll_bound(f64::INFINITY, 2.).is_nan());
    assert_eq!(dui_scroll_bound(10., 3.), 7.);
    assert!(dui_scroll_same_bounds(1., 2., 1., 2.));
    assert!(!dui_scroll_same_bounds(1., 2., 1., 3.));
}

#[test]
fn live_offsets_need_current_proofs_and_valid_dictionary_members() {
    assert!(dui_scroll_aligned(true, false, true, false));
    assert!(dui_scroll_aligned(false, true, false, false));
    assert!(!dui_scroll_aligned(false, true, true, false));
    assert!(!dui_scroll_aligned(false, false, false, true));
    assert!(dui_scroll_uses_offset(true, true, false));
    assert!(!dui_scroll_uses_offset(false, true, true));
    assert_eq!(dui_scroll_coordinate(true, false, 10., 2.), 12.);
    assert_eq!(dui_scroll_coordinate(true, true, 10., 2.), 10.);
    assert_eq!(dui_scroll_move(SMOOTH, true, 0., 0.), UNKNOWN);
    assert_eq!(dui_scroll_move(AUTO, true, 0., 0.), MOVE);
    assert_eq!(dui_scroll_move(INSTANT, false, 0., 0.), UNKNOWN);
    assert_eq!(dui_scroll_into(true, false, AUTO), STAY);
    assert_eq!(dui_scroll_into(false, false, AUTO), UNKNOWN);
    assert_eq!(dui_scroll_into(false, true, SMOOTH), UNKNOWN);
    assert_eq!(dui_scroll_into(false, true, AUTO), MOVE);
    assert!(dui_scroll_options(INSTANT, END, 1, NEAREST));
    assert!(!dui_scroll_options(AUTO, START, u32::MAX, START));
    assert!(!dui_scroll_options(u32::MAX, START, 0, START));
    assert_eq!(METHODS.len(), 3);
    assert_eq!(CODES.len(), 11);
}

#[test]
fn the_scroll_context_needs_supported_axes_and_flow() {
    use style::{dui_scroll_axes, dui_scroll_overflow, dui_scroll_reject};
    let code = std::collections::BTreeMap::from_iter(style::CODES.iter().copied());
    // In particular, a failing direction getter must run before a
    // potentially throwing transform or ancestor overflow getter.
    assert_eq!(
        style::CONTEXT,
        [
            ("position", code["POSITION"]),
            ("writingMode", code["WRITING"]),
            ("direction", code["DIRECTION"]),
            ("dir", code["DIRECTION"]),
            ("scrollBehavior", code["BEHAVIOR"]),
            ("scrollSnapType", code["SNAP"]),
            ("transform", code["TRANSFORM"]),
        ],
    );
    assert_eq!(style::ANCESTOR, ["overflow", "overflowX", "overflowY"]);
    assert_eq!(style::MARGINS.len(), 4);
    assert_eq!(style::PADDING.len(), 4);
    for (css, allowed) in [
        ("visible", false),
        ("hidden", true),
        ("auto visible", true),
        ("clip scroll", false),
        ("scroll\u{FEFF}visible", true),
        ("scroll\u{85}visible", false),
    ] {
        utf16::write(css);
        assert_eq!(
            dui_scroll_axes(dui_scroll_overflow(0), dui_scroll_overflow(1)),
            allowed,
            "{css}"
        );
    }
    for (name, pass, fail) in [
        ("POSITION", "absolute", "sticky"),
        ("WRITING", "horizontal-tb", "vertical-rl"),
        ("DIRECTION", "ltr", "rtl"),
        ("BEHAVIOR", "auto", "smooth"),
        ("SNAP", "none", "both"),
        ("TRANSFORM", "none", "rotate(0)"),
        ("CLIP", "visible", "auto"),
        ("INSET", "0px", "1px"),
        ("CHILD", "relative", "absolute"),
        ("FLEX", "column", "row-reverse"),
    ] {
        utf16::write(pass);
        assert!(!dui_scroll_reject(code[name]), "{name}");
        utf16::write(fail);
        assert!(dui_scroll_reject(code[name]), "{name}");
    }
}
