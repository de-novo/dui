//! Components with several roots and the width of the root.

use super::*;

fn layout_test_node(root: sm::Node) -> BoxTree {
    let mut model = test_model(element("unused", "div", Vec::new()));
    model.components[0].root = root;
    let mut measurer = DeterministicTextMeasurer::default();
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    layout_model(&model, &input, &mut measurer).expect("layout test node")
}

fn sized_block(id: &str, tag: &str, height: f64, children: Vec<sm::Node>) -> sm::Node {
    let mut node = element(id, tag, children);
    node.style
        .push(declaration(sm::StyleProperty::Height, px(height)));
    sm::Node::Element(node)
}

#[test]
fn multi_root_skip_link_header_main_footer_all_receive_finite_geometry() {
    let skip = sm::Node::Element(element(
        "skip-link",
        "a",
        vec![text("skip-text", "Skip to content")],
    ));
    let root = fragment(
        "page#root",
        vec![
            skip,
            sized_block("hdr", "header", 64.0, vec![text("hdr-t", "Header")]),
            sized_block("main", "main", 300.0, vec![text("main-t", "Main")]),
            sized_block("ftr", "footer", 80.0, vec![text("ftr-t", "Footer")]),
        ],
    );
    let tree = layout_test_node(root);
    assert_eq!(tree.root.id, "page#root");
    assert_eq!(tree.root.kind, "fragment");
    let skip_box = box_by_id(&tree, "skip-link");
    let hdr = box_by_id(&tree, "hdr");
    let main = box_by_id(&tree, "main");
    let ftr = box_by_id(&tree, "ftr");
    for node in [skip_box, hdr, main, ftr] {
        assert!(
            node.x.is_finite()
                && node.y.is_finite()
                && node.width.is_finite()
                && node.height.is_finite(),
            "non-finite box: {node:?}"
        );
        assert!(node.width > 0.0 && node.height > 0.0, "empty box: {node:?}");
    }
    assert!(skip_box.y >= 0.0 && hdr.y > skip_box.y);
    assert!((hdr.width - 500.0).abs() < 0.01);
    assert!((main.y - (hdr.y + 64.0)).abs() < 0.01);
    assert!((main.width - 500.0).abs() < 0.01);
    assert!((ftr.y - (main.y + 300.0)).abs() < 0.01);
    assert!((ftr.width - 500.0).abs() < 0.01);
}

#[test]
fn multi_root_positioned_skip_link_stays_out_of_flow_while_siblings_stack_from_top() {
    let mut skip = element("skip-link", "a", vec![text("skip-text", "Skip to content")]);
    skip.style.push(declaration(
        sm::StyleProperty::Position,
        keyword("absolute"),
    ));
    skip.style
        .push(declaration(sm::StyleProperty::Left, px(-9999.0)));
    skip.style
        .push(declaration(sm::StyleProperty::Top, px(0.0)));
    let root = fragment(
        "astro#root",
        vec![
            sm::Node::Element(skip),
            sized_block("hdr", "header", 64.0, Vec::new()),
            sized_block("main", "main", 240.0, Vec::new()),
            sized_block("ftr", "footer", 48.0, Vec::new()),
        ],
    );
    let tree = layout_test_node(root);
    let skip_box = box_by_id(&tree, "skip-link");
    let hdr = box_by_id(&tree, "hdr");
    let main = box_by_id(&tree, "main");
    let ftr = box_by_id(&tree, "ftr");
    assert!((skip_box.x - (-9999.0)).abs() < 0.01, "{skip_box:?}");
    assert!(skip_box.y.abs() < 0.01, "{skip_box:?}");
    assert!(
        skip_box.width > 0.0 && skip_box.height > 0.0,
        "{skip_box:?}"
    );
    assert!(hdr.y.abs() < 0.01, "header must start at top: {hdr:?}");
    assert!((main.y - 64.0).abs() < 0.01, "{main:?}");
    assert!((ftr.y - 304.0).abs() < 0.01, "{ftr:?}");
}

#[test]
fn multi_root_react_fragment_and_nested_fragments_with_whitespace_stack_in_order() {
    let nested = fragment(
        "nested#frag",
        vec![
            sized_block("sec-a", "section", 40.0, Vec::new()),
            text("ws-inner", "\n  "),
            sized_block("sec-b", "section", 60.0, Vec::new()),
        ],
    );
    let root = fragment(
        "react#root",
        vec![
            text("ws-lead", "   \n"),
            nested,
            text("ws-mid", "  "),
            sized_block("aside-c", "aside", 50.0, Vec::new()),
            text("ws-trail", "\n"),
        ],
    );
    let tree = layout_test_node(root);
    assert_eq!(tree.root.children.len(), 3, "{:?}", tree.root.children);
    let a = box_by_id(&tree, "sec-a");
    let b = box_by_id(&tree, "sec-b");
    let c = box_by_id(&tree, "aside-c");
    assert!(a.y.abs() < 0.01 && (a.height - 40.0).abs() < 0.01);
    assert!((b.y - 40.0).abs() < 0.01 && (b.height - 60.0).abs() < 0.01);
    assert!((c.y - 100.0).abs() < 0.01 && (c.height - 50.0).abs() < 0.01);
}

#[test]
fn multi_root_mixed_text_and_element_roots_preserve_all_content() {
    let root = fragment(
        "mixed#root",
        vec![
            text("intro", "Intro text"),
            sized_block("body", "section", 100.0, Vec::new()),
            text("outro", "Outro text"),
        ],
    );
    let tree = layout_test_node(root);
    assert_eq!(tree.root.children.len(), 3, "{:?}", tree.root.children);
    let intro = &tree.root.children[0];
    let body = box_by_id(&tree, "body");
    let outro = &tree.root.children[2];
    assert_eq!(intro.kind, "anonymous-block");
    assert!(
        intro
            .text_lines
            .iter()
            .any(|line| line.text.contains("Intro"))
    );
    assert!(intro.height > 0.0 && body.y >= intro.height - 0.01);
    assert!((body.height - 100.0).abs() < 0.01);
    assert_eq!(outro.kind, "anonymous-block");
    assert!(
        outro
            .text_lines
            .iter()
            .any(|line| line.text.contains("Outro"))
    );
    assert!((outro.y - (body.y + 100.0)).abs() < 0.01);
}

#[test]
fn multi_root_inline_elements_share_single_inline_formatting_context() {
    let root = fragment(
        "inline#root",
        vec![
            sm::Node::Element(element("first", "span", vec![text("t1", "Hello ")])),
            sm::Node::Element(element("second", "span", vec![text("t2", "world")])),
        ],
    );
    let tree = layout_test_node(root);
    let first = box_by_id(&tree, "first");
    let second = box_by_id(&tree, "second");
    assert!(first.width > 0.0 && first.height > 0.0, "{first:?}");
    assert!(second.width > 0.0 && second.height > 0.0, "{second:?}");
    assert!(
        second.x >= first.x + first.width - 0.5,
        "inline siblings should sit side-by-side: first={first:?}, second={second:?}"
    );
    assert!((first.y - second.y).abs() < 1.0, "{first:?} vs {second:?}");
}

#[test]
fn single_element_inside_fragment_keeps_unwrapped_root_compatibility() {
    let root = fragment(
        "single#root",
        vec![
            text("ws-1", " \n "),
            sized_block("only", "main", 120.0, Vec::new()),
            text("ws-2", " "),
        ],
    );
    let tree = layout_test_node(root);
    assert_eq!(tree.root.id, "only");
    assert_eq!(tree.root.kind, "element");
    assert_eq!(tree.root.tag.as_deref(), Some("main"));
    assert!((tree.root.height - 120.0).abs() < 0.01);
}

#[test]
fn display_contents_root_with_multiple_children_lays_out_all_children() {
    let mut wrapper = element(
        "wrapper",
        "div",
        vec![
            sized_block("hdr", "header", 50.0, Vec::new()),
            sized_block("main", "main", 100.0, Vec::new()),
        ],
    );
    wrapper
        .style
        .push(declaration(sm::StyleProperty::Display, keyword("contents")));
    let tree = layout_test_tree(wrapper);
    let hdr = box_by_id(&tree, "hdr");
    let main = box_by_id(&tree, "main");
    assert!(hdr.y.abs() < 0.01 && (hdr.height - 50.0).abs() < 0.01);
    assert!((main.y - 50.0).abs() < 0.01 && (main.height - 100.0).abs() < 0.01);
}

#[test]
fn multi_root_fragment_still_applies_svg_child_geometry() {
    let mut rect = element("svg-rect", "rect", Vec::new());
    let lit = |s: &str| sm::Expr::Literal {
        value: serde_json::Value::String(s.to_owned()),
    };
    rect.props.insert("x".to_owned(), lit("2"));
    rect.props.insert("y".to_owned(), lit("4"));
    rect.props.insert("width".to_owned(), lit("10"));
    rect.props.insert("height".to_owned(), lit("12"));
    let mut svg = element("icon", "svg", vec![sm::Node::Element(rect)]);
    svg.props.insert("viewBox".to_owned(), lit("0 0 24 24"));
    svg.style
        .push(declaration(sm::StyleProperty::Display, keyword("block")));
    svg.style
        .push(declaration(sm::StyleProperty::Width, px(24.0)));
    svg.style
        .push(declaration(sm::StyleProperty::Height, px(24.0)));
    let root = fragment(
        "svg-page#root",
        vec![
            sized_block("hdr", "header", 40.0, vec![sm::Node::Element(svg)]),
            sized_block("main", "main", 100.0, Vec::new()),
        ],
    );
    let tree = layout_test_node(root);
    let rect_box = box_by_id(&tree, "svg-rect");
    assert!((rect_box.width - 10.0).abs() < 0.01, "{rect_box:?}");
    assert!((rect_box.height - 12.0).abs() < 0.01, "{rect_box:?}");
}

fn padded_auto_width_root(display: &str, box_sizing: &str) -> sm::Element {
    use sm::StyleProperty as P;
    let mut root = element(
        "root",
        "main",
        vec![sm::Node::Element(element(
            "child",
            "div",
            vec![text("child-text", "card")],
        ))],
    );
    root.style = vec![
        declaration(P::Display, keyword(display)),
        declaration(P::BoxSizing, keyword(box_sizing)),
        declaration(P::PaddingStart, px(24.0)),
        declaration(P::PaddingEnd, px(24.0)),
        declaration(P::BorderLeftWidth, px(2.0)),
        declaration(P::BorderLeftStyle, keyword("solid")),
        declaration(P::BorderRightWidth, px(2.0)),
        declaration(P::BorderRightStyle, keyword("solid")),
    ];
    if display == "flex" {
        root.style
            .push(declaration(P::Direction, keyword("column")));
    }
    root
}

/// CSS 2.1 §10.3.3: an auto-width root's margin box fills the definite containing
/// width. Its horizontal padding and border sit inside that width in either
/// `box-sizing`, never outside it.
#[test]
fn padded_auto_width_root_border_box_fills_the_viewport_width() {
    for display in ["block", "flex"] {
        for box_sizing in ["content-box", "border-box"] {
            let tree = layout_test_tree(padded_auto_width_root(display, box_sizing));
            let root = &tree.root;
            let case = format!("{display} {box_sizing}: {root:?}");
            assert!((root.x - 0.0).abs() < 0.01, "{case}");
            assert!((root.width - 500.0).abs() < 0.01, "{case}");
            assert!((root.padding.left - 24.0).abs() < 0.01, "{case}");
            assert!((root.border.right - 2.0).abs() < 0.01, "{case}");
            let child = box_by_id(&tree, "child");
            assert!((child.x - 26.0).abs() < 0.01, "{case}: {child:?}");
            assert!((child.width - 448.0).abs() < 0.01, "{case}: {child:?}");
        }
    }
}

#[test]
fn auto_width_root_margins_shrink_its_border_box_inside_the_viewport() {
    use sm::StyleProperty as P;
    for box_sizing in ["content-box", "border-box"] {
        let mut root = padded_auto_width_root("flex", box_sizing);
        root.style.extend([
            declaration(P::MarginStart, px(10.0)),
            declaration(P::MarginEnd, px(30.0)),
        ]);
        let tree = layout_test_tree(root);
        let root = &tree.root;
        assert!((root.width - 460.0).abs() < 0.01, "{box_sizing}: {root:?}");
        let child = box_by_id(&tree, "child");
        assert!(
            (child.width - 408.0).abs() < 0.01,
            "{box_sizing}: {child:?}"
        );
    }
}

/// A dialog that is a component of its own. Chrome 159 centers it once: in 1280x833 a box of
/// 560x386.5 is at (360, 223.25), what is absolute in it counts from it, and what is fixed from
/// the page.
#[test]
fn a_fixed_root_has_its_offset_once() {
    use sm::StyleProperty as P;
    let placed = |id: &str, position: &str| {
        let style = vec![
            (P::Position, keyword(position)),
            (P::Left, px(10.0)),
            (P::Top, px(20.0)),
            (P::Width, px(5.0)),
            (P::Height, px(5.0)),
        ];
        sm::Node::Element(styled(id, "div", style, vec![]))
    };
    for layer in [None, Some((P::TopLayer, keyword("auto")))] {
        let mut style = vec![
            (P::Position, keyword("fixed")),
            (P::Width, px(200.0)),
            (P::Height, px(100.0)),
        ];
        style.extend([P::Left, P::Right, P::Top, P::Bottom].map(|side| (side, px(0.0))));
        let margins = [P::MarginStart, P::MarginEnd, P::MarginTop, P::MarginBottom];
        style.extend(margins.map(|side| (side, keyword("auto"))));
        style.extend(layer);
        let children = vec![
            sized_block("inside", "div", 9.0, vec![]),
            placed("absolute", "absolute"),
            placed("fixed", "fixed"),
        ];
        let tree = layout_test_node(sm::Node::Element(styled("root", "div", style, children)));
        let at = |id: &str| {
            let node = box_by_id(&tree, id);
            (node.x, node.y)
        };
        assert_eq!(at("root"), (150.0, 200.0));
        assert_eq!(at("inside"), (150.0, 200.0));
        assert_eq!(at("absolute"), (160.0, 220.0));
        assert_eq!(at("fixed"), (10.0, 20.0));
    }
}
