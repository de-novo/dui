//! The space of scrollbars and gutters.

use super::*;
use crate::engine::output::EdgeSizes;

fn scrollbar_case(
    width: &str,
    gutter: &str,
    overflow_x: &str,
    overflow_y: &str,
    environment: Option<(sm::ScrollbarType, Option<f64>, Option<f64>)>,
) -> BoxTree {
    use sm::StyleProperty as P;
    let mut inner = element("inner", "div", Vec::new());
    inner.style.push(declaration(P::Height, px(10.0)));
    let mut outer = element("scroller", "div", vec![sm::Node::Element(inner)]);
    outer.style.extend([
        declaration(P::Width, px(100.0)),
        declaration(P::Height, px(100.0)),
        declaration(P::OverflowX, keyword(overflow_x)),
        declaration(P::OverflowY, keyword(overflow_y)),
        declaration(P::ScrollbarWidth, keyword(width)),
        declaration(P::ScrollbarGutter, keyword(gutter)),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(outer)]);
    if let Some((kind, auto, thin)) = environment {
        scrollbar_test_tree(root, kind, auto, thin)
    } else {
        layout_test_tree(root)
    }
}

fn scrollbar_case_facts(
    width: &str,
    gutter: &str,
    overflow_x: &str,
    overflow_y: &str,
    environment: Option<(sm::ScrollbarType, Option<f64>, Option<f64>)>,
) -> (BoxTree, LayoutFacts) {
    use sm::StyleProperty as P;
    let mut inner = element("inner", "div", Vec::new());
    inner.style.push(declaration(P::Height, px(10.0)));
    let mut outer = element("scroller", "div", vec![sm::Node::Element(inner)]);
    outer.style.extend([
        declaration(P::Width, px(100.0)),
        declaration(P::Height, px(100.0)),
        declaration(P::OverflowX, keyword(overflow_x)),
        declaration(P::OverflowY, keyword(overflow_y)),
        declaration(P::ScrollbarWidth, keyword(width)),
        declaration(P::ScrollbarGutter, keyword(gutter)),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(outer)]);
    if let Some((kind, auto, thin)) = environment {
        scrollbar_test_tree_facts(root, kind, auto, thin)
    } else {
        layout_test_tree_facts(root)
    }
}

#[test]
fn proven_classic_scrollbars_reserve_their_environment_thickness() {
    let tree = scrollbar_case(
        "auto",
        "auto",
        "scroll",
        "scroll",
        Some((sm::ScrollbarType::Classic, Some(15.0), Some(11.0))),
    );
    let outer = box_by_id(&tree, "scroller");
    let inner = box_by_id(&tree, "inner");
    assert!((outer.width - 100.0).abs() < 0.001, "{outer:?}");
    assert!((outer.height - 100.0).abs() < 0.001, "{outer:?}");
    assert!((outer.scrollbar.right - 15.0).abs() < 0.001, "{outer:?}");
    assert!((outer.scrollbar.bottom - 15.0).abs() < 0.001, "{outer:?}");
    assert!((inner.width - 85.0).abs() < 0.001, "{inner:?}");
    assert!(outer.unresolved.is_empty(), "{outer:?}");
}

#[test]
fn thin_none_and_overlay_scrollbar_space_are_proven() {
    let thin = scrollbar_case(
        "thin",
        "auto",
        "scroll",
        "scroll",
        Some((sm::ScrollbarType::Classic, Some(15.0), Some(11.0))),
    );
    let thin_outer = box_by_id(&thin, "scroller");
    assert!(
        (thin_outer.scrollbar.right - 11.0).abs() < 0.001,
        "{thin_outer:?}"
    );
    assert!(
        (thin_outer.scrollbar.bottom - 11.0).abs() < 0.001,
        "{thin_outer:?}"
    );

    let none = scrollbar_case(
        "none",
        "stable",
        "scroll",
        "scroll",
        Some((sm::ScrollbarType::Classic, Some(15.0), Some(11.0))),
    );
    let none_outer = box_by_id(&none, "scroller");
    let none_inner = box_by_id(&none, "inner");
    assert_eq!(none_outer.scrollbar, EdgeSizes::default());
    assert!((none_inner.width - 100.0).abs() < 0.001, "{none_inner:?}");
    assert!(none_outer.unresolved.is_empty(), "{none_outer:?}");

    let overlay = scrollbar_case(
        "auto",
        "stable",
        "scroll",
        "scroll",
        Some((sm::ScrollbarType::Overlay, None, None)),
    );
    let overlay_outer = box_by_id(&overlay, "scroller");
    let overlay_inner = box_by_id(&overlay, "inner");
    assert_eq!(overlay_outer.scrollbar, EdgeSizes::default());
    assert!(
        (overlay_inner.width - 100.0).abs() < 0.001,
        "{overlay_inner:?}"
    );
    assert!(overlay_outer.unresolved.is_empty(), "{overlay_outer:?}");
}

#[test]
fn stable_gutter_reserves_inline_space_without_a_horizontal_scrollbar() {
    let tree = scrollbar_case(
        "auto",
        "stable",
        "hidden",
        "scroll",
        Some((sm::ScrollbarType::Classic, Some(15.0), Some(11.0))),
    );
    let outer = box_by_id(&tree, "scroller");
    let inner = box_by_id(&tree, "inner");
    assert!((outer.scrollbar.right - 15.0).abs() < 0.001, "{outer:?}");
    assert_eq!(outer.scrollbar.bottom, 0.0, "{outer:?}");
    assert!((inner.width - 85.0).abs() < 0.001, "{inner:?}");
    assert!(outer.unresolved.is_empty(), "{outer:?}");
}

#[test]
fn stable_both_edges_splits_the_proven_inline_gutter() {
    let tree = scrollbar_case(
        "auto",
        "stable both-edges",
        "hidden",
        "scroll",
        Some((sm::ScrollbarType::Classic, Some(15.0), Some(11.0))),
    );
    let outer = box_by_id(&tree, "scroller");
    let inner = box_by_id(&tree, "inner");
    assert!((outer.scrollbar.left - 15.0).abs() < 0.001, "{outer:?}");
    assert!((outer.scrollbar.right - 15.0).abs() < 0.001, "{outer:?}");
    assert_eq!(outer.scrollbar.bottom, 0.0, "{outer:?}");
    assert!((inner.x - outer.x - 15.0).abs() < 0.001, "{inner:?}");
    assert!((inner.width - 70.0).abs() < 0.001, "{inner:?}");
    assert!(outer.unresolved.is_empty(), "{outer:?}");
}

#[test]
fn classic_scrollbar_space_composes_with_padding_and_border() {
    use sm::StyleProperty as P;
    let mut inner = element("inner", "div", Vec::new());
    inner.style.push(declaration(P::Height, px(10.0)));
    let mut outer = element("scroller", "div", vec![sm::Node::Element(inner)]);
    outer.style.extend([
        declaration(P::Width, px(100.0)),
        declaration(P::Height, px(100.0)),
        declaration(P::PaddingStart, px(16.0)),
        declaration(P::PaddingEnd, px(12.0)),
        declaration(P::PaddingTop, px(10.0)),
        declaration(P::PaddingBottom, px(14.0)),
        declaration(P::BorderStyle, keyword("solid")),
        declaration(P::BorderLeftWidth, px(9.0)),
        declaration(P::BorderRightWidth, px(5.0)),
        declaration(P::BorderTopWidth, px(3.0)),
        declaration(P::BorderBottomWidth, px(7.0)),
        declaration(P::OverflowX, keyword("scroll")),
        declaration(P::OverflowY, keyword("scroll")),
        declaration(P::ScrollbarWidth, keyword("auto")),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(outer)]);
    let tree = scrollbar_test_tree(root, sm::ScrollbarType::Classic, Some(15.0), Some(11.0));
    let outer = box_by_id(&tree, "scroller");
    let inner = box_by_id(&tree, "inner");
    assert!((outer.width - 142.0).abs() < 0.001, "{outer:?}");
    assert!((outer.height - 134.0).abs() < 0.001, "{outer:?}");
    assert!((inner.x - outer.x - 25.0).abs() < 0.001, "{inner:?}");
    assert!((inner.y - outer.y - 13.0).abs() < 0.001, "{inner:?}");
    assert!((inner.width - 85.0).abs() < 0.001, "{inner:?}");
    assert!(outer.unresolved.is_empty(), "{outer:?}");
}

#[test]
fn rtl_stable_both_edges_centers_the_doubled_solver_gutter() {
    use sm::StyleProperty as P;
    let mut inner = element("inner", "div", Vec::new());
    inner.style.push(declaration(P::Height, px(10.0)));
    let mut outer = element("scroller", "div", vec![sm::Node::Element(inner)]);
    outer.style.extend([
        declaration(P::Width, px(100.0)),
        declaration(P::Height, px(100.0)),
        declaration(P::WritingDirection, keyword("rtl")),
        declaration(P::OverflowX, keyword("hidden")),
        declaration(P::OverflowY, keyword("scroll")),
        declaration(P::ScrollbarGutter, keyword("stable both-edges")),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(outer)]);
    let tree = scrollbar_test_tree(root, sm::ScrollbarType::Classic, Some(15.0), Some(11.0));
    let outer = box_by_id(&tree, "scroller");
    let inner = box_by_id(&tree, "inner");
    assert!((outer.scrollbar.left - 15.0).abs() < 0.001, "{outer:?}");
    assert!((outer.scrollbar.right - 15.0).abs() < 0.001, "{outer:?}");
    assert!((inner.x - outer.x - 15.0).abs() < 0.001, "{inner:?}");
    assert!((inner.width - 70.0).abs() < 0.001, "{inner:?}");
    assert!(outer.unresolved.is_empty(), "{outer:?}");
}

#[test]
fn unproven_scrollbar_environment_and_overflow_stay_unknown() {
    // The uncertainty is axis-scoped fact evidence on the scroll container, never
    // whole-box unresolved evidence: the outer border box does not depend on it.
    let (unknown_environment, facts) =
        scrollbar_case_facts("auto", "stable", "hidden", "scroll", None);
    let outer = box_by_id(&unknown_environment, "scroller");
    assert!(
        !outer
            .unresolved
            .iter()
            .any(|entry| entry.starts_with("scrollbarWidth")),
        "{outer:?}"
    );
    let scroller_facts = &facts["scroller"];
    assert!(
        scroller_facts
            .scrollbar_inline_unknowns
            .iter()
            .any(|entry| entry
                == "scrollbarWidth: scrollbar type is not proven by the environment"),
        "{scroller_facts:?}"
    );

    let (missing_thickness, missing_facts) = scrollbar_case_facts(
        "thin",
        "stable",
        "hidden",
        "scroll",
        Some((sm::ScrollbarType::Classic, Some(15.0), None)),
    );
    let thin_outer = box_by_id(&missing_thickness, "scroller");
    assert!(
        !thin_outer
            .unresolved
            .iter()
            .any(|entry| entry.starts_with("scrollbarWidth")),
        "{thin_outer:?}"
    );
    assert!(
        missing_facts["scroller"]
            .scrollbar_inline_unknowns
            .iter()
            .any(|entry| entry
                == "scrollbarWidth: classic thin scrollbar thickness is not proven by the environment"),
        "{:?}",
        missing_facts["scroller"]
    );

    let (auto_overflow, auto_facts) = scrollbar_case_facts(
        "auto",
        "auto",
        "hidden",
        "auto",
        Some((sm::ScrollbarType::Classic, Some(15.0), Some(11.0))),
    );
    let auto_outer = box_by_id(&auto_overflow, "scroller");
    assert!(
        !auto_outer
            .unresolved
            .iter()
            .any(|entry| entry.starts_with("scrollbarWidth")),
        "{auto_outer:?}"
    );
    // overflow-x hidden proves the horizontal indicator absent, so only the
    // inline-axis content box is uncertain.
    assert!(
        auto_facts["scroller"]
            .scrollbar_inline_unknowns
            .iter()
            .any(|entry| entry
                == "scrollbarWidth: vertical scrollbar presence depends on unproven content overflow or an unproven gutter value"),
        "{:?}",
        auto_facts["scroller"]
    );
    assert!(
        auto_facts["scroller"].scrollbar_block_unknowns.is_empty(),
        "{:?}",
        auto_facts["scroller"]
    );

    let (mixed, mixed_facts) = scrollbar_case_facts(
        "auto",
        "auto",
        "scroll",
        "auto",
        Some((sm::ScrollbarType::Classic, Some(15.0), Some(11.0))),
    );
    let mixed_outer = box_by_id(&mixed, "scroller");
    assert_eq!(mixed_outer.scrollbar.right, 0.0, "{mixed_outer:?}");
    assert!(
        (mixed_outer.scrollbar.bottom - 15.0).abs() < 0.001,
        "{mixed_outer:?}"
    );
    assert!(
        !mixed_outer
            .unresolved
            .iter()
            .any(|entry| entry.starts_with("scrollbarWidth")),
        "{mixed_outer:?}"
    );
    assert!(
        mixed_facts["scroller"]
            .scrollbar_inline_unknowns
            .iter()
            .any(|entry| entry
                == "scrollbarWidth: vertical scrollbar presence depends on unproven content overflow or an unproven gutter value"),
        "{:?}",
        mixed_facts["scroller"]
    );
}
