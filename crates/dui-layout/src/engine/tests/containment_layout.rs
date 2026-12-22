//! Size containment measured in Chrome 159 (Arial 20px, `line-height: 24px`).
use super::*;
use sm::StyleProperty as P;

fn styled(mut element: sm::Element, style: Vec<(P, sm::StyleValue)>) -> sm::Element {
    element.style.extend(
        style
            .into_iter()
            .map(|(property, value)| declaration(property, value)),
    );
    element
}

fn border(width: f64) -> Vec<(P, sm::StyleValue)> {
    vec![
        (P::BorderTopWidth, px(width)),
        (P::BorderRightWidth, px(width)),
        (P::BorderBottomWidth, px(width)),
        (P::BorderLeftWidth, px(width)),
        (P::BorderTopStyle, keyword("solid")),
        (P::BorderRightStyle, keyword("solid")),
        (P::BorderBottomStyle, keyword("solid")),
        (P::BorderLeftStyle, keyword("solid")),
    ]
}

fn rect(tree: &BoxTree, id: &str) -> (f64, f64, f64, f64) {
    let node = box_by_id(tree, id);
    (node.x, node.y, node.width, node.height)
}

#[test]
fn a_size_contained_block_is_sized_without_a_positioned_child_it_does_not_hold() {
    // Chrome 159: `.a { width: 110px; border: 2px solid; contain: size }` in a relative
    // parent, holding a 30px block with `margin-top: 12px` and an absolute box at the
    // parent's top right: `.a` is 114×4, its block child overflows at (2, 14), the absolute
    // box is at (226, 0), and the next block starts at 4.
    let mut contained = border(2.0);
    contained.extend([(P::Width, px(110.0)), (P::Containment, keyword("size"))]);
    let flow = styled(
        element("a0", "div", Vec::new()),
        vec![
            (P::Width, px(140.0)),
            (P::Height, px(30.0)),
            (P::MarginTop, px(12.0)),
        ],
    );
    let corner = styled(
        element("a1", "div", Vec::new()),
        vec![
            (P::Position, keyword("absolute")),
            (P::Top, px(0.0)),
            (P::Right, px(0.0)),
            (P::Width, px(14.0)),
            (P::Height, px(14.0)),
        ],
    );
    let a = styled(
        element(
            "a",
            "div",
            vec![sm::Node::Element(flow), sm::Node::Element(corner)],
        ),
        contained,
    );
    let next = styled(
        element("g", "div", Vec::new()),
        vec![(P::Width, px(40.0)), (P::Height, px(10.0))],
    );
    let root = styled(
        element(
            "root",
            "div",
            vec![sm::Node::Element(a), sm::Node::Element(next)],
        ),
        vec![
            (P::Width, px(240.0)),
            (P::Height, px(160.0)),
            (P::Position, keyword("relative")),
        ],
    );
    let tree = layout_test_tree(root);
    assert_eq!(rect(&tree, "a"), (0.0, 0.0, 114.0, 4.0));
    assert_eq!(rect(&tree, "a0"), (2.0, 14.0, 140.0, 30.0));
    assert_eq!(rect(&tree, "a1"), (226.0, 0.0, 14.0, 14.0));
    assert_eq!(rect(&tree, "g"), (0.0, 4.0, 40.0, 10.0));
    assert!(
        !box_by_id(&tree, "a")
            .unresolved
            .iter()
            .any(|reason| reason.starts_with("containment:")),
        "{:?}",
        box_by_id(&tree, "a").unresolved
    );
}

/// `<div class=line>x<div id=i>Ag</div>y</div>` with `#i { display: inline-block;
/// border: 1px solid; padding: 3px; margin: 2px 4px }` and one more declaration.
fn line_with_inline_block(extra: Vec<(P, sm::StyleValue)>) -> BoxTree {
    let mut style = border(1.0);
    style.extend([
        (P::Display, keyword("inline-block")),
        (P::PaddingTop, px(3.0)),
        (P::PaddingEnd, px(3.0)),
        (P::PaddingBottom, px(3.0)),
        (P::PaddingStart, px(3.0)),
        (P::MarginTop, px(2.0)),
        (P::MarginBottom, px(2.0)),
        (P::MarginStart, px(4.0)),
        (P::MarginEnd, px(4.0)),
    ]);
    style.extend(extra);
    let inner = styled(element("i", "div", vec![text("i/text", "Ag")]), style);
    let line = styled(
        element(
            "line",
            "div",
            vec![text("x", "x"), sm::Node::Element(inner), text("y", "y")],
        ),
        vec![(P::Width, px(300.0)), (P::LineHeight, px(24.0))],
    );
    layout_test_tree(line)
}

fn baselines(node: &BoxNode) -> Vec<f64> {
    node.text_lines.iter().map(|line| line.baseline).collect()
}

#[test]
fn a_size_contained_inline_block_keeps_the_baseline_of_its_contents() {
    // Chrome 159: the box is 8×8 (border and padding only) and its `Ag`, laid out from the top
    // of its content box, sits on the baseline of the line (25.1 for `x`, `y` and `Ag`).
    let tree = line_with_inline_block(vec![(P::Containment, keyword("size"))]);
    let inner = box_by_id(&tree, "i");
    assert_eq!((inner.width, inner.height), (8.0, 8.0));
    let outer = baselines(box_by_id(&tree, "line"));
    // The lines of an inline-block are placed from its border box.
    let own = baselines(inner);
    assert!(!outer.is_empty() && !own.is_empty(), "{outer:?} {own:?}");
    for baseline in own {
        assert!(
            (inner.y + baseline - outer[0]).abs() < 0.01,
            "{baseline} {outer:?}"
        );
    }
    // The text starts at the top left of the content box.
    let first = &inner.text_lines[0];
    assert_eq!((first.x, first.y), (4.0, 4.0));
}

/// `#i { border: 1px solid; contain: inline-size }` holding `content`, with `display` or
/// `float` and one more declaration, in a 300px block with `line-height: 24px`.
fn inline_size_contained(
    content: &str,
    placement: (P, &str),
    extra: Vec<(P, sm::StyleValue)>,
) -> BoxNode {
    let mut style = border(1.0);
    style.extend([
        (placement.0, keyword(placement.1)),
        (P::Containment, keyword("inline-size")),
    ]);
    style.extend(extra);
    let inner = styled(element("i", "div", vec![text("i/text", content)]), style);
    let line = styled(
        element("line", "div", vec![sm::Node::Element(inner)]),
        vec![(P::Width, px(300.0)), (P::LineHeight, px(24.0))],
    );
    box_by_id(&layout_test_tree(line), "i").clone()
}

#[test]
fn inline_size_containment_lays_the_contents_out_at_the_contained_width() {
    // Chrome 159: an inline-block or float is as wide as its borders, or its
    // `contain-intrinsic-width` plus borders, and its words wrap at that width:
    // `Ag` 2×26, `Ag Ag` 2×50, a float with `Ag` 2×26.
    let inline_block = (P::Display, "inline-block");
    let one = inline_size_contained("Ag", inline_block, Vec::new());
    assert_eq!((one.width, one.height), (2.0, 26.0));
    let two = inline_size_contained("Ag Ag", inline_block, Vec::new());
    assert_eq!((two.width, two.height), (2.0, 50.0));
    let float = inline_size_contained("Ag", (P::Float, "left"), Vec::new());
    assert_eq!((float.width, float.height), (2.0, 26.0));
    let given = inline_size_contained(
        "Ag",
        inline_block,
        vec![(P::ContainedIntrinsicWidth, px(30.0))],
    );
    assert_eq!(given.width, 32.0);
}

#[test]
fn inline_size_containment_of_a_box_with_block_children_is_reported() {
    // Inline content is laid out as one leaf and contained; a block child is not.
    let contained = |id: &str, child: sm::Element| {
        let mut style = border(1.0);
        style.extend([
            (P::Display, keyword("inline-block")),
            (P::Containment, keyword("inline-size")),
        ]);
        styled(element(id, "div", vec![sm::Node::Element(child)]), style)
    };
    let span = contained("s", element("c", "span", vec![text("c/text", "Ag")]));
    let block = contained("b", element("d", "div", vec![text("d/text", "Ag")]));
    let tree = layout_test_tree(styled(
        element(
            "line",
            "div",
            vec![sm::Node::Element(span), sm::Node::Element(block)],
        ),
        vec![(P::LineHeight, px(24.0))],
    ));
    let s = box_by_id(&tree, "s");
    assert_eq!((s.width, s.height), (2.0, 26.0));
    assert!(
        box_by_id(&tree, "b")
            .unresolved
            .iter()
            .any(|reason| reason == containment::INLINE_SIZE_UNSUPPORTED),
        "{:?}",
        box_by_id(&tree, "b").unresolved
    );
}
