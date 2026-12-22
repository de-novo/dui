//! `edgeConstraint`: children of a 290×190 content box with a 5px padding placed by linear rules.
//! The expected frames follow the published rules of Auto Layout (a constraint is
//! `item1.attribute = multiplier × item2.attribute + constant`, priorities 1 to 1000 with
//! 1000 required, content hugging 250 and compression resistance 750) and of Android
//! ConstraintLayout (chains spread, spread inside and packed; guides at a fraction of the
//! parent; barriers past the farthest of their boxes).
use super::*;
use crate::engine::constraint_layout::solve;
use sm::StyleProperty as P;

fn quoted(text: &str) -> sm::StyleValue {
    keyword(&format!("\"{text}\""))
}

fn sized(id: &str, size: (f64, f64), rules: &str) -> sm::Node {
    let mut node = element(id, "div", Vec::new());
    node.style = vec![
        declaration(P::Width, px(size.0)),
        declaration(P::Height, px(size.1)),
        declaration(P::EdgeConstraint, quoted(rules)),
    ];
    sm::Node::Element(node)
}

fn layout(children: Vec<sm::Node>, chains: Option<&str>, rtl: bool) -> BoxTree {
    let mut parent = element("p", "div", children);
    parent.style = vec![
        declaration(P::Width, px(290.0)),
        declaration(P::Height, px(190.0)),
        declaration(P::PaddingTop, px(5.0)),
        declaration(P::PaddingEnd, px(5.0)),
        declaration(P::PaddingBottom, px(5.0)),
        declaration(P::PaddingStart, px(5.0)),
    ];
    if let Some(chains) = chains {
        parent
            .style
            .push(declaration(P::EdgeConstraint, quoted(chains)));
    }
    if rtl {
        parent
            .style
            .push(declaration(P::WritingDirection, keyword("rtl")));
    }
    layout_test_tree(element("root", "div", vec![sm::Node::Element(parent)]))
}

/// The frame of a box in the content box of the parent.
fn frame(tree: &BoxTree, id: &str) -> (f64, f64, f64, f64) {
    let node = box_by_id(tree, id);
    let round = |value: f64| (value * 100.0).round() / 100.0;
    (
        round(node.x - 5.0),
        round(node.y - 5.0),
        round(node.width),
        round(node.height),
    )
}

fn reasons<'t>(tree: &'t BoxTree, id: &str) -> &'t [String] {
    &box_by_id(tree, id).unresolved
}

#[test]
fn edges_and_centers_follow_the_parent_and_siblings() {
    let tree = layout(
        vec![
            sized(
                "a",
                (50.0, 30.0),
                "left = parent.left + 10, top = parent.top + 20",
            ),
            sized(
                "b",
                (40.0, 20.0),
                "center-x = parent.center-x, center-y = parent.center-y",
            ),
            sized("c", (30.0, 10.0), "left = #a.right + 8, bottom = #a.bottom"),
            sized(
                "d",
                (20.0, 20.0),
                "right = parent.right - 4, bottom = parent.bottom",
            ),
        ],
        None,
        false,
    );
    assert_eq!(frame(&tree, "a"), (10.0, 20.0, 50.0, 30.0));
    assert_eq!(frame(&tree, "b"), (125.0, 85.0, 40.0, 20.0));
    assert_eq!(frame(&tree, "c"), (68.0, 40.0, 30.0, 10.0));
    assert_eq!(frame(&tree, "d"), (266.0, 170.0, 20.0, 20.0));
    for id in ["a", "b", "c", "d"] {
        assert!(
            reasons(&tree, id).is_empty(),
            "{id}: {:?}",
            reasons(&tree, id)
        );
    }
}

#[test]
fn sizes_ratios_guides_and_barriers() {
    let mut flexible = element("ratio", "div", Vec::new());
    flexible.style = vec![declaration(
        P::EdgeConstraint,
        quoted("left = 0, top = 0, width = 100, height = self.width * 0.5"),
    )];
    let tree = layout(
        vec![
            sm::Node::Element(flexible),
            sized(
                "guided",
                (10.0, 10.0),
                "left = parent.width * 0.3, top = 60",
            ),
            sized("short", (40.0, 10.0), "left = 0, top = 80"),
            sized("long", (90.0, 10.0), "left = 0, top = 100"),
            sized(
                "past",
                (10.0, 10.0),
                "left >= #short.right + 6, left >= #long.right + 6, top = 120",
            ),
            sized(
                "stretched",
                (10.0, 10.0),
                "left = 20, right = parent.right - 20, top = 140",
            ),
        ],
        None,
        false,
    );
    assert_eq!(frame(&tree, "ratio"), (0.0, 0.0, 100.0, 50.0));
    assert_eq!(frame(&tree, "guided").0, 87.0);
    // A barrier stands past the farthest box; the solver keeps the box at its start.
    assert!(frame(&tree, "past").0 >= 96.0);
    // A fixed width is required, so the second edge cannot hold and is reported.
    assert_eq!(frame(&tree, "stretched").0, 20.0);
    assert!(
        reasons(&tree, "stretched")
            .iter()
            .any(|reason| reason == solve::UNSATISFIABLE)
    );
}

#[test]
fn a_stronger_priority_wins_and_a_required_conflict_is_reported() {
    let tree = layout(
        vec![
            sized(
                "soft",
                (10.0, 10.0),
                "left = 10 @500, left = 40 @750, top = 0",
            ),
            sized("hard", (10.0, 10.0), "left = 10, left = 20, top = 20"),
        ],
        None,
        false,
    );
    assert_eq!(frame(&tree, "soft").0, 40.0);
    assert!(reasons(&tree, "soft").is_empty());
    assert_eq!(frame(&tree, "hard").0, 10.0);
    assert_eq!(reasons(&tree, "hard"), [solve::UNSATISFIABLE.to_owned()]);
}

#[test]
fn chains_spread_their_room() {
    let place = |style: &str| {
        let tree = layout(
            vec![
                sized("a", (50.0, 10.0), "top = 0"),
                sized("b", (50.0, 10.0), "top = 0"),
            ],
            Some(&format!("chain(horizontal {style} #a #b)")),
            false,
        );
        (frame(&tree, "a").0, frame(&tree, "b").0)
    };
    assert_eq!(place("spread"), (63.33, 176.67));
    assert_eq!(place("spread-inside"), (0.0, 240.0));
    assert_eq!(place("packed"), (95.0, 145.0));
}

#[test]
fn start_and_end_follow_the_direction() {
    let tree = layout(
        vec![sized(
            "a",
            (50.0, 10.0),
            "start = parent.start + 10, top = 0",
        )],
        None,
        true,
    );
    assert_eq!(frame(&tree, "a").0, 230.0);
}

#[test]
fn baselines_line_up() {
    let mut big = element("big", "div", vec![text("big-text", "Big")]);
    big.style = vec![
        declaration(P::FontSize, px(32.0)),
        declaration(P::EdgeConstraint, quoted("left = 0, top = 0")),
    ];
    let mut small = element("small", "div", vec![text("small-text", "small")]);
    small.style = vec![
        declaration(P::FontSize, px(12.0)),
        declaration(
            P::EdgeConstraint,
            quoted("left = #big.right + 4, baseline = #big.baseline"),
        ),
    ];
    let tree = layout(
        vec![sm::Node::Element(big), sm::Node::Element(small)],
        None,
        false,
    );
    let baseline = |id: &str| {
        let node = box_by_id(&tree, id);
        node.text_lines
            .first()
            .map(|line| ((node.y + line.baseline) * 100.0).round())
    };
    assert!(baseline("big").is_some());
    assert_eq!(baseline("big"), baseline("small"));
    assert!(frame(&tree, "small").1 > 0.0);
}

#[test]
fn missing_placements_and_targets_are_reported() {
    let tree = layout(
        vec![
            sized("loose", (10.0, 10.0), "top = 30"),
            sized("lost", (10.0, 10.0), "left = #nobody.right, top = 0"),
            sized("broken", (10.0, 10.0), "left = = 3"),
        ],
        None,
        false,
    );
    assert_eq!(frame(&tree, "loose"), (0.0, 30.0, 10.0, 10.0));
    assert_eq!(reasons(&tree, "loose"), [solve::AMBIGUOUS_X.to_owned()]);
    assert!(
        reasons(&tree, "lost")
            .iter()
            .any(|reason| reason == solve::UNKNOWN_TARGET)
    );
    assert!(
        reasons(&tree, "broken")
            .iter()
            .any(|reason| reason.starts_with("edgeConstraint cannot be read"))
    );
}
