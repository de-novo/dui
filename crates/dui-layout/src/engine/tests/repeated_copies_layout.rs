//! `repeatedCopies` and its step, after Core Animation `CAReplicatorLayer`: copy `k` has the
//! step transform applied `k` times around the box's center and its color and opacity
//! factors moved by `k` steps from opaque white.
use super::*;
use sm::StyleProperty as P;

fn number(value: f64) -> sm::StyleValue {
    sm::StyleValue::Number { value }
}

fn replicator(style: Vec<(P, sm::StyleValue)>) -> BoxTree {
    let mut dot = element("dot", "div", Vec::new());
    dot.style = vec![
        declaration(P::Width, px(10.0)),
        declaration(P::Height, px(10.0)),
    ];
    let mut copies = element("c", "div", vec![sm::Node::Element(dot)]);
    copies.style = vec![
        declaration(P::Width, px(100.0)),
        declaration(P::Height, px(100.0)),
    ];
    copies.style.extend(
        style
            .into_iter()
            .map(|(property, value)| declaration(property, value)),
    );
    layout_test_tree(element("root", "div", vec![sm::Node::Element(copies)]))
}

fn painted(node: &BoxNode, x: f64, y: f64) -> (f64, f64) {
    let page = node.transform.as_ref().map_or(
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        |transform| transform.page,
    );
    let (x, y) = crate::transform::map_point(&page, x, y).expect("point");
    ((x * 1000.0).round() / 1000.0, (y * 1000.0).round() / 1000.0)
}

#[test]
fn each_copy_takes_the_step_once_more() {
    let tree = replicator(vec![
        (P::RepeatedCopies, number(3.0)),
        (P::RepeatedCopyOffsetX, px(20.0)),
        (P::RepeatedCopyRedStep, number(-0.5)),
        (P::RepeatedCopyOpacityStep, number(-0.25)),
    ]);
    let copies = &box_by_id(&tree, "c").children;
    assert_eq!(copies.len(), 3);
    assert!(copies.iter().all(|copy| copy.id == "dot"));
    let corners: Vec<(f64, f64)> = copies.iter().map(|copy| painted(copy, 0.0, 0.0)).collect();
    assert_eq!(corners, [(0.0, 0.0), (20.0, 0.0), (40.0, 0.0)]);
    assert_eq!(copies[0].copy_tint, None);
    let tint = copies[1].copy_tint.expect("tint");
    assert_eq!(
        (tint.red, tint.green, tint.opacity, tint.root),
        (0.5, 1.0, 0.75, true)
    );
    let tint = copies[2].copy_tint.expect("tint");
    assert_eq!((tint.red, tint.opacity), (0.0, 0.5));
}

#[test]
fn text_is_copied_in_an_element_and_without_one() {
    let copied = |content: sm::Node| {
        let mut line = element("line", "div", vec![content]);
        line.style = vec![
            declaration(P::RepeatedCopies, number(2.0)),
            declaration(P::RepeatedCopyOffsetX, px(50.0)),
        ];
        layout_test_tree(line)
    };
    let words = || text("words", "words");
    let tree = copied(sm::Node::Element(element("label", "div", vec![words()])));
    let line = box_by_id(&tree, "line");
    let starts = |label: &BoxNode| (label.text_lines.len(), painted(label, 0.0, 0.0).0);
    let found: Vec<_> = line.children.iter().map(starts).collect();
    assert_eq!(found, [(1, 0.0), (1, 50.0)]);
    assert!(line.unresolved.is_empty());
    // The first drawing is the box's own; the second is a box with the same line.
    let tree = copied(words());
    let line = box_by_id(&tree, "line");
    let [copy] = line.children.as_slice() else {
        panic!("one copy: {:?}", line.children);
    };
    assert_eq!(
        (copy.kind.as_str(), painted(copy, 0.0, 0.0)),
        ("anonymous-block", (50.0, 0.0))
    );
    assert_eq!(copy.text_lines, line.text_lines);
    assert_eq!(copy.text_lines[0].node_id.as_deref(), Some("words"));
    assert!(line.unresolved.is_empty());
}

#[test]
fn the_step_turns_and_scales_around_the_center() {
    let tree = replicator(vec![
        (P::RepeatedCopies, number(2.0)),
        (P::RepeatedCopyTurn, number(90.0)),
        (P::RepeatedCopyScale, number(0.5)),
    ]);
    let copy = &box_by_id(&tree, "c").children[1];
    // A clockwise quarter turn about (50, 50) at half size takes the top-left corner to
    // the right of the center, above it.
    assert_eq!(painted(copy, 0.0, 0.0), (75.0, 25.0));
    assert_eq!(painted(copy, 10.0, 0.0), (75.0, 30.0));
}

#[test]
fn one_copy_is_the_content_alone() {
    let tree = replicator(vec![(P::RepeatedCopies, number(1.0))]);
    assert_eq!(box_by_id(&tree, "c").children.len(), 1);
}

#[test]
fn the_copy_color_tints_every_copy_before_the_steps() {
    // CAReplicatorLayer.h: instanceColor is "the color to multiply the first instance by",
    // and each offset is added to it once per further instance.
    let color = sm::StyleValue::Color {
        value: "#ff800080".to_owned(),
        css: None,
    };
    let tree = replicator(vec![
        (P::RepeatedCopies, number(2.0)),
        (P::RepeatedCopyColor, color.clone()),
        (P::RepeatedCopyBlueStep, number(0.5)),
    ]);
    let copies = &box_by_id(&tree, "c").children;
    let tint = copies[0].copy_tint.expect("first copy tint");
    assert_eq!((tint.red, tint.blue, tint.root), (1.0, 0.0, true));
    assert!((tint.green - 128.0 / 255.0).abs() < 1e-9);
    assert!((tint.opacity - 128.0 / 255.0).abs() < 1e-9);
    let tint = copies[1].copy_tint.expect("second copy tint");
    assert_eq!(tint.blue, 0.5);
    // One copy with a colour is the content alone, tinted.
    let tree = replicator(vec![
        (P::RepeatedCopies, number(1.0)),
        (P::RepeatedCopyColor, color),
    ]);
    let copies = &box_by_id(&tree, "c").children;
    assert_eq!(copies.len(), 1);
    assert!(copies[0].copy_tint.is_some());
}

/// A copy with content of its own, as motion sampling writes it.
fn holder(id: &str, content: Vec<sm::Node>) -> sm::Node {
    sm::Node::Element(element(id, sm::GENERATED_COPY_TAG, content))
}

fn sized(id: &str, width: f64) -> sm::Node {
    let mut node = element(id, "div", Vec::new());
    node.style = vec![
        declaration(P::Width, px(width)),
        declaration(P::Height, px(10.0)),
    ];
    sm::Node::Element(node)
}

fn copies_of(id: &str, style: Vec<(P, sm::StyleValue)>, content: Vec<sm::Node>) -> sm::Node {
    let mut node = element(id, "div", content);
    node.style = style
        .into_iter()
        .map(|(property, value)| declaration(property, value))
        .collect();
    sm::Node::Element(node)
}

#[test]
fn a_copy_with_its_own_content_is_laid_out_as_the_content() {
    let row = |justify: &str| {
        let style = vec![
            (P::Display, keyword("flex")),
            (P::JustifyContent, keyword(justify)),
            (P::Width, px(100.0)),
            (P::PaddingTop, px(5.0)),
            (P::RepeatedCopies, number(3.0)),
            (P::RepeatedCopyOffsetY, px(20.0)),
            (P::RepeatedCopyOpacityStep, number(-0.25)),
        ];
        let content = vec![
            sized("dot", 10.0),
            holder("one", vec![sized("one/dot", 30.0)]),
            holder("two", vec![sized("two/dot", 50.0)]),
        ];
        let tree = layout_test_tree(element("root", "div", vec![copies_of("c", style, content)]));
        let copies = box_by_id(&tree, "c");
        assert_eq!(copies.height, 15.0);
        (copies.children.iter())
            .map(|copy| {
                let (x, y) = painted(copy, copy.x, copy.y);
                let opacity = copy.copy_tint.map_or(1.0, |tint| tint.opacity);
                (copy.id.clone(), x, y, copy.width, opacity)
            })
            .collect::<Vec<_>>()
    };
    let expected = |places: [f64; 3]| {
        vec![
            ("dot".to_owned(), places[0], 5.0, 10.0, 1.0),
            ("one/dot".to_owned(), places[1], 25.0, 30.0, 0.75),
            ("two/dot".to_owned(), places[2], 45.0, 50.0, 0.5),
        ]
    };
    assert_eq!(row("start"), expected([0.0, 0.0, 0.0]));
    assert_eq!(row("end"), expected([90.0, 70.0, 50.0]));
}

/// The boxes named `dot` with their place, own factor and that of the copies around them.
/// A box without a transform of its own lies in that of the nearest box around it, `around`.
fn dots<'n>(node: &'n BoxNode, around: &'n BoxNode, found: &mut Vec<(f64, f64, f64, f64)>) {
    let around = if node.transform.is_some() {
        node
    } else {
        around
    };
    if node.id.ends_with("dot") {
        let (x, _) = painted(around, node.x, node.y);
        let tint = node.copy_tint;
        let (own, outer) = tint.map_or((1.0, 1.0), |tint| (tint.opacity, tint.outer_opacity));
        found.push((x, node.width, own, outer));
    }
    for child in &node.children {
        dots(child, around, found);
    }
}

#[test]
fn copies_within_copies_keep_their_own_step_and_content() {
    let pair = |offset: f64, step: f64| {
        vec![
            (P::Width, px(10.0)),
            (P::RepeatedCopies, number(2.0)),
            (P::RepeatedCopyOffsetX, px(offset)),
            (P::RepeatedCopyOpacityStep, number(step)),
        ]
    };
    let shown = |content: Vec<sm::Node>| {
        let outer = copies_of("outer", pair(100.0, -0.5), content);
        let tree = layout_test_tree(element("root", "div", vec![outer]));
        let mut found = Vec::new();
        dots(&tree.root, &tree.root, &mut found);
        found
    };
    let inner = |id: &str, content| copies_of(id, pair(20.0, -0.25), content);
    // All alike.
    assert_eq!(
        shown(vec![inner("inner", vec![sized("dot", 4.0)])]),
        [
            (0.0, 4.0, 1.0, 1.0),
            (20.0, 4.0, 0.75, 1.0),
            (100.0, 4.0, 0.5, 1.0),
            (120.0, 4.0, 0.75, 0.5)
        ]
    );
    // The inner pair differs, in both copies of the outer one alike.
    let differing = |id: &str, first: f64, second: f64| {
        let other = holder(
            &format!("{id}/one"),
            vec![sized(&format!("{id}/one/dot"), second)],
        );
        inner(id, vec![sized(&format!("{id}/dot"), first), other])
    };
    let widths = |found: Vec<(f64, f64, f64, f64)>| -> Vec<(f64, f64)> {
        found.into_iter().map(|dot| (dot.0, dot.1)).collect()
    };
    assert_eq!(
        widths(shown(vec![differing("inner", 4.0, 5.0)])),
        [(0.0, 4.0), (20.0, 5.0), (100.0, 4.0), (120.0, 5.0)]
    );
    // All four differ.
    let second = holder("late", vec![differing("late/inner", 6.0, 7.0)]);
    assert_eq!(
        widths(shown(vec![differing("inner", 4.0, 5.0), second])),
        [(0.0, 4.0), (20.0, 5.0), (100.0, 6.0), (120.0, 7.0)]
    );
}
