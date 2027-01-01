//! The page moved by a scroll position (CSS Position 3 §2.1 and §3.4).
use super::*;
use crate::engine::{ScrollPosition, layout_model_at_page_scroll, scrolled};
use sm::StyleProperty as P;

fn block(id: &str, style: Vec<(P, sm::StyleValue)>, inside: Vec<sm::Element>) -> sm::Element {
    let inside = inside.into_iter().map(sm::Node::Element).collect();
    let mut element = element(id, "div", inside);
    let style = style
        .into_iter()
        .map(|(name, value)| declaration(name, value));
    element.style.extend(style);
    element
}

/// 0..100 `head`, 100..700 `part` with a sticky and an absolute box, 700..2000 `rest`, and a
/// fixed box with a child.
fn page() -> sm::Element {
    let position = |word: &str, top: f64| vec![(P::Position, keyword(word)), (P::Top, px(top))];
    let sized = |mut style: Vec<(P, sm::StyleValue)>, height: f64| {
        style.push((P::Height, px(height)));
        style
    };
    block(
        "root",
        vec![],
        vec![
            block("head", sized(vec![], 100.0), vec![]),
            block(
                "part",
                sized(vec![], 600.0),
                vec![block(
                    "sticky",
                    sized(position("sticky", 10.0), 40.0),
                    vec![],
                )],
            ),
            block("rest", sized(vec![], 1300.0), vec![]),
            block("absolute", sized(position("absolute", 30.0), 20.0), vec![]),
            block(
                "fixed",
                sized(position("fixed", 50.0), 60.0),
                vec![block("in-fixed", sized(vec![], 20.0), vec![])],
            ),
        ],
    )
}

/// The tops of the boxes in the viewport at this scroll position, in the order of `ids`.
fn tops(root: sm::Element, y: f64, ids: &[&str]) -> Vec<f64> {
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut measurer = DeterministicTextMeasurer::default();
    let page = ScrollPosition { x: 0.0, y };
    let (mut tree, _) = layout_model_at_page_scroll(&test_model(root), &input, &mut measurer, page)
        .expect("layout");
    tree.root = scrolled(&tree.root);
    ids.iter().map(|id| box_by_id(&tree, id).y).collect()
}

const IDS: [&str; 7] = [
    "root", "head", "sticky", "rest", "absolute", "fixed", "in-fixed",
];

#[test]
fn the_page_moves_all_but_fixed_boxes_and_sticky_ones_stay_in_view() {
    assert_eq!(
        tops(page(), 0.0, &IDS),
        [0.0, 0.0, 100.0, 700.0, 30.0, 50.0, 50.0]
    );
    assert_eq!(
        tops(page(), 300.0, &IDS),
        [-300.0, -300.0, 10.0, 400.0, -270.0, 50.0, 50.0]
    );
    // The sticky box leaves with the end of its containing block at 700.
    assert_eq!(tops(page(), 690.0, &["sticky", "rest"]), [-30.0, 10.0]);
}

#[test]
fn the_page_stops_at_the_end_of_its_content() {
    assert_eq!(tops(page(), 9000.0, &["root", "fixed"]), [-1500.0, 50.0]);
    assert_eq!(tops(page(), -40.0, &["root", "fixed"]), [0.0, 50.0]);
    // What a box keeps to itself does not make the page longer.
    let clipping = |word: &str| {
        let style = vec![
            (P::Height, px(100.0)),
            (P::OverflowX, keyword(word)),
            (P::OverflowY, keyword(word)),
        ];
        let long = block("long", vec![(P::Height, px(3000.0))], vec![]);
        block("root", vec![], vec![block("box", style, vec![long])])
    };
    for (word, top) in [("auto", 0.0), ("clip", 0.0), ("visible", -200.0)] {
        assert_eq!(tops(clipping(word), 200.0, &["root"]), [top], "{word}");
    }
}
