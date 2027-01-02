//! Floats that come after inline content (CSS 2.1 §9.5.1). The expected boxes are measured in
//! Chrome 159.0.8154.112 on blocks 300px wide with lines 24px tall. Only boxes with a given
//! size stand before the floats, so that no font takes part in the numbers.

use super::*;
use sm::StyleProperty as P;

const UNPROVEN: &str = "float: the place beside earlier floats and lines is not proven";

fn item(id: &str, width: f64) -> sm::Node {
    let style = vec![
        (P::Display, keyword("inline-block")),
        (P::Width, px(width)),
        (P::Height, px(16.0)),
    ];
    sm::Node::Element(styled(id, "span", style, vec![]))
}

fn float(id: &str, side: &str, width: f64, height: f64) -> sm::Node {
    let style = vec![
        (P::Float, keyword(side)),
        (P::Width, px(width)),
        (P::Height, px(height)),
    ];
    sm::Node::Element(styled(id, "span", style, vec![]))
}

fn space(id: &str) -> sm::Node {
    text(id, " ")
}

/// A block of 300px in a block formatting context of its own, with a block below it.
fn page(children: Vec<sm::Node>) -> BoxTree {
    let style = vec![
        (P::Display, keyword("flow-root")),
        (P::Width, px(300.0)),
        (P::FontSize, px(16.0)),
        (P::LineHeight, px(24.0)),
    ];
    let below = styled("below", "div", vec![(P::Height, px(10.0))], vec![]);
    layout_test_tree(element(
        "root",
        "div",
        vec![
            sm::Node::Element(styled("block", "div", style, children)),
            sm::Node::Element(below),
        ],
    ))
}

fn place(tree: &BoxTree, id: &str) -> (f64, f64) {
    let node = box_by_id(tree, id);
    assert!(node.unresolved.is_empty(), "{node:?}");
    (node.x, node.y)
}

#[test]
fn a_float_after_an_inline_block_stands_beside_it() {
    let tree = page(vec![item("a", 32.0), float("f", "right", 60.0, 24.0)]);
    assert_eq!(place(&tree, "f"), (240.0, 0.0));
    assert_eq!(box_by_id(&tree, "block").height, 24.0);
    assert_eq!(place(&tree, "below"), (0.0, 24.0));
}

#[test]
fn a_float_after_text_stands_beside_it() {
    let tree = page(vec![
        text("a", "Read more"),
        float("f", "right", 60.0, 24.0),
    ]);
    assert_eq!(place(&tree, "f"), (240.0, 0.0));
    assert_eq!(box_by_id(&tree, "block").height, 24.0);
}

#[test]
fn a_float_before_text_stands_beside_it() {
    let tree = page(vec![
        float("f", "right", 60.0, 24.0),
        text("a", "Read more"),
    ]);
    assert_eq!(place(&tree, "f"), (240.0, 0.0));
    assert_eq!(box_by_id(&tree, "block").height, 24.0);
}

#[test]
fn a_float_that_does_not_fit_beside_the_content_goes_below_the_line() {
    let tree = page(vec![item("a", 270.0), float("f", "right", 60.0, 24.0)]);
    assert_eq!(place(&tree, "f"), (240.0, 24.0));
    assert_eq!(box_by_id(&tree, "block").height, 48.0);
}

/// The space before the float hangs, so a float as wide as the rest of the line fits.
#[test]
fn a_space_before_the_float_takes_no_room() {
    let tree = page(vec![
        item("a", 240.0),
        space("s"),
        float("f", "right", 60.0, 24.0),
    ]);
    assert_eq!(place(&tree, "f"), (240.0, 0.0));
}

#[test]
fn a_float_stands_beside_the_second_line_of_the_content() {
    let tree = page(vec![
        item("a", 200.0),
        space("s"),
        item("b", 150.0),
        float("f", "right", 60.0, 24.0),
    ]);
    assert_eq!(place(&tree, "f"), (240.0, 24.0));
    assert_eq!(box_by_id(&tree, "block").height, 48.0);
}

#[test]
fn content_after_a_float_stays_on_the_line_as_far_as_it_fits() {
    let after = |width| {
        page(vec![
            item("a", 200.0),
            float("f", "right", 60.0, 24.0),
            space("s"),
            item("b", width),
        ])
    };
    let tree = after(20.0);
    assert_eq!(place(&tree, "f"), (240.0, 0.0));
    let (a, b) = (box_by_id(&tree, "a"), box_by_id(&tree, "b"));
    assert_eq!(a.y, b.y);
    assert!(b.x > 200.0);
    let tree = after(80.0);
    assert_eq!(place(&tree, "f"), (240.0, 0.0));
    let (a, b) = (box_by_id(&tree, "a"), box_by_id(&tree, "b"));
    assert_eq!((b.x, b.y), (0.0, a.y + 24.0));
}

#[test]
fn a_left_float_moves_the_content_before_it() {
    let tree = page(vec![item("a", 80.0), float("f", "left", 60.0, 24.0)]);
    assert_eq!(place(&tree, "f"), (0.0, 0.0));
    assert_eq!(box_by_id(&tree, "a").x, 60.0);
}

#[test]
fn two_floats_after_content_share_its_line() {
    let tree = page(vec![
        item("a", 30.0),
        float("f", "right", 60.0, 24.0),
        float("g", "right", 60.0, 24.0),
    ]);
    assert_eq!(place(&tree, "f"), (240.0, 0.0));
    assert_eq!(place(&tree, "g"), (180.0, 0.0));
}

/// A float is never above one before it, even where it would fit.
#[test]
fn a_float_after_one_that_went_below_the_line_goes_below_it_too() {
    let tree = page(vec![
        item("a", 270.0),
        float("f", "right", 60.0, 24.0),
        float("g", "right", 20.0, 24.0),
    ]);
    assert_eq!(place(&tree, "f"), (240.0, 24.0));
    assert_eq!(place(&tree, "g"), (220.0, 24.0));
}

#[test]
fn the_own_margin_of_a_float_is_kept() {
    let mut own = float("f", "right", 60.0, 24.0);
    if let sm::Node::Element(own) = &mut own {
        own.style.push(declaration(P::MarginTop, px(4.0)));
        own.style.push(declaration(P::MarginEnd, px(6.0)));
    }
    let tree = page(vec![item("a", 200.0), space("s"), item("b", 150.0), own]);
    assert_eq!(place(&tree, "f"), (234.0, 28.0));
    assert_eq!(box_by_id(&tree, "block").height, 52.0);
}

/// Chrome puts the second float at x 240, because the first one ends above it. The solver
/// cannot tell, so the place is unknown and not guessed.
#[test]
fn floats_on_different_lines_of_one_content_stay_unknown() {
    let tree = page(vec![
        item("a", 200.0),
        float("f", "right", 60.0, 24.0),
        space("s"),
        item("b", 150.0),
        float("g", "right", 60.0, 24.0),
    ]);
    assert_eq!(place(&tree, "f"), (240.0, 0.0));
    let second = box_by_id(&tree, "g");
    assert!(
        second.unresolved.iter().any(|reason| reason == UNPROVEN),
        "{second:?}"
    );
}

/// A link around a heading, a text and tags that float: the block in the link ends one line
/// and starts another. A link with edges of its own is laid out in parts.
#[test]
fn a_float_in_a_link_with_a_block_stands_beside_the_text_after_the_block() {
    for edges in [vec![], vec![(P::PaddingStart, px(0.0))]] {
        let title = styled("title", "div", vec![(P::Height, px(20.0))], vec![]);
        let children = vec![
            sm::Node::Element(title),
            item("a", 60.0),
            float("f", "right", 60.0, 24.0),
        ];
        let link = styled("link", "a", edges, children);
        let tree = page(vec![sm::Node::Element(link)]);
        assert_eq!(place(&tree, "f"), (240.0, 20.0));
        assert_eq!(box_by_id(&tree, "block").height, 44.0);
    }
}

#[test]
fn a_float_one_sixty_fourth_over_the_available_width_moves_down() {
    for (extra, y) in [(0.0, 0.0), (1.0 / 64.0, 24.0)] {
        let tree = page(vec![
            item("a", 240.0 + extra),
            float("f", "right", 60.0, 24.0),
        ]);
        assert_eq!(place(&tree, "f"), (240.0, y));
        assert!(place(&tree, "a").1 < 24.0);
    }
}

#[test]
fn a_float_counts_only_content_since_the_forced_break() {
    let tree = page(vec![
        item("a", 200.0),
        sm::Node::Element(element("break", "br", vec![])),
        item("b", 200.0),
        float("f", "right", 60.0, 24.0),
    ]);
    assert_eq!(place(&tree, "f"), (240.0, 24.0));
    assert_eq!(box_by_id(&tree, "block").height, 48.0);
}

fn beside_floats(
    viewport: (f64, f64),
    floats: Vec<sm::Node>,
    indent: f64,
    content: &str,
) -> BoxTree {
    let paragraph = styled(
        "p",
        "div",
        vec![
            (P::TextIndent, px(indent)),
            (P::FontSize, px(20.0)),
            (P::LineHeight, px(24.0)),
        ],
        vec![text("body", content)],
    );
    let mut children = floats;
    children.push(sm::Node::Element(paragraph));
    let root = element("root", "div", children);
    let input = LayoutInput {
        component: "component".to_owned(),
        width: viewport.0,
        height: viewport.1,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut measurer = DeterministicTextMeasurer {
        glyph_width_ratio: 0.5,
        ..Default::default()
    };
    layout_model(&test_model(root), &input, &mut measurer).expect("float layout")
}

#[test]
fn the_first_word_and_its_indent_must_fit_between_both_floats() {
    for viewport in [(390.0, 844.0), (1440.0, 920.0)] {
        for (indent, x, y) in [(10.0, 130.0, 0.0), (11.0, 11.0, 24.0)] {
            let tree = beside_floats(
                viewport,
                vec![
                    float("left", "left", 120.0, 24.0),
                    float("right", "right", viewport.0 - 320.0, 24.0),
                ],
                indent,
                "abcdefghijklmnopqrs end",
            );
            let p = box_by_id(&tree, "p");
            // Below both floats the entire phrase fits, including the space.
            if y > 0.0 {
                let [line] = p.text_lines.as_slice() else {
                    panic!("{p:?}")
                };
                assert_eq!(line.text, "abcdefghijklmnopqrs end");
                assert_eq!((line.line, line.x, line.y), (0, x, y));
                assert_eq!(p.height, y + 24.0);
                continue;
            }
            let [first, tail] = p.text_lines.as_slice() else {
                panic!("{p:?}")
            };
            assert_eq!((first.x, first.y, first.width), (x, y, 190.0));
            assert_eq!((tail.x, tail.y), (0.0, y + 24.0));
            assert_eq!(p.height, y + 48.0);
        }
    }
}

#[test]
fn a_wrapped_word_clears_the_full_margin_box_of_a_float() {
    for viewport in [(390.0, 844.0), (1440.0, 920.0)] {
        let mut right = float("right", "right", viewport.0 - 180.0, 24.0);
        if let sm::Node::Element(element) = &mut right {
            element.style.push(declaration(P::MarginBottom, px(12.0)));
        }
        let tree = beside_floats(viewport, vec![right], 0.0, "start abcdefghijklmnopqrs");
        let p = box_by_id(&tree, "p");
        let [first, second] = p.text_lines.as_slice() else {
            panic!("{p:?}")
        };
        assert_eq!((first.x, first.y), (0.0, 0.0));
        assert_eq!((second.line, second.x, second.y), (1, 0.0, 36.0));
    }
}

/// The first line misses the circle, but the second float must clear the entire
/// 100px margin box if its own margin box is wider than the remaining 200px.
#[test]
fn a_wrap_shape_frees_space_for_inline_content_but_not_for_another_float() {
    for (extra, top) in [(0.0, 0.0), (1.0 / 64.0, 100.0)] {
        let mut left = float("left", "left", 100.0, 100.0);
        if let sm::Node::Element(node) = &mut left {
            let circle = r#"{"kind":"clipShape","clips":[{"shape":{"circle":{"radius":{"value":10,"unit":"px"}}},"referenceBox":"marginBox"}]}"#;
            node.style.push(declaration(
                P::WrapShape,
                serde_json::from_str(circle).expect("circle"),
            ));
        }
        let mut right = float("right", "right", 190.0 + extra, 24.0);
        if let sm::Node::Element(node) = &mut right {
            node.style.push(declaration(P::MarginEnd, px(10.0)));
        }
        let tree = page(vec![left, item("word", 80.0), right]);
        assert_eq!(place(&tree, "left"), (0.0, 0.0));
        assert_eq!(box_by_id(&tree, "word").x, 0.0);
        assert_eq!(place(&tree, "right"), (100.0 - extra, top));
    }
}
