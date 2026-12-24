//! `::first-letter` boxes (CSS Pseudo-Elements 4 §2.3). Expected values were measured in
//! Chrome 159 with `font: 10px/12px monospace`, `letter-spacing: -0.822px` and
//! `word-spacing: -2.4px` on the text and the letter spacing of the larger letter set so
//! that every glyph has the deterministic measurer's 0.52em advance.

use super::*;
use sm::StyleProperty as P;

fn letter(host: &str, style: Vec<sm::StyleDeclaration>) -> sm::Node {
    let mut letter = element(
        &format!("{host}::first-letter"),
        sm::GENERATED_FIRST_LETTER_TAG,
        vec![],
    );
    letter.style = style;
    sm::Node::Element(letter)
}

fn block(children: Vec<sm::Node>, letter_style: Vec<sm::StyleDeclaration>) -> BoxTree {
    let mut root = element("root", "div", children);
    root.style.extend([
        declaration(P::Width, px(200.0)),
        declaration(P::FontSize, px(10.0)),
        declaration(P::LineHeight, px(12.0)),
    ]);
    root.generated_boxes = Some(Box::new(sm::GeneratedBoxes {
        first_letter: Some(letter("root", letter_style)),
        ..Default::default()
    }));
    layout_test_tree(root)
}

/// (text, x) of every fragment of every box, in tree order, relative to the root.
fn fragments(tree: &BoxTree) -> Vec<(String, f64)> {
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    let mut out = Vec::new();
    for node in boxes {
        for line in &node.text_lines {
            out.push((line.text.clone(), node.x + line.x));
        }
    }
    out
}

fn x_of(tree: &BoxTree, text: &str) -> f64 {
    fragments(tree)
        .into_iter()
        .find(|(fragment, _)| fragment.starts_with(text))
        .map(|(_, x)| x)
        .unwrap_or_else(|| panic!("no fragment {text}: {:?}", fragments(tree)))
}

fn big() -> Vec<sm::StyleDeclaration> {
    vec![declaration(P::FontSize, px(20.0))]
}

#[test]
fn the_first_letter_box_has_its_own_font_and_edges() {
    let mut style = big();
    style.extend([
        declaration(P::MarginEnd, px(3.0)),
        declaration(P::PaddingStart, px(2.0)),
        declaration(P::PaddingEnd, px(2.0)),
        declaration(P::BorderLeftWidth, px(1.0)),
        declaration(P::BorderLeftStyle, keyword("solid")),
        declaration(P::BorderRightWidth, px(1.0)),
        declaration(P::BorderRightStyle, keyword("solid")),
    ]);
    let tree = block(vec![text("t", "Hello world")], style);
    let letter = box_by_id(&tree, "root::first-letter");
    assert!((letter.x - 0.0).abs() < 0.05, "{letter:?}");
    assert!(
        (x_of(&tree, "H") - 3.0).abs() < 0.05,
        "{:?}",
        fragments(&tree)
    );
    assert!(
        (x_of(&tree, "ello") - 19.4).abs() < 0.05,
        "{:?}",
        fragments(&tree)
    );
}

#[test]
fn punctuation_before_the_letter_belongs_to_it() {
    let tree = block(vec![text("t", "\"(Hello)\" world")], big());
    assert!(
        (x_of(&tree, "\"(H") - 0.0).abs() < 0.05,
        "{:?}",
        fragments(&tree)
    );
    assert!(
        (x_of(&tree, "ello") - 31.2).abs() < 0.05,
        "{:?}",
        fragments(&tree)
    );
}

#[test]
fn the_letter_can_come_from_a_before_box_or_a_descendant() {
    let mut before = element("root::before", sm::GENERATED_BEFORE_TAG, vec![]);
    before.children.push(text("root::before/text", "ab "));
    let mut root = element("root", "div", vec![text("t", "Hello world")]);
    root.style.extend([
        declaration(P::Width, px(200.0)),
        declaration(P::FontSize, px(10.0)),
        declaration(P::LineHeight, px(12.0)),
    ]);
    root.generated_boxes = Some(Box::new(sm::GeneratedBoxes {
        before: Some(sm::Node::Element(before)),
        first_letter: Some(letter("root", big())),
        ..Default::default()
    }));
    let tree = layout_test_tree(root);
    assert!(
        (x_of(&tree, "Hello") - 18.4).abs() < 0.05,
        "{:?}",
        fragments(&tree)
    );
    // Leading white space is skipped and the search enters a span.
    let span = element("s", "span", vec![text("s-text", "Hi")]);
    let tree = block(
        vec![
            text("lead", "  "),
            sm::Node::Element(span),
            text("t", " there"),
        ],
        big(),
    );
    assert!(
        (x_of(&tree, "i") - 10.4).abs() < 0.05,
        "{:?}",
        fragments(&tree)
    );
    let paragraph = element("p", "p", vec![text("t", "Hello world")]);
    let tree = block(vec![sm::Node::Element(paragraph)], big());
    assert!(
        (x_of(&tree, "ello") - 10.4).abs() < 0.05,
        "{:?}",
        fragments(&tree)
    );
}

#[test]
fn a_floating_first_letter_shortens_the_lines_beside_it() {
    let tree = block(
        vec![text("t", &vec!["aa"; 50].join(" "))],
        vec![
            declaration(P::Float, keyword("left")),
            declaration(P::FontSize, px(30.0)),
            declaration(P::LineHeight, px(30.0)),
            declaration(P::MarginEnd, px(2.0)),
        ],
    );
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    let mut starts: Vec<(f64, f64)> = boxes
        .iter()
        .filter(|node| node.id != "root::first-letter")
        .flat_map(|node| {
            node.text_lines
                .iter()
                .map(|line| (node.y + line.y, node.x + line.x))
        })
        .collect();
    starts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    starts.dedup_by(|a, b| (a.0 - b.0).abs() < 0.01);
    let starts: Vec<f64> = starts.iter().map(|(_, x)| *x).collect();
    // Chrome: the 15.6px letter and its 2px margin push three lines to 17.6.
    assert!(
        starts.len() > 3
            && starts[..3].iter().all(|x| (x - 17.6).abs() < 0.05)
            && starts[3].abs() < 0.05,
        "{starts:?} {:?}",
        box_by_id(&tree, "root::first-letter")
    );
}

#[test]
fn no_letter_no_box() {
    let image = element("i", "img", vec![]);
    let tree = block(vec![sm::Node::Element(image), text("t", "Hello")], big());
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    assert!(boxes.iter().all(|node| node.id != "root::first-letter"));
}

fn edged() -> Vec<sm::StyleDeclaration> {
    vec![
        declaration(P::FontSize, px(20.0)),
        declaration(P::MarginEnd, px(7.0)),
        declaration(P::PaddingStart, px(3.0)),
        declaration(P::PaddingEnd, px(3.0)),
    ]
}

#[test]
fn a_nested_block_with_its_own_rule_takes_the_letter_once() {
    // Chrome 160 gives `<div class=e><p class=e>Hello</p></div>` the same boxes as a single
    // `p.e`: one letter, from the inner rule.
    let mut inner = element("p", "p", vec![text("t", "Hello world")]);
    inner.generated_boxes = Some(Box::new(sm::GeneratedBoxes {
        first_letter: Some(letter("p", edged())),
        ..Default::default()
    }));
    let nested = block(vec![sm::Node::Element(inner)], edged());
    let single = block(
        vec![sm::Node::Element(element(
            "p",
            "p",
            vec![text("t", "Hello world")],
        ))],
        edged(),
    );
    let mut boxes = Vec::new();
    flatten_boxes(&nested.root, &mut boxes);
    let letters: Vec<&str> = boxes
        .iter()
        .filter(|node| node.tag.as_deref() == Some(sm::GENERATED_FIRST_LETTER_TAG))
        .map(|node| node.id.as_str())
        .collect();
    assert_eq!(letters, ["p::first-letter"]);
    // 3px padding, the 10.4px H, 3px padding and a 7px margin.
    assert!(
        (x_of(&single, "ello") - 23.4).abs() < 0.05,
        "{:?}",
        fragments(&single)
    );
    assert!(
        (x_of(&nested, "ello") - 23.4).abs() < 0.05,
        "{:?}",
        fragments(&nested)
    );
}

#[test]
fn a_list_host_takes_the_letter_of_its_first_item() {
    // Chrome 160 enlarges the H of `<ul><li>Hello</li></ul>` for `ul::first-letter`; the
    // marker is not part of the letter search.
    let mut item = element("li", "li", vec![text("t", "Hello")]);
    item.marker = Some(Box::new(sm::ListMarker {
        position: sm::ListMarkerPosition::Outside,
        content: sm::ListMarkerContent::None,
        font: sm::ListMarkerFont::Unresolved {
            reason: "test".into(),
        },
        color: None,
        location: location(),
    }));
    let tree = block(vec![sm::Node::Element(item)], big());
    assert!(
        (x_of(&tree, "ello") - 10.4).abs() < 0.05,
        "{:?}",
        fragments(&tree)
    );
    assert!(box_by_id(&tree, "root::first-letter").width > 10.0);
}
