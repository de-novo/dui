//! `anchorPlacement` and `popoverArrowEdge`: a 100×30 popup anchored to an 80×40 box in a
//! 400×300 containing block. The side is the CSS `position-area` that puts a box there,
//! flipped by `flip-block` or `flip-inline` when it has no room (CSS Anchor Positioning 1
//! §3.1, §5.1); a centered popup that would leave its containing block is moved back in.
use super::*;
use crate::{ARROW_BASE, ArrowEdge};
use sm::StyleProperty as P;

type Styles = Vec<(P, sm::StyleValue)>;

fn with(mut node: sm::Element, style: Styles) -> sm::Element {
    node.style.extend(
        style
            .into_iter()
            .map(|(property, value)| declaration(property, value)),
    );
    node
}

/// The anchor at `left`, `top`; the popup with `popup` styles.
fn layout(left: f64, top: f64, popup: Styles) -> BoxTree {
    let anchor = with(
        element("an", "div", Vec::new()),
        vec![
            (P::Position, keyword("absolute")),
            (P::Left, px(left)),
            (P::Top, px(top)),
            (P::Width, px(80.0)),
            (P::Height, px(40.0)),
            (P::AnchorName, keyword("--a")),
        ],
    );
    let mut popup_style = vec![
        (P::Position, keyword("absolute")),
        (P::PlacementAnchor, keyword("--a")),
        (P::Width, px(100.0)),
        (P::Height, px(30.0)),
    ];
    popup_style.extend(popup);
    let popup = with(element("p", "div", Vec::new()), popup_style);
    let cb = with(
        element(
            "cb",
            "div",
            vec![sm::Node::Element(anchor), sm::Node::Element(popup)],
        ),
        vec![
            (P::Position, keyword("relative")),
            (P::Width, px(400.0)),
            (P::Height, px(300.0)),
        ],
    );
    layout_test_tree(cb)
}

fn at(tree: &BoxTree) -> (f64, f64) {
    let cb = box_by_id(tree, "cb");
    let popup = box_by_id(tree, "p");
    (popup.x - cb.x, popup.y - cb.y)
}

#[test]
fn a_popup_sits_on_its_side_of_the_anchor_with_its_margin_as_offset() {
    let side = |word: &str, margin: P| {
        at(&layout(
            150.0,
            100.0,
            vec![(P::AnchorPlacement, keyword(word)), (margin, px(8.0))],
        ))
    };
    assert_eq!(side("bottom", P::MarginTop), (140.0, 148.0));
    assert_eq!(side("top", P::MarginBottom), (140.0, 62.0));
    assert_eq!(side("right", P::MarginStart), (238.0, 105.0));
    assert_eq!(side("left", P::MarginEnd), (42.0, 105.0));
    assert_eq!(side("over", P::MarginTop), (150.0, 108.0));
}

#[test]
fn a_popup_flips_when_its_side_has_no_room_and_shifts_back_in() {
    let tree = layout(150.0, 10.0, vec![(P::AnchorPlacement, keyword("top"))]);
    assert_eq!(at(&tree), (140.0, 50.0));
    let tree = layout(0.0, 100.0, vec![(P::AnchorPlacement, keyword("bottom"))]);
    assert_eq!(at(&tree), (0.0, 140.0));
}

/// UIKit `popoverLayoutMargins`: the popup keeps that room, and flips when its side lacks it.
#[test]
fn a_popup_keeps_its_room_to_the_edges() {
    let placed = |left: f64, top: f64, side: &str, room: P| {
        at(&layout(
            left,
            top,
            vec![(P::AnchorPlacement, keyword(side)), (room, px(12.0))],
        ))
    };
    let left = P::PlacementMarginLeft;
    assert_eq!(placed(0.0, 100.0, "bottom", left), (12.0, 140.0));
    assert_eq!(placed(150.0, 100.0, "bottom", left), (140.0, 140.0));
    // There are 40px over the anchor for a popup of 30px.
    assert_eq!(placed(150.0, 40.0, "top", left), (140.0, 10.0));
    let top = P::PlacementMarginTop;
    assert_eq!(placed(150.0, 40.0, "top", top), (140.0, 80.0));
}

#[test]
fn a_placement_area_wins_over_the_side() {
    let tree = layout(
        150.0,
        100.0,
        vec![
            (P::AnchorPlacement, keyword("bottom")),
            (P::PlacementArea, keyword("top span-all")),
        ],
    );
    assert_eq!(at(&tree), (140.0, 70.0));
}

#[test]
fn a_box_without_fallbacks_stays_on_its_side() {
    // There is no room above, so the box moves back over its anchor instead of below it.
    let tree = layout(
        150.0,
        10.0,
        vec![
            (P::AnchorPlacement, keyword("top")),
            (P::PlacementFallbacks, keyword("none")),
        ],
    );
    assert_eq!(at(&tree), (140.0, 0.0));
}

#[test]
fn the_arrow_points_at_the_anchor() {
    let arrow = |left: f64, edge: &str| {
        let tree = layout(
            left,
            100.0,
            vec![
                (P::AnchorPlacement, keyword("bottom")),
                (P::PopoverArrowEdge, keyword(edge)),
            ],
        );
        box_by_id(&tree, "p").popover_arrow
    };
    let centered = arrow(150.0, "auto").expect("arrow");
    assert_eq!((centered.edge, centered.center), (ArrowEdge::Top, 50.0));
    // Shifted to the start edge, the popup still points at the anchor's middle.
    let shifted = arrow(0.0, "auto").expect("arrow");
    assert_eq!(shifted.center, 40.0);
    let bottom = arrow(150.0, "bottom").expect("arrow");
    assert_eq!((bottom.edge, bottom.center), (ArrowEdge::Bottom, 50.0));
    assert_eq!(arrow(150.0, "none"), None);
    assert!(centered.base == ARROW_BASE);
}
