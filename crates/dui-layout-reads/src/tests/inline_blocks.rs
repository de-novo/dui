//! Reads beside elements whose display is `inline` and that hold a block.

use super::*;
use crate::measurement_boxes;
use dui_layout::BoxTree;

/// What a test changes about the parent, the `span` in it and the block in that.
type Change<'a> = &'a dyn Fn(&mut sm::Element, &mut sm::Element, &mut sm::Element);

/// The boxes that are proven in `<div><span><div></div></span><div></div></div>`, where the
/// first box in the `span` is moved out of it by `margin: -10px`.
fn proven_around_span(parent: &str, block: &str, change: Change<'_>) -> Vec<String> {
    let mut inner = element("block", "div", vec![]);
    display(&mut inner, block);
    xpath(&mut inner, "/div[1]/span[1]/div[1]");
    let mut span = element("span", "span", vec![]);
    xpath(&mut span, "/div[1]/span[1]");
    let mut read = element("read", "div", vec![]);
    xpath(&mut read, "/div[1]/div[1]");
    let mut root = element("root", "div", vec![]);
    display(&mut root, parent);
    xpath(&mut root, "/div[1]");
    change(&mut root, &mut span, &mut inner);
    span.children.push(sm::Node::Element(inner));
    root.children.push(sm::Node::Element(span));
    root.children.push(sm::Node::Element(read));
    let root = sm::Node::Element(root);

    let block_box = test_box("block", "div", -10.0, -10.0, 120.0, 40.0, vec![]);
    let span_box = test_box("span", "span", -10.0, -10.0, 120.0, 40.0, vec![block_box]);
    let read_box = test_box("read", "div", 0.0, 20.0, 100.0, 20.0, vec![]);
    let tree = BoxTree {
        component: "root".to_owned(),
        viewport: dui_layout::Size2 {
            width: 100.0,
            height: 100.0,
        },
        root: test_box(
            "root",
            "div",
            0.0,
            0.0,
            100.0,
            40.0,
            vec![span_box, read_box],
        ),
    };
    let facts = LayoutFacts::from([
        ("root".into(), fact(parent)),
        ("span".into(), fact("inline")),
        ("block".into(), fact(block)),
        ("read".into(), fact("block")),
    ]);
    let (boxes, _) = measurement_boxes(
        measurement_elements(&root, None, None, None),
        &tree,
        &facts,
        &BTreeMap::new(),
        true,
        None,
        &Default::default(),
    );
    boxes.keys().cloned().collect()
}

const PARENT: &str = "/div[1]";
const SPAN: &str = "/div[1]/span[1]";
const BLOCK: &str = "/div[1]/span[1]/div[1]";
const BESIDE: &str = "/div[1]/div[1]";

fn words() -> sm::Node {
    sm::Node::Text(sm::Text {
        id: "words".to_owned(),
        location: location(),
        parts: vec![sm::Expr::Literal {
            value: "Two words".into(),
        }],
    })
}

/// CSS Display 3 §2.7: an item of a flex or grid box is a block, whatever its `display`
/// says, so no line of it is broken around the block that it holds.
#[test]
fn an_item_that_holds_a_block_does_not_hold_back_the_boxes_beside_it() {
    let text = |_: &mut sm::Element, span: &mut sm::Element, _: &mut sm::Element| {
        span.children.push(words());
    };
    for parent in ["flex", "grid"] {
        let proven = proven_around_span(parent, "block", &text);
        assert!(proven.contains(&BESIDE.to_owned()), "{parent}: {proven:?}");
    }
    let proven = proven_around_span("block", "block", &text);
    assert!(!proven.contains(&BESIDE.to_owned()), "{proven:?}");
}

/// CSS 2.1 §9.4.2: a line without text, margins, borders and padding has no height. No font
/// moves the block or what is beside it. The box of the `span` itself is not the one of the block.
#[test]
fn an_inline_box_around_only_blocks_leaves_only_its_own_rectangle_unproven() {
    for block in ["block", "flex", "grid"] {
        let proven = proven_around_span("block", block, &|_, _, inner| {
            number_style(inner, sm::StyleProperty::MarginTop, "margin-top", -10.0);
            number_style(inner, sm::StyleProperty::MarginStart, "margin-left", -10.0);
        });
        for box_of in [PARENT, BLOCK, BESIDE] {
            assert!(proven.contains(&box_of.to_owned()), "{block}: {proven:?}");
        }
        assert!(!proven.contains(&SPAN.to_owned()), "{block}: {proven:?}");
    }
}

#[test]
fn anything_on_the_lines_beside_the_block_still_holds_back_the_other_boxes() {
    use sm::StyleProperty as P;
    let changes: [(&str, Change<'_>); 8] = [
        ("text in it", &|_, span, _| span.children.push(words())),
        ("text beside it", &|root, _, _| root.children.push(words())),
        ("an inline box beside it", &|root, _, _| {
            let mut other = element("other", "b", vec![words()]);
            xpath(&mut other, "/div[1]/b[1]");
            root.children.push(sm::Node::Element(other));
        }),
        ("border", &|_, span, _| {
            number_style(span, P::BorderWidth, "border-width", 2.0);
        }),
        ("padding", &|_, span, _| {
            number_style(span, P::PaddingStart, "padding-left", 2.0);
        }),
        ("margin", &|_, span, _| {
            number_style(span, P::MarginEnd, "margin-right", 2.0);
        }),
        ("unresolved padding", &|_, span, _| {
            unresolved_style(span, P::PaddingEnd, "padding-right", "var(--gap)");
        }),
        ("position", &|_, span, _| {
            keyword_style(span, P::Position, "position", "relative");
        }),
    ];
    for (name, change) in changes {
        let proven = proven_around_span("block", "flex", change);
        assert!(!proven.contains(&BESIDE.to_owned()), "{name}: {proven:?}");
    }
}
