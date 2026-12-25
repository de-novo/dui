//! Floats and the lines beside them.

use super::*;

fn sized_float(id: &str, side: &str, width: f64, height: f64) -> sm::Element {
    let mut float_box = element(id, "div", vec![text(&format!("{id}-text"), "F")]);
    float_box.style.extend([
        declaration(sm::StyleProperty::Float, keyword(side)),
        declaration(sm::StyleProperty::Width, px(width)),
        declaration(sm::StyleProperty::Height, px(height)),
    ]);
    float_box
}

#[test]
fn floats_place_left_and_right_and_count_toward_root_bfc_height() {
    // Chrome-measured reference geometry at a 500px containing block (CSS 2.1 §9.5.1):
    // the left float's border box is (0,0,100,80) and the right float's is
    // (410,0,90,50). When the floats are direct children of the document root,
    // Chrome measures the root element height as 80px (§10.6.7).
    let following = element(
        "following",
        "div",
        vec![text("following-text", "following")],
    );
    let root = element(
        "root",
        "div",
        vec![
            sm::Node::Element(sized_float("float-left", "left", 100.0, 80.0)),
            sm::Node::Element(sized_float("float-right", "right", 90.0, 50.0)),
            sm::Node::Element(following),
        ],
    );
    let tree = layout_test_tree(root);
    let left = box_by_id(&tree, "float-left");
    let right = box_by_id(&tree, "float-right");
    let following = box_by_id(&tree, "following");
    assert_eq!(
        (left.x, left.y, left.width, left.height),
        (0.0, 0.0, 100.0, 80.0)
    );
    assert_eq!(
        (right.x, right.y, right.width, right.height),
        (410.0, 0.0, 90.0, 50.0)
    );
    assert_eq!((following.x, following.y), (0.0, 0.0));
    assert_eq!(tree.root.height, 80.0);
}

#[test]
fn logical_float_values_resolve_through_writing_direction() {
    let ltr_root = element(
        "root",
        "div",
        vec![sm::Node::Element(sized_float(
            "inline-end-ltr",
            "inline-end",
            90.0,
            50.0,
        ))],
    );
    assert_eq!(
        box_by_id(&layout_test_tree(ltr_root), "inline-end-ltr").x,
        410.0
    );

    let mut rtl_float = sized_float("inline-start-rtl", "inline-start", 90.0, 50.0);
    rtl_float.style.push(declaration(
        sm::StyleProperty::WritingDirection,
        keyword("rtl"),
    ));
    // CSS Logical 1 §3.1, measured in Chrome: the containing block's direction decides,
    // so an rtl float in an ltr block starts at the left.
    let ltr_block = element("root", "div", vec![sm::Node::Element(rtl_float)]);
    assert_eq!(
        box_by_id(&layout_test_tree(ltr_block), "inline-start-rtl").x,
        0.0
    );
    let mut rtl_root = element(
        "root",
        "div",
        vec![sm::Node::Element(sized_float(
            "inline-start-in-rtl",
            "inline-start",
            90.0,
            50.0,
        ))],
    );
    rtl_root.style.push(declaration(
        sm::StyleProperty::WritingDirection,
        keyword("rtl"),
    ));
    assert_eq!(
        box_by_id(&layout_test_tree(rtl_root), "inline-start-in-rtl").x,
        410.0
    );
}

#[test]
fn absolute_positioned_elements_do_not_float_or_shorten_lines() {
    let mut absolute = sized_float("absolute-float", "left", 100.0, 80.0);
    absolute.style.push(declaration(
        sm::StyleProperty::Position,
        keyword("absolute"),
    ));
    let mut paragraph = element("paragraph", "div", vec![text("paragraph-text", "aa")]);
    paragraph.style.extend([
        declaration(sm::StyleProperty::FontSize, px(10.0)),
        declaration(sm::StyleProperty::LineHeight, px(12.0)),
    ]);
    let root = element(
        "root",
        "div",
        vec![sm::Node::Element(absolute), sm::Node::Element(paragraph)],
    );
    let tree = layout_test_tree(root);
    assert_eq!(box_by_id(&tree, "paragraph").text_lines[0].x, 0.0);
}

#[test]
fn proven_float_inside_inline_content_splits_and_places() {
    let mut float_box = element("inline-float", "span", vec![text("inline-float-text", "F")]);
    float_box.style.extend([
        declaration(sm::StyleProperty::Float, keyword("left")),
        declaration(sm::StyleProperty::Width, px(40.0)),
        declaration(sm::StyleProperty::Height, px(20.0)),
    ]);
    let mut paragraph = element(
        "paragraph",
        "p",
        vec![
            text("before-text", "before"),
            sm::Node::Element(float_box),
            text("after-text", "after"),
        ],
    );
    paragraph.style.extend([
        declaration(sm::StyleProperty::Width, px(300.0)),
        declaration(sm::StyleProperty::FontSize, px(10.0)),
        declaration(sm::StyleProperty::LineHeight, px(10.0)),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(paragraph)]);
    let tree = layout_test_tree(root);
    let float_box = box_by_id(&tree, "inline-float");
    assert_eq!(float_box.x, 0.0, "{float_box:?}");
    assert_eq!((float_box.width, float_box.height), (40.0, 20.0));
    assert!(float_box.unresolved.is_empty(), "{float_box:?}");
}

#[test]
fn unproven_float_inside_inline_content_stays_unknown() {
    let mut float_box = element("inline-float", "span", vec![text("inline-float-text", "F")]);
    float_box.style.extend([
        declaration(
            sm::StyleProperty::Float,
            sm::StyleValue::Unresolved {
                text: "float:var(--side)".to_owned(),
                reason: "test unproven float".to_owned(),
                refinement: None,
            },
        ),
        declaration(sm::StyleProperty::Width, px(40.0)),
        declaration(sm::StyleProperty::Height, px(20.0)),
    ]);
    let paragraph = element(
        "paragraph",
        "p",
        vec![
            text("before-text", "before"),
            sm::Node::Element(float_box),
            text("after-text", "after"),
        ],
    );
    let root = element("root", "div", vec![sm::Node::Element(paragraph)]);
    let tree = layout_test_tree(root);
    let float_box = box_by_id(&tree, "inline-float");
    assert!(
        float_box
            .unresolved
            .iter()
            .any(|reason| reason.as_str() == "float: test unproven float"),
        "{float_box:?}"
    );
}

#[test]
fn float_inside_atomic_inline_content_uses_independent_layout() {
    let mut inner = element("inner-float", "span", vec![text("inner-float-text", "F")]);
    inner.style.extend([
        declaration(sm::StyleProperty::Float, keyword("left")),
        declaration(sm::StyleProperty::Width, px(40.0)),
        declaration(sm::StyleProperty::Height, px(20.0)),
    ]);
    let mut outer = element("outer-inline-block", "span", vec![sm::Node::Element(inner)]);
    outer.style.push(declaration(
        sm::StyleProperty::Display,
        keyword("inline-block"),
    ));
    let paragraph = element(
        "paragraph",
        "p",
        vec![
            text("before-text", "before"),
            sm::Node::Element(outer),
            text("after-text", "after"),
        ],
    );
    let root = element("root", "div", vec![sm::Node::Element(paragraph)]);
    let tree = layout_test_tree(root);
    let outer = box_by_id(&tree, "outer-inline-block");
    let inner = box_by_id(&tree, "inner-float");
    assert!(
        outer.unresolved.is_empty()
            && inner.unresolved.is_empty()
            && (outer.width - 40.0).abs() < 0.01
            && (outer.height - 20.0).abs() < 0.01
            && (inner.width - 40.0).abs() < 0.01
            && (inner.height - 20.0).abs() < 0.01,
        "{inner:?} in {outer:?}"
    );
}

#[test]
fn clear_left_moves_a_block_below_the_left_float() {
    // Chrome reference geometry (CSS 2.1 §9.5.2): with a 100x80 left float, the
    // clearing block's top border edge starts at y=80 rather than y=0.
    let mut clearing = element("clearing", "div", vec![text("clearing-text", "clear")]);
    clearing
        .style
        .push(declaration(sm::StyleProperty::Clear, keyword("left")));
    let root = element(
        "root",
        "div",
        vec![
            sm::Node::Element(sized_float("float-left", "left", 100.0, 80.0)),
            sm::Node::Element(clearing),
        ],
    );
    let tree = layout_test_tree(root);
    assert_eq!(box_by_id(&tree, "clearing").y, 80.0);
}

#[test]
fn auto_width_float_shrinks_to_fit_its_contents() {
    // Chrome reference geometry (CSS 2.1 §10.3.5): this float's preferred width is
    // its 120px child and the 500px available width is larger, so its used width is 120px.
    let mut child = element("float-child", "div", vec![]);
    child.style.extend([
        declaration(sm::StyleProperty::Width, px(120.0)),
        declaration(sm::StyleProperty::Height, px(20.0)),
    ]);
    let mut float_box = element("float", "div", vec![sm::Node::Element(child)]);
    float_box
        .style
        .push(declaration(sm::StyleProperty::Float, keyword("left")));
    let root = element("root", "div", vec![sm::Node::Element(float_box)]);
    let tree = layout_test_tree(root);
    let float_box = box_by_id(&tree, "float");
    assert_eq!((float_box.width, float_box.height), (120.0, 20.0));
}

#[test]
fn auto_width_float_leaf_shrinks_below_the_containing_block_width() {
    let mut float_box = element("float-leaf", "div", vec![text("float-leaf-text", "aa")]);
    float_box.style.extend([
        declaration(sm::StyleProperty::Float, keyword("left")),
        declaration(sm::StyleProperty::Width, keyword("auto")),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(float_box)]);
    let tree = layout_test_tree(root);
    let width = box_by_id(&tree, "float-leaf").width;
    assert!(
        width < 100.0,
        "float leaf width {width} should shrink to its text"
    );
}

#[test]
fn overflow_hidden_bfc_height_includes_float_descendants() {
    // Chrome reference geometry (CSS 2.1 §10.6.7): an overflow:hidden BFC root whose
    // only child is a 100x80 float has automatic height 80px.
    let mut bfc = element(
        "bfc",
        "div",
        vec![sm::Node::Element(sized_float(
            "float-left",
            "left",
            100.0,
            80.0,
        ))],
    );
    bfc.style
        .push(declaration(sm::StyleProperty::OverflowX, keyword("hidden")));
    let root = element("root", "div", vec![sm::Node::Element(bfc)]);
    let tree = layout_test_tree(root);
    assert_eq!(box_by_id(&tree, "bfc").height, 80.0);
}

#[test]
fn line_boxes_shorten_beside_floats_and_resume_below_them() {
    // Chrome-measured reference behavior at 500px width with 10px/12px sans-serif text
    // (CSS 2.1 §9.5): the first two line rectangles start at x=100 and y=0/12 beside
    // the 100x24 float; the next starts at x=0,y=24 below it.
    let mut float_box = sized_float("float-left", "left", 100.0, 24.0);
    float_box
        .style
        .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
    let mut paragraph = element(
        "paragraph",
        "div",
        vec![text(
            "paragraph-text",
            "aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa",
        )],
    );
    paragraph.style.extend([
        declaration(sm::StyleProperty::FontSize, px(10.0)),
        declaration(sm::StyleProperty::LineHeight, px(12.0)),
    ]);
    let root = element(
        "root",
        "div",
        vec![sm::Node::Element(float_box), sm::Node::Element(paragraph)],
    );
    let tree = layout_test_tree(root);
    let paragraph = box_by_id(&tree, "paragraph");
    assert!(paragraph.text_lines.len() > 2, "{paragraph:#?}");
    assert_eq!(paragraph.text_lines[0].x, 100.0);
    let below = paragraph
        .text_lines
        .iter()
        .find(|line| line.y >= 24.0)
        .expect("a line below the float");
    assert_eq!(below.x, 0.0);
}

#[test]
fn line_boxes_shift_below_floats_when_no_content_fits_beside_them() {
    // Chrome-measured with 10px/12px text at 500px width: a 260px left float and a
    // 240px right float, both 24px tall, leave no usable line width; the first line
    // rectangle is (0,24,492.25,12), not a zero-width line beside them.
    let mut paragraph = element(
        "paragraph",
        "div",
        vec![text(
            "paragraph-text",
            "aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa",
        )],
    );
    paragraph.style.extend([
        declaration(sm::StyleProperty::FontSize, px(10.0)),
        declaration(sm::StyleProperty::LineHeight, px(12.0)),
    ]);
    let root = element(
        "root",
        "div",
        vec![
            sm::Node::Element(sized_float("left-wide", "left", 260.0, 24.0)),
            sm::Node::Element(sized_float("right-wide", "right", 240.0, 24.0)),
            sm::Node::Element(paragraph),
        ],
    );
    let tree = layout_test_tree(root);
    let paragraph = box_by_id(&tree, "paragraph");
    let first = paragraph.text_lines.first().expect("first line");
    assert_eq!((first.x, first.y), (0.0, 24.0), "{paragraph:#?}");
}

/// A box of 300px with one line of `content` and then a float 40px wide and 20px high: the
/// places of the text and the float, and the height of the box, as in Chrome 161.
fn text_then_float(content: &str, side: &str) -> ([f64; 2], [f64; 2], f64) {
    let mut header = element(
        "header",
        "div",
        vec![
            text("title", content),
            sm::Node::Element(sized_float("link", side, 40.0, 20.0)),
        ],
    );
    header.style.extend([
        declaration(sm::StyleProperty::Width, px(300.0)),
        declaration(sm::StyleProperty::FontSize, px(10.0)),
        declaration(sm::StyleProperty::LineHeight, px(24.0)),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(header)]);
    let tree = layout_test_tree(root);
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    let (holder, line) = boxes
        .iter()
        .find_map(|node| Some((node, node.text_lines.first()?)))
        .expect("the title");
    let link = box_by_id(&tree, "link");
    (
        [holder.x + line.x, holder.y + line.y],
        [link.x, link.y],
        box_by_id(&tree, "header").height,
    )
}

#[test]
fn a_float_after_one_line_of_text_stands_beside_it() {
    let (title, link, height) = text_then_float("Icons", "right");
    assert_eq!((title[0], link, height), (0.0, [260.0, 0.0], 24.0));
    let (title, link, height) = text_then_float("Icons", "left");
    assert_eq!((title[0], link, height), (40.0, [0.0, 0.0], 24.0));
    // A line without room for it keeps it below.
    let (_, link, _) = text_then_float(&"x".repeat(55), "right");
    assert_eq!(link, [260.0, 24.0]);
}
