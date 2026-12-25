//! Size containment measured in Chrome 159 (Arial 20px, `line-height: 24px`).

use super::*;
use crate::engine::containment;
use crate::engine::layout_model_with_inline_containment;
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
            .any(|reason| reason == containment::INLINE_SIZE_UNSUPPORTED[0]),
        "{:?}",
        box_by_id(&tree, "b").unresolved
    );
}

#[test]
fn size_containment_sizes_a_box_without_its_contents() {
    use sm::StyleProperty as P;
    let tree = |extra: Vec<sm::StyleDeclaration>| {
        let mut contained = vec![declaration(P::Containment, keyword("size"))];
        contained.extend(extra);
        laid_out(block(
            "root",
            vec![declaration(P::Width, px(200.0))],
            vec![
                block(
                    "box",
                    contained,
                    vec![
                        block("a", vec![declaration(P::Height, px(50.0))], vec![]),
                        block(
                            "nested",
                            vec![declaration(P::Containment, keyword("size"))],
                            vec![block("b", vec![declaration(P::Height, px(30.0))], vec![])],
                        ),
                    ],
                ),
                block("next", vec![declaration(P::Height, px(10.0))], vec![]),
            ],
        ))
    };
    let empty = tree(vec![]);
    assert_eq!(box_by_id(&empty, "box").height, 0.0);
    assert_eq!(box_by_id(&empty, "next").y, 0.0);
    // The contents keep their own boxes and overflow.
    assert_eq!(box_by_id(&empty, "a").height, 50.0);
    assert_eq!(box_by_id(&empty, "a").width, 200.0);
    assert_eq!(box_by_id(&empty, "nested").y, 50.0);
    assert_eq!(box_by_id(&empty, "nested").height, 0.0);
    assert_eq!(box_by_id(&empty, "b").height, 30.0);

    let given = tree(vec![
        declaration(P::ContainedIntrinsicHeight, px(80.0)),
        declaration(P::PaddingTop, px(5.0)),
    ]);
    assert_eq!(box_by_id(&given, "box").height, 85.0);
    assert_eq!(box_by_id(&given, "a").y, 5.0);
    assert_eq!(box_by_id(&given, "next").y, 85.0);
    // A definite size leaves nothing to contain.
    let fixed = tree(vec![declaration(P::Height, px(120.0))]);
    assert_eq!(box_by_id(&fixed, "box").height, 120.0);
}

/// Reference values: Chrome 158.
#[test]
fn a_size_contained_grid_keeps_its_tracks_unless_a_size_is_given() {
    use sm::StyleProperty as P;
    let grid = |extra: Vec<sm::StyleDeclaration>| {
        let mut styles = vec![
            declaration(P::Display, keyword("grid")),
            declaration(P::Containment, keyword("size")),
            declaration(P::RowGap, px(5.0)),
            declaration(P::GridTemplateRows, fixed_grid_tracks(&[30.0, 30.0])),
        ];
        styles.extend(extra);
        let child = block("child", vec![declaration(P::Height, px(200.0))], vec![]);
        let tree = laid_out(block(
            "root",
            vec![declaration(P::Width, px(300.0))],
            vec![block("grid", styles, vec![child])],
        ));
        box_by_id(&tree, "grid").height
    };
    assert_eq!(grid(vec![]), 65.0);
    assert_eq!(
        grid(vec![
            declaration(P::ContainedIntrinsicWidth, px(110.0)),
            declaration(P::ContainedIntrinsicHeight, px(50.0)),
        ]),
        50.0
    );
}

#[test]
fn hidden_contents_count_as_their_intrinsic_size() {
    use sm::StyleProperty as P;
    let mut text = sized_text_root("root", "aa bb cc", 30.0);
    text.style
        .push(declaration(P::ContentVisibility, keyword("hidden")));
    assert_eq!(
        box_by_id(&layout_test_tree(text.clone()), "root").height,
        0.0
    );
    text.style
        .push(declaration(P::ContainedIntrinsicHeight, px(33.0)));
    assert_eq!(box_by_id(&layout_test_tree(text), "root").height, 33.0);
}

#[test]
fn layout_containment_and_transforms_hold_positioned_descendants() {
    use sm::StyleProperty as P;
    let turned = sm::StyleValue::Transforms {
        operations: vec![sm::TransformOperation::Rotate(sm::RotateOperation {
            rotate: sm::RotateDegrees { degrees: 0.0 },
        })],
    };
    for (holder, x) in [
        (declaration(P::Containment, keyword("layout")), 40.0),
        (declaration(P::Containment, keyword("paint")), 40.0),
        (declaration(P::ContentVisibility, keyword("auto")), 40.0),
        (declaration(P::PerspectiveDistance, px(300.0)), 40.0),
        (declaration(P::Transform, turned), 40.0),
        (
            declaration(
                P::Filter,
                sm::StyleValue::Filters {
                    operations: vec![sm::FilterOperation::Grayscale { amount: 1.0 }],
                },
            ),
            40.0,
        ),
        (
            declaration(P::Filter, sm::StyleValue::Filters { operations: vec![] }),
            0.0,
        ),
        (declaration(P::Containment, keyword("size style")), 0.0),
        (declaration(P::BackdropBlur, px(1.0)), 40.0),
        (declaration(P::BackdropBlur, keyword("none")), 0.0),
    ] {
        let name = format!("{:?}", holder.property);
        let tree = laid_out(block(
            "root",
            vec![
                declaration(P::Width, px(200.0)),
                declaration(P::PaddingStart, px(40.0)),
            ],
            vec![block(
                "holder",
                vec![
                    holder,
                    declaration(P::Height, px(50.0)),
                    // Insets do not move a static box.
                    declaration(P::Left, px(7.0)),
                ],
                vec![block(
                    "child",
                    vec![
                        declaration(P::Position, keyword("absolute")),
                        declaration(P::Left, px(0.0)),
                        declaration(P::Width, px(10.0)),
                        declaration(P::Height, px(10.0)),
                    ],
                    vec![],
                )],
            )],
        ));
        assert_eq!(box_by_id(&tree, "holder").x, 40.0, "{name}");
        assert_eq!(box_by_id(&tree, "child").x, x, "{name}");
    }
}

#[test]
fn a_filter_on_the_document_root_holds_no_positioned_descendants() {
    use sm::StyleProperty as P;
    let grayscale = sm::StyleValue::Filters {
        operations: vec![sm::FilterOperation::Grayscale { amount: 1.0 }],
    };
    let turned = sm::StyleValue::Transforms {
        operations: vec![sm::TransformOperation::Rotate(sm::RotateOperation {
            rotate: sm::RotateDegrees { degrees: 0.0 },
        })],
    };
    let half = sm::StyleValue::Length {
        value: 50.0,
        unit: sm::LengthUnit::Percent,
    };
    let page = |tag: &str, holder: sm::StyleDeclaration| {
        let pinned = block(
            "pinned",
            vec![
                declaration(P::Position, keyword("absolute")),
                declaration(P::Bottom, px(0.0)),
                declaration(P::Left, px(0.0)),
                declaration(P::Width, px(5.0)),
                declaration(P::Height, half.clone()),
            ],
            vec![],
        );
        let mut root = element(
            "root",
            tag,
            vec![block(
                "body",
                vec![declaration(P::Height, px(100.0))],
                vec![pinned],
            )],
        );
        root.style = vec![holder];
        let tree = layout_test_tree(root);
        let pinned = box_by_id(&tree, "pinned");
        (pinned.y, pinned.height)
    };
    // The viewport is 500px high; the root html box is 100px high.
    assert_eq!(
        page("html", declaration(P::Filter, grayscale.clone())),
        (250.0, 250.0)
    );
    assert_eq!(
        page("html", declaration(P::BackdropBlur, px(1.0))),
        (250.0, 250.0)
    );
    assert_eq!(
        page("html", declaration(P::Transform, turned)),
        (50.0, 50.0)
    );
    // A component root that is not the document root keeps the filter rule.
    assert_eq!(page("div", declaration(P::Filter, grayscale)), (50.0, 50.0));
}

#[test]
fn a_fixed_box_inside_a_filtered_or_transformed_box_is_placed_in_it() {
    // Chrome 159: a filter, a backdrop filter or a perspective makes the box the containing
    // block of a fixed descendant (`containing_block::positioned_container`), so the fixed
    // box is laid out in it and nothing about it is left unproven.
    use sm::StyleProperty as P;
    let blurred = sm::StyleValue::Filters {
        operations: vec![sm::FilterOperation::Blur {
            radius: sm::Length {
                value: 1.0,
                unit: sm::LengthUnit::Px,
            }
            .into(),
        }],
    };
    let placed = |mut holder: Vec<sm::StyleDeclaration>| {
        holder.push(declaration(P::MarginTop, px(30.0)));
        let tree = laid_out(block(
            "root",
            vec![declaration(P::Width, px(200.0))],
            vec![block(
                "holder",
                holder,
                vec![block(
                    "fixed",
                    vec![
                        declaration(P::Position, keyword("fixed")),
                        declaration(P::Left, px(0.0)),
                        declaration(P::Top, px(0.0)),
                    ],
                    vec![],
                )],
            )],
        ));
        let fixed = box_by_id(&tree, "fixed");
        assert!(fixed.unresolved.is_empty(), "{:?}", fixed.unresolved);
        fixed.y
    };
    assert_eq!(placed(vec![declaration(P::Filter, blurred)]), 30.0);
    assert_eq!(placed(vec![declaration(P::BackdropBlur, px(1.0))]), 30.0);
    assert_eq!(
        placed(vec![declaration(P::PerspectiveDistance, px(300.0))]),
        30.0
    );
}

#[test]
fn a_flow_root_and_layout_containment_keep_child_margins_inside() {
    use sm::StyleProperty as P;
    let height = |property: P, kind: &str| {
        let tree = laid_out(block(
            "root",
            vec![declaration(P::Width, px(200.0))],
            vec![block(
                "box",
                vec![declaration(property, keyword(kind))],
                vec![block(
                    "child",
                    vec![
                        declaration(P::MarginTop, px(12.0)),
                        declaration(P::Height, px(20.0)),
                    ],
                    vec![],
                )],
            )],
        ));
        box_by_id(&tree, "box").height
    };
    assert_eq!(height(P::Containment, "style"), 20.0);
    assert_eq!(height(P::Containment, "layout"), 32.0);
    assert_eq!(height(P::Containment, "paint"), 32.0);
    // CSS Display 3 §2.2: `flow-root` is a block formatting context of its own.
    assert_eq!(height(P::Display, "block"), 20.0);
    assert_eq!(height(P::Display, "flow-root"), 32.0);
}

fn contained_grid_case(in_flex: bool) -> sm::Element {
    use sm::StyleProperty as P;
    let mut wide = element("wide", "div", vec![]);
    wide.style.extend([
        declaration(P::Width, px(400.0)),
        declaration(P::Height, px(34.0)),
    ]);
    let mut grid = element("contained", "div", vec![sm::Node::Element(wide)]);
    grid.style.extend([
        declaration(P::Display, keyword("grid")),
        declaration(P::GridAutoFlow, keyword("column")),
    ]);
    let left = if in_flex {
        let mut sibling = element("sibling", "div", vec![]);
        sibling.style.extend([
            declaration(P::Width, px(72.0)),
            declaration(P::Height, px(10.0)),
        ]);
        let mut stack = element(
            "stack",
            "div",
            vec![sm::Node::Element(grid), sm::Node::Element(sibling)],
        );
        stack.style.extend([
            declaration(P::Display, keyword("flex")),
            declaration(P::Direction, keyword("column")),
        ]);
        stack
    } else {
        grid.style.extend([
            declaration(P::MinWidth, px(40.0)),
            declaration(P::PaddingStart, px(3.0)),
            declaration(P::PaddingEnd, px(5.0)),
            declaration(P::PaddingTop, px(2.0)),
            declaration(P::PaddingBottom, px(4.0)),
        ]);
        grid
    };
    let mut root = element(
        "root",
        "div",
        vec![
            sm::Node::Element(left),
            sm::Node::Element(element("right", "div", vec![])),
        ],
    );
    root.style.extend([
        declaration(P::Display, keyword("grid")),
        declaration(P::Width, px(300.0)),
        declaration(
            P::GridTemplateColumns,
            sm::StyleValue::Tracks {
                tracks: vec![
                    sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto),
                    sm::GridTrack::Fraction(sm::FractionTrack { fr: 1.0 }),
                ],
            },
        ),
    ]);
    root
}

fn contained_layout(root: sm::Element, ids: &[&str]) -> (BoxTree, LayoutFacts) {
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    layout_model_with_inline_containment(
        &test_model(root),
        &input,
        &mut DeterministicTextMeasurer::default(),
        &ids.iter().map(|s| s.to_string()).collect(),
    )
    .expect("contained layout")
}

#[test]
fn inline_containment_flex_column_sizes_to_sibling_and_retains_block_height() {
    let root = contained_grid_case(true);
    let normal = layout_test_tree(root.clone());
    assert_eq!(box_by_id(&normal, "right").x, 400.0);
    let (tree, facts) = contained_layout(root, &["contained"]);
    assert!(facts["contained"].inline_size_contained);
    assert_eq!(box_by_id(&tree, "right").x, 72.0);
    assert_eq!(box_by_id(&tree, "wide").width, 400.0);
    assert_eq!(box_by_id(&tree, "contained").width, 72.0);
    assert_eq!(box_by_id(&tree, "contained").height, 34.0);
    assert_eq!(box_by_id(&tree, "sibling").y, 34.0);
    assert_eq!(tree.root.height, 44.0);
}

#[test]
fn inline_containment_grid_track_keeps_padding_and_minimum_without_clipping_content() {
    let (tree, facts) = contained_layout(contained_grid_case(false), &["contained"]);
    assert!(facts["contained"].inline_size_contained);
    let grid = box_by_id(&tree, "contained");
    assert_eq!((grid.width, grid.height), (48.0, 40.0));
    let wide = box_by_id(&tree, "wide");
    assert_eq!(
        (wide.x, wide.y, wide.width, wide.height),
        (3.0, 2.0, 400.0, 34.0)
    );
    assert_eq!(box_by_id(&tree, "right").x, 48.0);
    assert_eq!(tree.root.height, 40.0);
    assert_eq!(grid.children.len(), 1);
}

#[test]
fn inline_containment_percentage_child_uses_the_final_stretched_grid() {
    use sm::StyleProperty as P;
    for width in [94.0, 218.0] {
        let mut root = contained_grid_case(false);
        root.style.extend([
            declaration(P::GridTemplateColumns, fixed_grid_tracks(&[width, 40.0])),
            declaration(P::GridTemplateRows, fixed_grid_tracks(&[60.0])),
        ]);
        let sm::Node::Element(grid) = &mut root.children[0] else {
            panic!("grid")
        };
        let sm::Node::Element(child) = &mut grid.children[0] else {
            panic!("child")
        };
        child.style = vec![
            declaration(P::Width, length(100.0, sm::LengthUnit::Percent)),
            declaration(P::Height, length(100.0, sm::LengthUnit::Percent)),
        ];
        let (tree, facts) = contained_layout(root, &["contained"]);
        assert!(facts["contained"].inline_size_contained);
        let child = box_by_id(&tree, "wide");
        assert_eq!((child.width, child.height), (width - 8.0, 54.0));
    }
}

#[test]
fn inline_containment_empty_contents_are_distinct_from_unmeasured_text() {
    for empty in [true, false] {
        let mut root = contained_grid_case(false);
        let sm::Node::Element(grid) = &mut root.children[0] else {
            panic!("grid")
        };
        grid.children = if empty {
            vec![sm::Node::Element(displayed(
                element("empty", "div", vec![]),
                "contents",
            ))]
        } else {
            vec![text("label", "Text")]
        };
        let (tree, facts) = contained_layout(root.clone(), &["contained"]);
        assert_eq!(facts["contained"].inline_size_contained, empty);
        assert_eq!(tree, layout_test_tree(root));
    }
}

#[test]
fn inline_containment_unsupported_boundaries_retain_ordinary_layout() {
    use sm::StyleProperty as P;
    for mode in ["baseline", "ratio", "fixed", "absolute"] {
        let mut root = contained_grid_case(false);
        let sm::Node::Element(grid) = &mut root.children[0] else {
            panic!("grid")
        };
        let sm::Node::Element(child) = &mut grid.children[0] else {
            panic!("child")
        };
        match mode {
            "baseline" => root
                .style
                .push(declaration(P::AlignItems, keyword("baseline"))),
            "ratio" => grid.style.push(declaration(
                P::AspectRatio,
                sm::StyleValue::Number { value: 1.5 },
            )),
            // An inset ties the box to a containing block outside the container.
            _ => child.style.extend([
                declaration(P::Position, keyword(mode)),
                declaration(P::Top, px(0.0)),
            ]),
        }
        let normal = layout_test_tree(root.clone());
        let (tree, facts) = contained_layout(root, &["contained"]);
        assert_eq!(tree, normal, "{mode}");
        assert!(!facts["contained"].inline_size_contained, "{mode}");
    }
}

/// A page as wide as 300 with a centred item that holds a query container, with wide
/// contents and an inner container of its own.
fn centred_container(kind: &str) -> sm::Element {
    use sm::StyleProperty as P;
    let wide = styled(
        element("wide", "div", vec![]),
        vec![(P::Width, px(400.0)), (P::Height, px(30.0))],
    );
    let inner = styled(
        element("inner", "div", vec![sm::Node::Element(wide)]),
        vec![
            (P::ContainerType, keyword("inline-size")),
            (P::PaddingTop, px(5.0)),
        ],
    );
    let label = styled(
        element("label", "div", vec![]),
        vec![
            (P::Width, px(50.0)),
            (P::Height, px(10.0)),
            (P::MarginTop, px(7.0)),
        ],
    );
    let outer = styled(
        element(
            "outer",
            "div",
            vec![sm::Node::Element(label), sm::Node::Element(inner)],
        ),
        vec![(P::ContainerType, keyword(kind))],
    );
    let title = styled(
        element("title", "div", vec![]),
        vec![(P::Width, px(120.0)), (P::Height, px(20.0))],
    );
    let item = element(
        "item",
        "div",
        vec![sm::Node::Element(title), sm::Node::Element(outer)],
    );
    styled(
        element("page", "div", vec![sm::Node::Element(item)]),
        vec![
            (P::Display, keyword("flex")),
            (P::Direction, keyword("column")),
            (P::AlignItems, keyword("center")),
            (P::Width, px(300.0)),
        ],
    )
}

#[test]
fn the_contents_of_a_query_container_do_not_widen_the_boxes_around_it() {
    let tree = layout_test_tree(centred_container("inline-size"));
    let place = |id: &str| {
        let found = box_by_id(&tree, id);
        (found.x, found.y, found.width, found.height)
    };
    // The title alone sizes the item. The containers fill it and keep their height, and the
    // margin of the label stays inside its container.
    assert_eq!(place("item"), (90.0, 0.0, 120.0, 72.0));
    assert_eq!(place("outer"), (90.0, 20.0, 120.0, 52.0));
    assert_eq!(place("label"), (90.0, 27.0, 50.0, 10.0));
    assert_eq!(place("inner"), (90.0, 37.0, 120.0, 35.0));
    assert_eq!(place("wide"), (90.0, 42.0, 400.0, 30.0));
    for id in ["outer", "inner"] {
        assert!(box_by_id(&tree, id).unresolved.is_empty(), "{id}");
    }
}

#[test]
fn a_box_that_is_no_query_container_takes_the_width_of_its_contents() {
    let tree = layout_test_tree(centred_container("normal"));
    assert_eq!(box_by_id(&tree, "item").width, 120.0);
    let tree = layout_test_tree(centred_container("size"));
    assert_eq!(box_by_id(&tree, "outer").height, 0.0);
}

/// Chrome 161: a query container 12 px down and 20 px in, with a padding of 2 px, that holds a
/// block of 30 px and then a box of 1 px out of the flow. Without insets that box stays where it
/// is written. A fixed one with insets counts from the viewport, here 500 px on each side.
#[test]
fn a_query_container_holds_boxes_out_of_the_flow() {
    let insets = |start, top, end, bottom| {
        [
            (P::Left, start),
            (P::Top, top),
            (P::Right, end),
            (P::Bottom, bottom),
        ]
        .into_iter()
        .filter_map(|(side, value): (_, Option<f64>)| Some((side, px(value?))))
        .collect::<Vec<_>>()
    };
    let near = insets(Some(4.0), Some(3.0), None, None);
    let far = insets(None, None, Some(4.0), Some(3.0));
    for (position, inset, place) in [
        ("absolute", Vec::new(), Some((22.0, 44.0))),
        ("fixed", Vec::new(), Some((22.0, 44.0))),
        ("fixed", near.clone(), Some((4.0, 3.0))),
        ("fixed", far, Some((495.0, 496.0))),
        ("absolute", near, None),
    ] {
        let block = |id: &str, height| {
            styled(
                element(id, "div", Vec::new()),
                vec![(P::Height, px(height))],
            )
        };
        let mut style = vec![
            (P::Position, keyword(position)),
            (P::Width, px(1.0)),
            (P::Height, px(1.0)),
        ];
        style.extend(inset);
        let note = styled(element("note", "div", Vec::new()), style);
        let mut edges = vec![
            (P::ContainerType, keyword("inline-size")),
            (P::MarginStart, px(20.0)),
        ];
        edges.extend(
            [
                P::PaddingTop,
                P::PaddingBottom,
                P::PaddingStart,
                P::PaddingEnd,
            ]
            .map(|side| (side, px(2.0))),
        );
        let children = vec![
            sm::Node::Element(block("block", 30.0)),
            sm::Node::Element(note),
        ];
        let container = styled(element("container", "div", children), edges);
        let children = vec![
            sm::Node::Element(block("above", 12.0)),
            sm::Node::Element(container),
        ];
        let page = styled(
            element("page", "div", children),
            vec![(P::Width, px(240.0)), (P::Position, keyword("relative"))],
        );
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(page)]));
        let container = box_by_id(&tree, "container");
        let open = (container.unresolved.iter()).any(|one| one.starts_with("containerType:"));
        assert_eq!(open, place.is_none(), "{position} {container:?}");
        if let Some((x, y)) = place {
            assert_eq!(rect(&tree, "container"), (20.0, 12.0, 220.0, 34.0));
            assert_eq!(rect(&tree, "note"), (x, y, 1.0, 1.0), "{position}");
        }
    }
}
