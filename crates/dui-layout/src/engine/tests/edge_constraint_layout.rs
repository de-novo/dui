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

/// Two labels fill a row whose edges are fixed. The one that hugs its content less takes the
/// extra room, and the one that resists less gives way when there is too little (Auto Layout,
/// "Content Hugging and Compression Resistance Priorities").
#[test]
fn the_priorities_of_content_decide_which_box_changes() {
    let row = |width: f64, first: &[(P, f64)]| {
        let label = |id: &str, rules: &str, keeps: &[(P, f64)]| {
            let mut inner = element(&format!("{id}-in"), "div", Vec::new());
            inner.style = vec![
                declaration(P::Width, px(width)),
                declaration(P::Height, px(10.0)),
            ];
            let mut node = element(id, "div", vec![sm::Node::Element(inner)]);
            node.style = vec![declaration(P::EdgeConstraint, quoted(rules))];
            for &(property, value) in keeps {
                node.style
                    .push(declaration(property, sm::StyleValue::Number { value }));
            }
            sm::Node::Element(node)
        };
        let children = vec![
            label("a", "left = parent.left, top = 0", first),
            label("b", "left = #a.right, right = parent.right, top = 0", &[]),
        ];
        let tree = layout(children, None, false);
        (frame(&tree, "a").2, frame(&tree, "b").2)
    };
    assert_eq!(row(50.0, &[(P::ContentHuggingX, 251.0)]), (50.0, 240.0));
    assert_eq!(row(50.0, &[(P::ContentHuggingX, 249.0)]), (240.0, 50.0));
    assert_eq!(row(200.0, &[(P::ContentResistanceX, 751.0)]), (200.0, 90.0));
    assert_eq!(row(200.0, &[(P::ContentResistanceX, 749.0)]), (90.0, 200.0));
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

/// Ten boxes whose rules of one priority disagree, so many layouts are equally good.
fn tied_chain(order: &[usize]) -> Vec<u64> {
    let ids: Vec<String> = (0..10).map(|k| format!("n{k}")).collect();
    let children = ids
        .iter()
        .enumerate()
        .map(|(k, id)| {
            let prev = if k == 0 {
                "parent".to_owned()
            } else {
                format!("#{}", ids[k - 1])
            };
            let rules = [
                format!("left >= {prev}.left + 3 @400"),
                format!("left <= {prev}.right @400"),
                format!("right <= parent.right - {k} @400"),
                format!("top = {prev}.bottom @400"),
                format!("top >= parent.top + {k} @400"),
                "center-x = parent.center-x @400".to_owned(),
                format!("width = {prev}.width @400"),
            ];
            let rules: Vec<&str> = order.iter().map(|&at| rules[at].as_str()).collect();
            let mut node = element(id, "div", Vec::new());
            node.style = vec![declaration(P::EdgeConstraint, quoted(&rules.join(", ")))];
            sm::Node::Element(node)
        })
        .collect();
    let tree = layout(children, None, false);
    ids.iter()
        .flat_map(|id| {
            let node = box_by_id(&tree, id);
            [node.x, node.y, node.width, node.height].map(f64::to_bits)
        })
        .collect()
}

#[test]
fn equally_good_layouts_resolve_to_the_same_one_every_time() {
    // Auto Layout leaves an ambiguous layout undefined; dui takes the first vertex its
    // solver reaches, with the variables in model order, to the last bit.
    let first = tied_chain(&[0, 1, 2, 3, 4, 5, 6]);
    for _ in 0..20 {
        assert_eq!(tied_chain(&[0, 1, 2, 3, 4, 5, 6]), first);
    }
}

#[test]
fn the_order_of_rules_does_not_change_a_layout_they_fix() {
    let rules = [
        "left = parent.left + 20",
        "width = parent.width * 0.5",
        "top = parent.top + 10",
        "height = self.width * 0.25",
    ];
    let frames = |order: [usize; 4]| {
        let joined: Vec<&str> = order.iter().map(|&at| rules[at]).collect();
        let mut node = element("a", "div", Vec::new());
        node.style = vec![declaration(P::EdgeConstraint, quoted(&joined.join(", ")))];
        let tree = layout(vec![sm::Node::Element(node)], None, false);
        frame(&tree, "a")
    };
    let expected = (20.0, 10.0, 145.0, 36.25);
    for order in [[0, 1, 2, 3], [3, 2, 1, 0], [1, 3, 0, 2], [2, 0, 3, 1]] {
        assert_eq!(frames(order), expected, "{order:?}");
    }
}

#[test]
fn sibling_baselines_use_the_declared_distance_of_each_empty_box() {
    let marker = |id: &str, distance, rules: &str| {
        let mut view = element(id, "div", vec![]);
        view.style = vec![
            declaration(P::Width, px(26.0)),
            declaration(P::Height, px(22.0)),
            declaration(P::FirstBaselineOffset, px(distance)),
            declaration(P::EdgeConstraint, quoted(rules)),
        ];
        sm::Node::Element(view)
    };
    let tree = layout(
        vec![
            marker("anchor", 16.0, "left = 44, top = 20"),
            marker("child", 8.0, "left = 0, baseline = #anchor.baseline"),
        ],
        None,
        false,
    );
    assert_eq!(frame(&tree, "child"), (0.0, 28.0, 26.0, 22.0));
    assert!(reasons(&tree, "child").is_empty());
}
