//! Container query units and the containers that prove them.

use super::*;
use crate::engine::layout_model_with_inline_containment;
use std::collections::BTreeSet;

fn cq_calc(text: &str) -> sm::StyleValue {
    use sm::LengthExpressionNode as N;
    let dim = math_dimension;
    let node = match text {
        "calc(10cqw + 4px)" => math_sum(vec![
            dim(10.0, sm::LengthUnit::Cqw),
            dim(4.0, sm::LengthUnit::Px),
        ]),
        "calc(min(80cqw, 150px) + 4px)" => math_sum(vec![
            N::Min {
                values: vec![
                    dim(80.0, sm::LengthUnit::Cqw),
                    dim(150.0, sm::LengthUnit::Px),
                ],
            },
            dim(4.0, sm::LengthUnit::Px),
        ]),
        _ => panic!("unmapped test calc: {text}"),
    };
    math_expression(node)
}

fn sized_container(
    id: &str,
    container_type: &str,
    width: f64,
    height: f64,
    children: Vec<sm::Node>,
) -> sm::Element {
    let mut container = element(id, "div", children);
    container.style.extend([
        declaration(sm::StyleProperty::ContainerType, keyword(container_type)),
        declaration(sm::StyleProperty::Width, px(width)),
        declaration(sm::StyleProperty::Height, px(height)),
    ]);
    container
}

fn writing_mode(mut element: sm::Element, value: &str) -> sm::Element {
    element.unmodeled_style.push(sm::UnmodeledStyle {
        substituted_value: None,
        css_property: "writing-mode".into(),
        syntax: sm::StyleSyntax::Stylesheet,
        text: format!("writing-mode:{value}"),
        affects_paint: false,
        affects_layout: true,
        location: location(),
    });
    element
}

#[test]
fn size_container_establishes_both_axes() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
        declaration(P::Height, length(10.0, sm::LengthUnit::Cqh)),
    ]);
    let container = sized_container(
        "cq-container",
        "size",
        200.0,
        100.0,
        vec![sm::Node::Element(child)],
    );
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "cq-child");
    assert!((child.width - 100.0).abs() < 0.001, "{child:?}");
    assert!((child.height - 10.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn inline_size_container_covers_only_the_inline_axis() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
        declaration(P::Height, length(10.0, sm::LengthUnit::Cqh)),
    ]);
    let container = sized_container(
        "cq-container",
        "inline-size",
        200.0,
        100.0,
        vec![sm::Node::Element(child)],
    );
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "cq-child");
    // The inline axis uses the container content width; the block axis finds no
    // eligible container and uses the small-viewport height (500 / 100).
    assert!((child.width - 100.0).abs() < 0.001, "{child:?}");
    assert!((child.height - 50.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn logical_container_units_follow_the_same_axes() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqi)),
        declaration(P::Height, length(50.0, sm::LengthUnit::Cqb)),
    ]);
    let container = sized_container(
        "cq-container",
        "inline-size",
        200.0,
        100.0,
        vec![sm::Node::Element(child)],
    );
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "cq-child");
    // cqi uses the inline-size container; cqb uses the small-viewport fallback.
    assert!((child.width - 100.0).abs() < 0.001, "{child:?}");
    assert!((child.height - 250.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn container_query_length_falls_back_to_small_viewport_without_container() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, length(25.0, sm::LengthUnit::Cqw)),
        declaration(P::Height, length(10.0, sm::LengthUnit::Cqh)),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(child)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "cq-child");
    // The 500x500 test viewport gives 5px per small-viewport unit on both axes.
    assert!((child.width - 125.0).abs() < 0.001, "{child:?}");
    assert!((child.height - 50.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn nested_containers_use_the_nearest_ancestor() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
        declaration(P::Height, length(50.0, sm::LengthUnit::Cqh)),
    ]);
    let inner = sized_container(
        "cq-inner",
        "size",
        200.0,
        100.0,
        vec![sm::Node::Element(child)],
    );
    let outer = sized_container(
        "cq-outer",
        "size",
        400.0,
        300.0,
        vec![sm::Node::Element(inner)],
    );
    let root = element("root", "div", vec![sm::Node::Element(outer)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "cq-child");
    assert!((child.width - 100.0).abs() < 0.001, "{child:?}");
    assert!((child.height - 50.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn container_units_use_the_content_box_not_the_border_box() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
        declaration(P::Height, length(1.0, sm::LengthUnit::Px)),
    ]);
    let mut container = sized_container(
        "cq-container",
        "size",
        200.0,
        100.0,
        vec![sm::Node::Element(child)],
    );
    container.style.extend([
        declaration(P::PaddingStart, px(10.0)),
        declaration(P::PaddingEnd, px(10.0)),
        declaration(P::BorderLeftStyle, keyword("solid")),
        declaration(P::BorderRightStyle, keyword("solid")),
        declaration(P::BorderLeftWidth, px(5.0)),
        declaration(P::BorderRightWidth, px(5.0)),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "cq-child");
    // Content width stays the declared 200 (content-box sizing); the border box is
    // 230, so a border-box basis would give 115 instead.
    assert!((child.width - 100.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn percentage_query_width_through_stretched_fractional_grid_item() {
    use sm::StyleProperty as P;
    let case = |intrinsic: bool,
                grid_rules: Vec<sm::StyleDeclaration>,
                item_rules: Vec<sm::StyleDeclaration>,
                query_rules: Vec<sm::StyleDeclaration>| {
        let mut query = element("query", "div", vec![]);
        query.style.extend([
            declaration(P::ContainerType, keyword("inline-size")),
            declaration(P::Width, length(100., sm::LengthUnit::Percent)),
        ]);
        query.style.extend(query_rules);
        let mut item = element("item", "div", vec![sm::Node::Element(query)]);
        item.style.extend([
            declaration(P::Display, keyword("flex")),
            declaration(P::Direction, keyword("column")),
            declaration(P::MinWidth, px(0.)),
        ]);
        item.style.extend(item_rules);
        let fr = sm::GridTrack::Fraction(sm::FractionTrack { fr: 1. });
        let track = if intrinsic {
            fr
        } else {
            sm::GridTrack::MinMax(sm::MinMaxTrack {
                min: Box::new(sm::GridTrack::Length(
                    sm::Length {
                        value: 0.,
                        unit: sm::LengthUnit::Px,
                    }
                    .into(),
                )),
                max: Box::new(fr),
            })
        };
        let mut grid = element("grid", "div", vec![sm::Node::Element(item)]);
        grid.style.extend([
            declaration(P::Display, keyword("grid")),
            declaration(P::Width, px(300.)),
            declaration(
                P::GridTemplateColumns,
                sm::StyleValue::Tracks {
                    tracks: vec![track; 2],
                },
            ),
        ]);
        grid.style.extend(grid_rules);
        let (tree, facts) =
            layout_test_tree_facts(element("root", "div", vec![sm::Node::Element(grid)]));
        (
            facts["query"].inline_size_input_proven,
            box_by_id(&tree, "query").width,
        )
    };
    assert_eq!(case(false, vec![], vec![], vec![]), (true, 150.));
    assert_eq!(
        case(
            false,
            vec![],
            vec![declaration(P::MaxWidth, px(120.))],
            vec![]
        ),
        (true, 120.)
    );
    // CSS Grid §6.6: the automatic minimum of an item is zero in columns with a minimum of
    // zero, whatever it holds. In plain `1fr` columns it counts the contents, unless the
    // item sets a minimum of its own (§12.5).
    let automatic = || vec![declaration(P::MinWidth, keyword("auto"))];
    assert_eq!(case(false, vec![], automatic(), vec![]), (true, 150.));
    assert!(!case(true, vec![], automatic(), vec![]).0);
    assert_eq!(case(true, vec![], vec![], vec![]), (true, 150.));
    assert!(
        !case(
            false,
            vec![declaration(P::GridAutoFlow, keyword("column"))],
            vec![],
            vec![]
        )
        .0
    );
    for (property, value) in [
        (P::JustifySelf, keyword("start")),
        (P::AspectRatio, sm::StyleValue::Number { value: 2. }),
        (P::GridColumnStart, sm::StyleValue::Number { value: 3. }),
        (P::MaxWidth, length(50., sm::LengthUnit::Percent)),
    ] {
        assert!(
            !case(false, vec![], vec![declaration(property, value)], vec![]).0,
            "{property:?}"
        );
    }
    // Columns that the item asks for change nothing as long as the grid has them.
    let number = |value| sm::StyleValue::Number { value };
    for (start, end, expected) in [
        (keyword("span 2"), keyword("auto"), (true, 300.)),
        (keyword("auto"), keyword("span 2"), (true, 300.)),
        (number(1.), number(-1.), (true, 300.)),
        (number(2.), number(3.), (true, 150.)),
    ] {
        let place = vec![
            declaration(P::GridColumnStart, start),
            declaration(P::GridColumnEnd, end),
        ];
        assert_eq!(case(false, vec![], place, vec![]), expected);
    }
    for (start, end) in [
        (keyword("span 3"), keyword("auto")),
        (number(1.), number(4.)),
        (number(3.), number(3.)),
    ] {
        let place = vec![
            declaration(P::GridColumnStart, start),
            declaration(P::GridColumnEnd, end),
        ];
        assert!(!case(false, vec![], place, vec![]).0);
    }
    // The item is 150 wide whatever it holds, so that a part of it is a definite limit.
    for (property, width) in [(P::MinWidth, 150.), (P::MaxWidth, 75.)] {
        let limit = vec![declaration(property, length(50., sm::LengthUnit::Percent))];
        assert_eq!(case(false, vec![], vec![], limit), (true, width));
    }
}

/// Widths of Chrome 161. The grid is 300 px wide, and the first item holds a box of
/// 180 px that only a column with an `auto` minimum counts.
#[test]
fn a_query_container_in_a_grid_column_is_as_wide_as_the_column() {
    use sm::StyleProperty as P;
    let fixed = || {
        sm::GridTrack::Length(
            sm::Length {
                value: 80.,
                unit: sm::LengthUnit::Px,
            }
            .into(),
        )
    };
    let share = |fr| sm::GridTrack::Fraction(sm::FractionTrack { fr });
    let case = |tracks: Vec<sm::GridTrack>, grid_rules: Vec<_>, item_rules: Vec<_>| {
        let mut wide = element("wide", "div", vec![]);
        wide.style.push(declaration(P::Width, px(180.)));
        let first = element("first", "div", vec![sm::Node::Element(wide)]);
        let mut content = element("content", "div", vec![]);
        content.style.push(declaration(P::Width, px(900.)));
        let mut query = element("query", "div", vec![sm::Node::Element(content)]);
        query
            .style
            .push(declaration(P::ContainerType, keyword("inline-size")));
        let mut item = element("item", "div", vec![sm::Node::Element(query)]);
        item.style.extend(item_rules);
        let mut grid = element(
            "grid",
            "div",
            vec![sm::Node::Element(first), sm::Node::Element(item)],
        );
        grid.style.extend([
            declaration(P::Display, keyword("grid")),
            declaration(P::Width, px(300.)),
        ]);
        if !tracks.is_empty() {
            let columns = sm::StyleValue::Tracks { tracks };
            grid.style
                .push(declaration(P::GridTemplateColumns, columns));
        }
        grid.style.extend(grid_rules);
        let root = element("root", "div", vec![sm::Node::Element(grid)]);
        let (tree, facts) = layout_test_tree_facts(root);
        (
            facts["query"].inline_size_input_proven,
            box_by_id(&tree, "query").width,
        )
    };
    let least = || vec![declaration(P::MinWidth, px(0.))];
    for (tracks, width) in [
        (vec![fixed(), share(1.)], 220.),
        (vec![share(1.), share(1.)], 120.),
        (vec![share(1.), share(2.)], 120.),
        (vec![fixed(), fixed()], 80.),
        (vec![], 300.),
    ] {
        assert_eq!(
            case(tracks.clone(), vec![], least()),
            (true, width),
            "{tracks:?}"
        );
    }
    // A fixed column has no automatic minimum for its items to count in (§6.6), a share has.
    assert_eq!(case(vec![fixed(), fixed()], vec![], vec![]), (true, 80.));
    let start = || vec![declaration(P::JustifyContent, keyword("start"))];
    for (tracks, grid_rules, item_rules) in [
        (vec![fixed(), share(1.)], vec![], vec![]),
        (vec![], vec![], vec![]),
        (vec![], start(), least()),
    ] {
        assert!(
            !case(tracks.clone(), grid_rules, item_rules).0,
            "{tracks:?}"
        );
    }
}

#[test]
fn column_stretch_requires_a_definite_single_line_cross_size() {
    use sm::StyleProperty as P;
    let case = |parent_rules: Vec<_>, item_rules: Vec<_>| {
        let mut content = element("wide", "div", vec![]);
        content.style.push(declaration(P::Width, px(900.)));
        let mut item = element("item", "div", vec![sm::Node::Element(content)]);
        item.style
            .push(declaration(P::ContainerType, keyword("inline-size")));
        item.style.extend(item_rules);
        let mut parent = element("column", "div", vec![sm::Node::Element(item)]);
        parent.style.extend([
            declaration(P::Display, keyword("flex")),
            declaration(P::Direction, keyword("column")),
            declaration(P::Width, px(300.)),
        ]);
        parent.style.extend(parent_rules);
        let root = element("root", "div", vec![sm::Node::Element(parent)]);
        let (tree, facts) = layout_test_tree_facts(root);
        (
            facts["item"].inline_size_input_proven,
            box_by_id(&tree, "item").width,
        )
    };
    assert_eq!(case(vec![], vec![]), (true, 300.));
    assert_eq!(
        case(
            vec![declaration(P::AlignItems, keyword("center"))],
            vec![
                declaration(P::AlignSelf, keyword("stretch")),
                declaration(P::MarginStart, px(10.)),
                declaration(P::MaxWidth, px(275.))
            ]
        ),
        (true, 275.)
    );
    for property in [P::Height, P::MinHeight, P::MaxHeight] {
        let unknown = || declaration(property, unproven_test_length("unknown"));
        assert_eq!(case(vec![], vec![unknown()]), (true, 300.));
        assert!(
            !case(
                vec![],
                vec![unknown(), declaration(P::OverflowY, keyword("scroll"))]
            )
            .0
        );
    }
    for property in [P::Width, P::Direction, P::AlignItems, P::Wrap] {
        assert!(
            !case(
                vec![declaration(property, unproven_test_length("unknown"))],
                vec![]
            )
            .0,
            "{property:?}"
        );
    }
    assert!(
        !case(
            vec![
                declaration(P::Width, keyword("auto")),
                declaration(P::Display, keyword("inline-flex"))
            ],
            vec![]
        )
        .0
    );
    for (property, value) in [
        (P::Direction, "row"),
        (P::Wrap, "wrap"),
        (P::AlignItems, "center"),
        (P::OverflowY, "scroll"),
    ] {
        assert!(
            !case(vec![declaration(property, keyword(value))], vec![]).0,
            "{property:?}"
        );
    }
    for (property, value) in [
        (P::AlignSelf, keyword("center")),
        (P::MarginStart, keyword("auto")),
        (P::Position, keyword("absolute")),
        (P::MinWidth, length(10., sm::LengthUnit::Percent)),
        (P::PaddingStart, length(5., sm::LengthUnit::Percent)),
        (P::OverflowY, keyword("scroll")),
    ] {
        assert!(
            !case(vec![], vec![declaration(property, value)]).0,
            "{property:?}"
        );
    }
}

/// The settings page of shadcn-store: a query container in a column, with a label for screen
/// readers in it. The label is out of the flow, as wide as its text and counts from outside the
/// container, so the contents are not laid out apart from it. A stretched item is as wide as
/// the column all the same: 358 px at 390x844 and 896 px at 1440x920 in Chrome 159.
#[test]
fn a_label_that_leaves_a_container_does_not_hide_the_stretched_width() {
    use sm::StyleProperty as P;
    let case = |width: f64, item_rules: Vec<_>| {
        let mut label = element("label", "label", vec![text("t", "Bio")]);
        label.style.extend([
            declaration(P::Position, keyword("absolute")),
            declaration(P::Height, px(1.)),
        ]);
        let mut item = element("item", "div", vec![sm::Node::Element(label)]);
        item.style.extend([
            declaration(P::Display, keyword("flex")),
            declaration(P::Direction, keyword("column")),
            declaration(P::ContainerType, keyword("inline-size")),
        ]);
        item.style.extend(item_rules);
        let mut column = element("column", "div", vec![sm::Node::Element(item)]);
        column.style.extend([
            declaration(P::Display, keyword("flex")),
            declaration(P::Direction, keyword("column")),
            declaration(P::Width, px(width)),
        ]);
        let root = element("root", "div", vec![sm::Node::Element(column)]);
        let (tree, facts) = layout_test_tree_facts(root);
        let item = box_by_id(&tree, "item");
        assert!(
            item.unresolved
                .iter()
                .any(|entry| entry == crate::engine::containment::INLINE_SIZE_UNSUPPORTED[1]),
            "{:?}",
            item.unresolved
        );
        (facts["item"].inline_size_input_proven, item.width)
    };
    for width in [358., 896.] {
        assert_eq!(case(width, vec![]), (true, width));
    }
    for (property, value) in [
        (P::AlignSelf, "start"),
        (P::MarginStart, "auto"),
        (P::MarginEnd, "auto"),
    ] {
        let rules = vec![declaration(property, keyword(value))];
        assert!(!case(358., rules).0, "{property:?}");
    }
}

/// The theme list of the same page and `/dashboard/default-v1` of next-shadcn-admin: the label
/// leaves the outer container, and the boxes in question are in it. In Chrome 159 the theme
/// list is 856 px wide at 1440x920, 896 px less a padding of 20 px on both sides.
#[test]
fn a_label_that_leaves_a_container_does_not_hide_the_widths_in_it() {
    use sm::StyleProperty as P;
    let column = || {
        [
            declaration(P::Display, keyword("flex")),
            declaration(P::Direction, keyword("column")),
        ]
    };
    let contained = || declaration(P::ContainerType, keyword("inline-size"));
    let case = |outer_width: Option<sm::StyleValue>, outer_rules: Vec<_>, in_grid: bool| {
        let mut label = element("label", "label", vec![text("t", "Theme")]);
        label.style.extend([
            declaration(P::Position, keyword("absolute")),
            declaration(P::Height, px(1.)),
        ]);
        let mut list = element("list", "div", vec![]);
        list.style.extend(column());
        list.style.push(contained());
        let list = if in_grid {
            let mut grid = displayed(
                element("grid", "div", vec![sm::Node::Element(list)]),
                "grid",
            );
            grid.style.push(declaration(
                P::GridTemplateColumns,
                fixed_grid_tracks(&[856.]),
            ));
            grid
        } else {
            list
        };
        let children = vec![sm::Node::Element(label), sm::Node::Element(list)];
        let mut outer = element("outer", "div", children);
        outer.style.extend(column());
        outer.style.push(contained());
        outer
            .style
            .extend(outer_width.map(|width| declaration(P::Width, width)));
        outer.style.extend(outer_rules);
        let mut page = element("page", "div", vec![sm::Node::Element(outer)]);
        page.style.extend(column());
        page.style.push(declaration(P::Width, px(900.)));
        let root = element("root", "div", vec![sm::Node::Element(page)]);
        let (tree, facts) = layout_test_tree_facts(root);
        let note = crate::engine::containment::INLINE_SIZE_UNSUPPORTED[1];
        let outer = box_by_id(&tree, "outer");
        assert!(outer.unresolved.iter().any(|entry| entry == note));
        (
            facts["list"].inline_size_input_proven,
            box_by_id(&tree, "list").width,
        )
    };
    for in_grid in [false, true] {
        assert_eq!(case(Some(px(856.)), vec![], in_grid), (true, 856.));
        let unknown = || unproven_test_length("unknown");
        assert!(!case(Some(unknown()), vec![], in_grid).0);
        let direction = vec![declaration(P::Direction, unknown())];
        assert!(!case(Some(px(856.)), direction, in_grid).0);
        // Without a stretched width the outer container is as wide as what is in it. The note
        // on it is a real doubt then, and the width in it stays open.
        for (property, value) in [
            (P::AlignSelf, keyword("start")),
            (P::MarginStart, keyword("auto")),
            (P::Position, keyword("absolute")),
        ] {
            let rules = vec![declaration(property, value)];
            assert!(!case(None, rules, in_grid).0, "{property:?}");
        }
        assert!(case(None, vec![], in_grid).0);
    }
}

/// The cards of `/dashboard/default-v1` of next-shadcn-admin at 390x844: items of a grid, each with
/// a label that leaves it. Chrome 159 gives both items 400 px in every case with one column and
/// 200 px in every case with two, whatever is in them, because an item that is contained asks the
/// columns for nothing. Layout leaves the word of 60 letters in the width that the item asks for.
#[test]
fn a_label_that_leaves_a_grid_item_hides_only_a_width_that_counts_contents() {
    use sm::StyleProperty as P;
    let item = |id: &str, word: &str, rules: Vec<sm::StyleDeclaration>| {
        let label = format!("{id}-label");
        let mut label = element(&label, "label", vec![text(&format!("{id}-t"), "Card")]);
        label.style.extend([
            declaration(P::Position, keyword("absolute")),
            declaration(P::Height, px(1.)),
        ]);
        let mut contents = element(&format!("{id}-word"), "div", vec![]);
        contents.children.push(text(&format!("{id}-w"), word));
        let children = vec![sm::Node::Element(label), sm::Node::Element(contents)];
        let mut item = element(id, "div", children);
        item.style.push(declaration(P::Display, keyword("flex")));
        item.style
            .push(declaration(P::Direction, keyword("column")));
        item.style.extend(rules);
        sm::Node::Element(item)
    };
    let contained = || declaration(P::ContainerType, keyword("inline-size"));
    let word = "w".repeat(60);
    let case = |tracks: &[sm::GridTrack], first: (&str, Vec<_>), second: (&str, Vec<_>)| {
        let items = vec![
            item("first", first.0, first.1),
            item("second", second.0, second.1),
        ];
        let mut grid = displayed(element("grid", "div", items), "grid");
        grid.style.push(declaration(P::Width, px(400.)));
        if !tracks.is_empty() {
            let tracks = tracks.to_vec();
            grid.style.push(declaration(
                P::GridTemplateColumns,
                sm::StyleValue::Tracks { tracks },
            ));
        }
        let root = element("root", "div", vec![sm::Node::Element(grid)]);
        let (tree, facts) = layout_test_tree_facts(root);
        let note = crate::engine::containment::INLINE_SIZE_UNSUPPORTED[1];
        assert!(["first", "second"].iter().any(|id| {
            let unresolved = &box_by_id(&tree, id).unresolved;
            unresolved.iter().any(|entry| entry == note)
        }));
        ["first", "second"].map(|id| {
            facts[id]
                .inline_size_input_proven
                .then(|| box_by_id(&tree, id).width)
        })
    };
    let fraction = || sm::GridTrack::Fraction(sm::FractionTrack { fr: 1. });
    let from_zero = || {
        sm::GridTrack::MinMax(sm::MinMaxTrack {
            min: Box::new(sm::GridTrack::Length(
                sm::Length {
                    value: 0.,
                    unit: sm::LengthUnit::Px,
                }
                .into(),
            )),
            max: Box::new(fraction()),
        })
    };
    let least_of_zero = || declaration(P::MinWidth, px(0.));
    for count in [1, 2] {
        let width = Some(400. / f64::from(count));
        let columns = |track: &dyn Fn() -> sm::GridTrack| {
            std::iter::repeat_with(track)
                .take(count as usize)
                .collect::<Vec<_>>()
        };
        let widths = |tracks: &[sm::GridTrack]| {
            let wide = || (word.as_str(), vec![contained()]);
            [
                case(tracks, wide(), ("Day", vec![contained()])),
                // The first card alone would be as wide as its column.
                case(tracks, ("Day", vec![contained(), least_of_zero()]), wide()),
                case(tracks, ("Day", vec![]), wide()),
            ]
        };
        assert_eq!(
            widths(&columns(&from_zero)),
            [[width, width], [width, width], [None, width]]
        );
        // An `auto` minimum counts the word, so no width is proven.
        assert_eq!(widths(&columns(&fraction)), [[None, None]; 3]);
    }
    assert!(case(&[], (&word, vec![contained()]), ("Day", vec![contained()])) == [None, None]);
}

/// Flexbox §4.5: only along the line does the automatic minimum of an item count its contents.
#[test]
fn a_width_across_the_line_does_not_count_the_contents() {
    use sm::StyleProperty as P;
    let case = |flex_rules: Vec<sm::StyleDeclaration>, item_rules: Vec<sm::StyleDeclaration>| {
        let mut query = element("query", "div", vec![]);
        let container = declaration(P::ContainerType, keyword("inline-size"));
        query.style.push(container);
        let mut item = element("item", "main", vec![sm::Node::Element(query)]);
        item.style.extend(item_rules);
        let mut flex = element("flex", "div", vec![sm::Node::Element(item)]);
        flex.style.extend([
            declaration(P::Display, keyword("flex")),
            declaration(P::Direction, keyword("column")),
            declaration(P::Width, px(300.)),
        ]);
        flex.style.extend(flex_rules);
        let root = element("root", "div", vec![sm::Node::Element(flex)]);
        let (tree, facts) = layout_test_tree_facts(root);
        (
            facts["query"].inline_size_input_proven,
            box_by_id(&tree, "query").width,
        )
    };
    let full = || declaration(P::Width, length(100., sm::LengthUnit::Percent));
    // A centered column with a largest width, as the main column of a page has it.
    let centered = || {
        vec![
            full(),
            declaration(P::MaxWidth, px(200.)),
            declaration(P::MarginStart, keyword("auto")),
            declaration(P::MarginEnd, keyword("auto")),
        ]
    };
    assert_eq!(case(vec![], centered()), (true, 200.));
    let aligned = |value| vec![declaration(P::AlignItems, keyword(value))];
    assert_eq!(case(aligned("center"), vec![full()]), (true, 300.));
    let fixed = vec![declaration(P::Width, px(120.))];
    assert_eq!(case(vec![], fixed.clone()), (true, 120.));

    let row = || vec![declaration(P::Direction, keyword("row"))];
    assert!(!case(row(), vec![full()]).0);
    assert!(!case(row(), fixed).0);
    assert!(!case(aligned("center"), vec![]).0);
    let unknown = declaration(P::Direction, unproven_test_length("unknown"));
    assert!(!case(vec![unknown], vec![full()]).0);
}

/// A width that is not known is never given to the contents as a number, however far above the
/// container the open size or limit is.
#[test]
fn an_undecided_limit_above_a_container_leaves_its_width_unproven() {
    use sm::StyleProperty as P;
    let proven = |display: &str, limit: Option<P>, between: bool| {
        let mut query = element("query", "div", vec![]);
        query
            .style
            .push(declaration(P::ContainerType, keyword("inline-size")));
        let inner = if between {
            element("between", "div", vec![sm::Node::Element(query)])
        } else {
            query
        };
        let mut item = element("item", "main", vec![sm::Node::Element(inner)]);
        item.style
            .push(declaration(P::Width, length(100., sm::LengthUnit::Percent)));
        item.style
            .extend(limit.map(|limit| declaration(limit, unproven_test_length("unknown"))));
        let mut parent = element("parent", "div", vec![sm::Node::Element(item)]);
        parent.style.extend([
            declaration(P::Display, keyword(display)),
            declaration(P::Direction, keyword("column")),
            declaration(P::Width, px(300.)),
        ]);
        let root = element("root", "div", vec![sm::Node::Element(parent)]);
        layout_test_tree_facts(root).1["query"].inline_size_input_proven
    };
    for display in ["flex", "block"] {
        for between in [false, true] {
            assert!(proven(display, None, between), "{display}");
            for limit in [P::MaxWidth, P::MinWidth, P::Width] {
                let name = format!("{display} {limit:?}");
                assert!(!proven(display, Some(limit), between), "{name}");
            }
        }
    }
}

/// A limit that is a part of the containing block is as sure as the width of that block.
#[test]
fn a_percentage_limit_is_proven_with_its_containing_block() {
    use sm::StyleProperty as P;
    let percent = |value| length(value, sm::LengthUnit::Percent);
    let limited = |container: Vec<sm::StyleDeclaration>, limits: Vec<sm::StyleDeclaration>| {
        let mut query = element("query", "div", vec![]);
        query
            .style
            .push(declaration(P::ContainerType, keyword("inline-size")));
        let mut item = element("item", "main", vec![sm::Node::Element(query)]);
        item.style.extend([
            declaration(P::FlexBasis, percent(0.)),
            declaration(P::Grow, sm::StyleValue::Number { value: 1. }),
            declaration(P::MinWidth, px(0.)),
        ]);
        item.style.extend(limits);
        let mut row = element("row", "div", vec![sm::Node::Element(item)]);
        row.style.push(declaration(P::Display, keyword("flex")));
        row.style.extend(container);
        let mut root = element("root", "div", vec![sm::Node::Element(row)]);
        root.style.push(declaration(P::Width, px(300.)));
        let (tree, facts) = layout_test_tree_facts(root);
        (
            facts["query"].inline_size_input_proven,
            box_by_id(&tree, "query").width,
        )
    };
    let half = || vec![declaration(P::MaxWidth, percent(50.))];
    let full = || vec![declaration(P::Width, percent(100.))];
    assert_eq!(limited(full(), half()), (true, 150.));
    assert_eq!(limited(vec![], half()), (true, 150.));
    // This row is as wide as its contents.
    let shrinks = || vec![declaration(P::Position, keyword("absolute"))];
    assert!(!limited(shrinks(), half()).0);
}

#[test]
fn classic_scrollbar_gutters_keep_container_units_unproven() {
    use sm::StyleProperty as P;
    let case =
        |overflow_x: Option<&str>, overflow_y: Option<&str>, scrollbar_width: Option<&str>| {
            let mut child = element("cq-child", "div", Vec::new());
            child.style.extend([
                declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
                declaration(P::Height, length(50.0, sm::LengthUnit::Cqh)),
            ]);
            let mut container = sized_container(
                "cq-container",
                "size",
                200.0,
                100.0,
                vec![sm::Node::Element(child)],
            );
            for (property, value) in [(P::OverflowX, overflow_x), (P::OverflowY, overflow_y)] {
                if let Some(value) = value {
                    container.style.push(declaration(property, keyword(value)));
                }
            }
            if let Some(value) = scrollbar_width {
                container
                    .style
                    .push(declaration(P::ScrollbarWidth, keyword(value)));
            }
            let root = element("root", "div", vec![sm::Node::Element(container)]);
            let input = LayoutInput {
                component: "component".to_owned(),
                width: 500.0,
                height: 500.0,
                root_font_size: Some(16.0),
                font_scale: None,
                zoom: None,
                color_scheme: None,
            };
            let mut measurer = DeterministicTextMeasurer::default();
            let (tree, facts) = layout_model_with_facts(&test_model(root), &input, &mut measurer)
                .expect("layout test model");
            (
                box_by_id(&tree, "cq-child").clone(),
                facts["cq-container"].inline_size_input_proven,
            )
        };

    let (vertical_scroll, proven) = case(None, Some("scroll"), None);
    assert!(
        vertical_scroll
            .unresolved
            .iter()
            .any(|entry| entry.starts_with("width:"))
            && !proven,
        "a vertical classic scrollbar can reduce the inline content box: {vertical_scroll:?}"
    );
    let (horizontal_scroll, _) = case(Some("scroll"), Some("clip"), None);
    assert!(
        horizontal_scroll.unresolved.iter().any(|entry| {
            entry.starts_with("height:")
                && entry.contains("the query-container geometry is not proven")
        }) && !horizontal_scroll
            .unresolved
            .iter()
            .any(|entry| entry.starts_with("width:")),
        "a horizontal classic scrollbar risks the block axis, not the inline axis: {horizontal_scroll:?}"
    );
    let (hidden, proven) = case(None, Some("hidden"), None);
    assert!(
        (hidden.width - 100.0).abs() < 0.001
            && !hidden
                .unresolved
                .iter()
                .any(|entry| entry.starts_with("width:"))
            && proven,
        "overflow-y:hidden has no automatic vertical gutter; its cross-axis conversion can still risk cqh: {hidden:?}"
    );
    let (no_scrollbar, proven) = case(None, Some("scroll"), Some("none"));
    assert!(
        (no_scrollbar.width - 100.0).abs() < 0.001 && no_scrollbar.unresolved.is_empty() && proven,
        "scrollbar-width:none proves the gutter absent: {no_scrollbar:?}"
    );
}

#[test]
fn container_calc_mixing_cq_and_px_resolves() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, cq_calc("calc(10cqw + 4px)")),
        declaration(P::Height, length(1.0, sm::LengthUnit::Px)),
    ]);
    let container = sized_container(
        "cq-container",
        "size",
        200.0,
        100.0,
        vec![sm::Node::Element(child)],
    );
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "cq-child");
    assert!((child.width - 24.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn container_calc_falls_back_to_small_viewport_inside_calc() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, cq_calc("calc(10cqw + 4px)")),
        declaration(P::Height, length(1.0, sm::LengthUnit::Px)),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(child)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "cq-child");
    assert!((child.width - 54.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn unresolved_container_type_ancestor_keeps_length_unresolved() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
        declaration(P::Height, length(1.0, sm::LengthUnit::Px)),
    ]);
    let mut container = element("cq-maybe", "div", vec![sm::Node::Element(child)]);
    container.style.extend([
        declaration(
            P::ContainerType,
            sm::StyleValue::Unresolved {
                reason: "test unresolved container-type".to_owned(),
                text: "var(--container-type)".to_owned(),
                refinement: None,
            },
        ),
        declaration(P::Width, px(200.0)),
        declaration(P::Height, px(100.0)),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "cq-child");
    assert!(
        child
            .unresolved
            .iter()
            .any(|entry| entry.starts_with("width:")
                && entry.contains("container-type is unresolved")),
        "{child:?}"
    );
    assert!((child.width - 100.0).abs() > 0.001, "{child:?}");
}

#[test]
fn size_container_auto_block_size_keeps_cqh_unresolved() {
    use sm::StyleProperty as P;
    let mut probe = element("cq-probe", "div", Vec::new());
    probe.style.extend([
        declaration(P::Width, px(10.0)),
        declaration(P::Height, length(50.0, sm::LengthUnit::Cqh)),
    ]);
    let mut content = element("cq-content", "div", Vec::new());
    content.style.extend([
        declaration(P::Width, px(10.0)),
        declaration(P::Height, px(80.0)),
    ]);
    let mut container = element(
        "cq-container",
        "div",
        vec![sm::Node::Element(content), sm::Node::Element(probe)],
    );
    container.style.extend([
        declaration(P::ContainerType, keyword("size")),
        declaration(P::Width, px(200.0)),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let tree = layout_test_tree(root);
    let probe = box_by_id(&tree, "cq-probe");
    // Without size containment the auto block size would be 80 and 50cqh would be 40.
    // Chrome sizes the contained box as empty instead. dui does not implement that
    // phase yet, so the length must remain unknown rather than use the uncontained 80.
    assert!((probe.height - 40.0).abs() > 0.001, "{probe:?}");
    assert!(
        probe.unresolved.iter().any(|entry| {
            entry.starts_with("height:")
                && entry.contains("the query-container geometry is not proven")
        }),
        "{probe:?}"
    );
}

#[test]
fn inline_size_container_shrink_to_fit_flex_item_keeps_cqw_unresolved() {
    use sm::StyleProperty as P;
    let mut probe = element("cq-probe", "div", Vec::new());
    probe.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
        declaration(P::Height, px(10.0)),
    ]);
    let mut content = element("cq-content", "div", Vec::new());
    content.style.extend([
        declaration(P::Width, px(160.0)),
        declaration(P::Height, px(10.0)),
    ]);
    let mut container = element(
        "cq-container",
        "div",
        vec![sm::Node::Element(content), sm::Node::Element(probe)],
    );
    container
        .style
        .push(declaration(P::ContainerType, keyword("inline-size")));
    let mut flex = displayed(
        element("cq-flex", "div", vec![sm::Node::Element(container)]),
        "flex",
    );
    flex.style.extend([
        declaration(P::Width, px(400.0)),
        declaration(P::Height, px(100.0)),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(flex)]);
    let tree = layout_test_tree(root);
    let probe = box_by_id(&tree, "cq-probe");
    // The uncontained shrink-to-fit width is 160, which would incorrectly give 80.
    // Inline-size containment sizes the flex item's inline axis as empty in Chrome.
    assert!((probe.width - 80.0).abs() > 0.001, "{probe:?}");
    assert!(
        probe.unresolved.iter().any(|entry| {
            entry.starts_with("width:")
                && entry.contains("the query-container geometry is not proven")
        }),
        "{probe:?}"
    );
}

/// Chrome 161: a row of 400 with a box of 100 leaves the growing container 300. Without its
/// containment the content of 500 would be its automatic minimum.
#[test]
fn a_growing_container_takes_the_free_space_whatever_it_holds() {
    use sm::StyleProperty as P;
    let sized = |id, width| {
        let mut one = element(id, "div", Vec::new());
        one.style.push(declaration(P::Width, width));
        one.style.push(declaration(P::Height, px(10.0)));
        sm::Node::Element(one)
    };
    let probe = sized("cq-probe", length(50.0, sm::LengthUnit::Cqw));
    let mut container = displayed(
        element("container", "div", vec![sized("wide", px(500.0)), probe]),
        "flex",
    );
    container.style.extend([
        declaration(P::ContainerType, keyword("inline-size")),
        declaration(P::Direction, keyword("column")),
        declaration(P::Width, length(100.0, sm::LengthUnit::Percent)),
        declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
        declaration(P::FlexBasis, length(0.0, sm::LengthUnit::Percent)),
    ]);
    let children = vec![sized("side", px(100.0)), sm::Node::Element(container)];
    let mut row = displayed(element("row", "div", children), "flex");
    row.style.push(declaration(P::Width, px(400.0)));
    let (tree, facts) =
        layout_test_tree_facts(element("root", "div", vec![sm::Node::Element(row)]));
    assert!(facts["container"].inline_size_input_proven);
    assert!((box_by_id(&tree, "container").width - 300.0).abs() < 0.001);
    let probe = box_by_id(&tree, "cq-probe");
    assert!((probe.width - 150.0).abs() < 0.001, "{probe:?}");
    assert!(probe.unresolved.is_empty(), "{probe:?}");
}

#[test]
fn definite_query_container_size_still_resolves_exactly() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
        declaration(P::Height, length(50.0, sm::LengthUnit::Cqh)),
    ]);
    let container = sized_container(
        "cq-container",
        "size",
        311.0,
        137.0,
        vec![sm::Node::Element(child)],
    );
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "cq-child");
    assert!((child.width - 155.5).abs() < 0.001, "{child:?}");
    assert!((child.height - 68.5).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn container_query_units_use_the_unscaled_container_size_once() {
    use sm::StyleProperty as P;
    let mut inherited_zoom_child = element("cq-inherited-zoom-child", "div", Vec::new());
    inherited_zoom_child.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
        declaration(P::Height, px(10.0)),
    ]);
    let mut nested_zoom_child = element("cq-nested-zoom-child", "div", Vec::new());
    nested_zoom_child.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
        declaration(P::Height, px(10.0)),
        declaration(P::Zoom, sm::StyleValue::Number { value: 2.0 }),
    ]);
    let mut container = sized_container(
        "cq-zoomed-container",
        "size",
        100.0,
        100.0,
        vec![
            sm::Node::Element(inherited_zoom_child),
            sm::Node::Element(nested_zoom_child),
        ],
    );
    container
        .style
        .push(declaration(P::Zoom, sm::StyleValue::Number { value: 2.0 }));
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let tree = layout_test_tree(root);
    let inherited = box_by_id(&tree, "cq-inherited-zoom-child");
    assert!((inherited.width - 100.0).abs() < 0.001, "{inherited:?}");
    assert!((inherited.height - 20.0).abs() < 0.001, "{inherited:?}");
    assert!(inherited.unresolved.is_empty(), "{inherited:?}");
    let nested = box_by_id(&tree, "cq-nested-zoom-child");
    assert!((nested.width - 200.0).abs() < 0.001, "{nested:?}");
    assert!((nested.height - 40.0).abs() < 0.001, "{nested:?}");
    assert!(nested.unresolved.is_empty(), "{nested:?}");
}

#[test]
fn fill_available_inline_size_container_resolves_cqw() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
        declaration(P::Height, px(10.0)),
    ]);
    let mut container = element("cq-container", "div", vec![sm::Node::Element(child)]);
    container
        .style
        .push(declaration(P::ContainerType, keyword("inline-size")));
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "cq-child");
    // The auto-width block container fills the 500px test viewport.
    assert!((child.width - 250.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn percentage_inline_size_container_resolves_when_its_basis_is_definite() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
        declaration(P::Height, px(10.0)),
    ]);
    let mut container = element("cq-container", "div", vec![sm::Node::Element(child)]);
    container.style.extend([
        declaration(P::ContainerType, keyword("inline-size")),
        declaration(P::Width, length(100.0, sm::LengthUnit::Percent)),
    ]);
    let mut parent = element("cq-parent", "div", vec![sm::Node::Element(container)]);
    parent.style.extend([
        declaration(P::Width, px(400.0)),
        declaration(P::Height, px(100.0)),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(parent)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "cq-child");
    assert!((child.width - 200.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn grid_item_percentage_width_does_not_use_a_content_sized_area() {
    use sm::StyleProperty as P;
    let mut probe = element("cq-probe", "div", Vec::new());
    probe.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
        declaration(P::Height, px(10.0)),
    ]);
    let mut content = element("cq-content", "div", Vec::new());
    content.style.extend([
        declaration(P::Width, px(160.0)),
        declaration(P::Height, px(10.0)),
    ]);
    let mut container = element(
        "cq-container",
        "div",
        vec![sm::Node::Element(content), sm::Node::Element(probe)],
    );
    container.style.extend([
        declaration(P::ContainerType, keyword("inline-size")),
        declaration(P::Width, length(100.0, sm::LengthUnit::Percent)),
    ]);
    let mut grid = displayed(
        element("cq-grid", "div", vec![sm::Node::Element(container)]),
        "grid",
    );
    grid.style.extend([
        declaration(P::Width, px(500.0)),
        declaration(
            P::GridTemplateColumns,
            sm::StyleValue::Tracks {
                tracks: vec![sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto)],
            },
        ),
    ]);
    let root = element("root", "div", vec![sm::Node::Element(grid)]);
    let tree = layout_test_tree(root);
    let probe = box_by_id(&tree, "cq-probe");
    assert!(
        probe.unresolved.iter().any(|entry| {
            entry.starts_with("width:")
                && entry.contains("the query-container geometry is not proven")
        }),
        "{probe:?}"
    );
}

#[test]
fn applied_inline_containment_proves_the_final_grid_width_for_cqw() {
    use sm::StyleProperty as P;
    let mut probe = element("cq-probe", "div", Vec::new());
    probe.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
        declaration(P::Height, px(10.0)),
    ]);
    let mut wide = element("cq-wide", "div", Vec::new());
    wide.style.extend([
        declaration(P::Width, px(400.0)),
        declaration(P::Height, px(10.0)),
    ]);
    let mut container = displayed(
        element(
            "contained",
            "div",
            vec![sm::Node::Element(wide), sm::Node::Element(probe)],
        ),
        "grid",
    );
    container
        .style
        .push(declaration(P::ContainerType, keyword("inline-size")));
    let mut root = displayed(
        element("root", "div", vec![sm::Node::Element(container)]),
        "grid",
    );
    root.style.extend([
        declaration(P::Width, px(500.0)),
        declaration(P::GridTemplateColumns, fixed_grid_tracks(&[300.0, 40.0])),
    ]);
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let (tree, facts) = layout_model_with_inline_containment(
        &test_model(root),
        &input,
        &mut DeterministicTextMeasurer::default(),
        &BTreeSet::from(["contained".to_owned()]),
    )
    .expect("contained layout");
    assert!(facts["contained"].inline_size_contained);
    let container = box_by_id(&tree, "contained");
    let probe = box_by_id(&tree, "cq-probe");
    assert!((container.width - 300.0).abs() < 0.001, "{container:?}");
    assert!((probe.width - 150.0).abs() < 0.001, "{probe:?}");
    assert!(probe.unresolved.is_empty(), "{probe:?}");
}

#[test]
fn table_display_container_keeps_container_units_unproven() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
        declaration(P::Height, px(10.0)),
    ]);
    let container = displayed(
        sized_container(
            "cq-container",
            "inline-size",
            200.0,
            100.0,
            vec![sm::Node::Element(child)],
        ),
        "table",
    );
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut measurer = DeterministicTextMeasurer::default();
    let (tree, facts) = layout_model_with_facts(&test_model(root), &input, &mut measurer)
        .expect("layout test model");
    let child_box = box_by_id(&tree, "cq-child");
    assert!(
        child_box.unresolved.iter().any(|entry| {
            entry.starts_with("width:")
                && entry.contains("the query-container geometry is not proven")
        }),
        "size containment does not apply to a table box: {child_box:?}"
    );
    assert!(
        !facts["cq-container"].inline_size_input_proven,
        "a table box must not supply proven inline-size evidence: {facts:?}"
    );
}

#[test]
fn unknown_display_container_keeps_container_units_unproven() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
        declaration(P::Height, px(10.0)),
    ]);
    let container = displayed(
        sized_container(
            "cq-container",
            "inline-size",
            200.0,
            100.0,
            vec![sm::Node::Element(child)],
        ),
        "bogus",
    );
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut measurer = DeterministicTextMeasurer::default();
    let (tree, facts) = layout_model_with_facts(&test_model(root), &input, &mut measurer)
        .expect("layout test model");
    let child_box = box_by_id(&tree, "cq-child");
    assert!(
        child_box.unresolved.iter().any(|entry| {
            entry.starts_with("width:")
                && entry.contains("the query-container geometry is not proven")
        }),
        "an unrecognized display keyword cannot prove the query container's box type: {child_box:?}"
    );
    assert!(
        !facts["cq-container"].inline_size_input_proven,
        "an unrecognized display keyword must not supply proven inline-size evidence: {facts:?}"
    );
}

#[test]
fn writing_mode_evidence_keeps_container_unit_axes_unproven() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqi)),
        declaration(P::Height, px(10.0)),
    ]);
    let mut container = sized_container(
        "cq-container",
        "inline-size",
        200.0,
        100.0,
        vec![sm::Node::Element(child)],
    );
    container.unmodeled_style.push(sm::UnmodeledStyle {
        substituted_value: None,
        css_property: "writing-mode".into(),
        syntax: sm::StyleSyntax::Stylesheet,
        text: "writing-mode:vertical-rl".into(),
        affects_paint: false,
        affects_layout: true,
        location: location(),
    });
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "cq-child");
    assert!(
        child.unresolved.iter().any(|entry| {
            entry.starts_with("width:")
                && entry.contains("the query-container geometry is not proven")
        }),
        "vertical writing-mode evidence must not leave 50cqi at the horizontal 100px result: {child:?}"
    );
}

#[test]
fn horizontal_writing_mode_evidence_still_resolves_container_units() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqi)),
        declaration(P::Height, px(10.0)),
    ]);
    let mut container = sized_container(
        "cq-container",
        "inline-size",
        200.0,
        100.0,
        vec![sm::Node::Element(child)],
    );
    container.unmodeled_style.push(sm::UnmodeledStyle {
        substituted_value: None,
        css_property: "writing-mode".into(),
        syntax: sm::StyleSyntax::Stylesheet,
        text: "writing-mode:horizontal-tb".into(),
        affects_paint: false,
        affects_layout: true,
        location: location(),
    });
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "cq-child");
    assert!((child.width - 100.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn display_contents_writing_mode_still_reaches_the_query_container() {
    use sm::StyleProperty as P;
    let case = |outer_mode: &str, inner_mode: Option<&str>| {
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqi)),
            declaration(P::Height, px(10.0)),
        ]);
        let container = sized_container(
            "cq-container",
            "inline-size",
            200.0,
            100.0,
            vec![sm::Node::Element(child)],
        );
        let mut inner = displayed(
            element("inner", "div", vec![sm::Node::Element(container)]),
            "contents",
        );
        if let Some(mode) = inner_mode {
            inner = writing_mode(inner, mode);
        }
        let outer = writing_mode(
            displayed(
                element("outer", "div", vec![sm::Node::Element(inner)]),
                "contents",
            ),
            outer_mode,
        );
        let root = element("root", "div", vec![sm::Node::Element(outer)]);
        box_by_id(&layout_test_tree(root), "cq-child").clone()
    };

    let inherited_vertical = case("vertical-rl", None);
    assert!(
        inherited_vertical.unresolved.iter().any(|entry| {
            entry.starts_with("width:")
                && entry.contains("the query-container geometry is not proven")
        }),
        "writing-mode inherits through a display:contents ancestor: {inherited_vertical:?}"
    );
    let overridden_horizontal = case("vertical-rl", Some("horizontal-tb"));
    assert!(
        (overridden_horizontal.width - 100.0).abs() < 0.001
            && overridden_horizontal.unresolved.is_empty(),
        "a nearer horizontal writing mode overrides the vertical ancestor: {overridden_horizontal:?}"
    );
}

#[test]
fn cqmin_and_cqmax_use_the_smaller_and_larger_axis() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, length(10.0, sm::LengthUnit::Cqmin)),
        declaration(P::Height, length(10.0, sm::LengthUnit::Cqmax)),
    ]);
    let container = sized_container(
        "cq-container",
        "size",
        200.0,
        100.0,
        vec![sm::Node::Element(child)],
    );
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "cq-child");
    // cqi basis is 2.0, cqb basis is 1.0: cqmin uses 1.0, cqmax uses 2.0.
    assert!((child.width - 10.0).abs() < 0.001, "{child:?}");
    assert!((child.height - 20.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn container_units_resolve_iteratively_across_nested_containers() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
        declaration(P::Height, length(1.0, sm::LengthUnit::Px)),
    ]);
    let mut middle = element("cq-middle", "div", vec![sm::Node::Element(child)]);
    middle.style.extend([
        declaration(P::ContainerType, keyword("size")),
        declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
        declaration(P::Height, px(100.0)),
    ]);
    let outer = sized_container(
        "cq-outer",
        "size",
        400.0,
        300.0,
        vec![sm::Node::Element(middle)],
    );
    let root = element("root", "div", vec![sm::Node::Element(outer)]);
    let tree = layout_test_tree(root);
    let middle = box_by_id(&tree, "cq-middle");
    let child = box_by_id(&tree, "cq-child");
    // The middle container is 200 wide (50cqw of 400); the child is half of that.
    assert!((middle.width - 200.0).abs() < 0.001, "{middle:?}");
    assert!((child.width - 100.0).abs() < 0.001, "{child:?}");
    assert!(middle.unresolved.is_empty(), "{middle:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn container_units_resolve_padding_gap_margin_and_inset() {
    use sm::StyleProperty as P;
    let mut first = element("cq-first", "div", Vec::new());
    first.style.extend([
        declaration(P::Width, px(10.0)),
        declaration(P::Height, px(10.0)),
    ]);
    let mut second = element("cq-second", "div", Vec::new());
    second.style.extend([
        declaration(P::Width, px(10.0)),
        declaration(P::Height, px(10.0)),
        declaration(P::MarginStart, length(5.0, sm::LengthUnit::Cqw)),
    ]);
    let mut wrapper = displayed(
        element(
            "cq-wrapper",
            "div",
            vec![sm::Node::Element(first), sm::Node::Element(second)],
        ),
        "flex",
    );
    wrapper.style.extend([
        declaration(P::ColumnGap, length(10.0, sm::LengthUnit::Cqw)),
        declaration(P::PaddingStart, length(10.0, sm::LengthUnit::Cqw)),
        declaration(P::Width, px(200.0)),
    ]);
    let container = sized_container(
        "cq-container",
        "size",
        400.0,
        100.0,
        vec![sm::Node::Element(wrapper)],
    );
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let tree = layout_test_tree(root);
    let wrapper_box = box_by_id(&tree, "cq-wrapper");
    let first = box_by_id(&tree, "cq-first");
    let second = box_by_id(&tree, "cq-second");
    // 10cqw of 400 is 40 padding; the gap is another 40 and the margin 20.
    assert!(
        (wrapper_box.padding.left - 40.0).abs() < 0.001,
        "{wrapper_box:?}"
    );
    assert!((first.x - 40.0).abs() < 0.001, "{first:?}");
    assert!(
        (second.x - first.x - 10.0 - 40.0 - 20.0).abs() < 0.001,
        "{first:?} {second:?}"
    );
    assert!(wrapper_box.unresolved.is_empty(), "{wrapper_box:?}");

    let mut positioned = element("cq-positioned", "div", Vec::new());
    positioned.style.extend([
        declaration(P::Position, keyword("absolute")),
        declaration(P::Left, length(10.0, sm::LengthUnit::Cqw)),
        declaration(P::Width, px(10.0)),
        declaration(P::Height, px(10.0)),
    ]);
    let mut container = sized_container(
        "cq-container",
        "size",
        200.0,
        100.0,
        vec![sm::Node::Element(positioned)],
    );
    container
        .style
        .push(declaration(P::Position, keyword("relative")));
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let tree = layout_test_tree(root);
    let positioned = box_by_id(&tree, "cq-positioned");
    assert!((positioned.x - 20.0).abs() < 0.001, "{positioned:?}");
    assert!(positioned.unresolved.is_empty(), "{positioned:?}");
}

#[test]
fn border_radius_in_container_units_is_paint_only_for_layout() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, px(10.0)),
        declaration(P::Height, px(10.0)),
        declaration(P::BorderRadius, length(5.0, sm::LengthUnit::Cqh)),
    ]);
    let container = sized_container(
        "cq-container",
        "size",
        200.0,
        100.0,
        vec![sm::Node::Element(child)],
    );
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "cq-child");
    // Radii paint without moving or sizing the box; the unit never disturbs geometry.
    assert_eq!((child.width, child.height), (10.0, 10.0));
    assert!(
        !child
            .unresolved
            .iter()
            .any(|entry| entry.starts_with("borderRadius:")),
        "{child:?}"
    );
}

#[test]
fn container_units_resolve_grid_tracks() {
    use sm::StyleProperty as P;
    let mut first = element("cq-first", "div", Vec::new());
    first.style.push(declaration(P::Height, px(10.0)));
    let mut second = element("cq-second", "div", Vec::new());
    second.style.push(declaration(P::Height, px(10.0)));
    let mut grid = displayed(
        element(
            "cq-grid",
            "div",
            vec![sm::Node::Element(first), sm::Node::Element(second)],
        ),
        "grid",
    );
    grid.style.push(declaration(
        P::GridTemplateColumns,
        sm::StyleValue::Tracks {
            tracks: vec![
                sm::GridTrack::Length(
                    sm::Length {
                        value: 10.0,
                        unit: sm::LengthUnit::Cqw,
                    }
                    .into(),
                ),
                sm::GridTrack::Fraction(sm::FractionTrack { fr: 1.0 }),
            ],
        },
    ));
    let container = sized_container(
        "cq-container",
        "size",
        400.0,
        100.0,
        vec![sm::Node::Element(grid)],
    );
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let tree = layout_test_tree(root);
    let first = box_by_id(&tree, "cq-first");
    let second = box_by_id(&tree, "cq-second");
    // 10cqw of 400 is a 40px first column; the fraction track takes the rest.
    assert!((first.width - 40.0).abs() < 0.001, "{first:?}");
    assert!((second.x - 40.0).abs() < 0.001, "{second:?}");
    let grid = box_by_id(&tree, "cq-grid");
    assert!(
        !grid
            .unresolved
            .iter()
            .any(|entry| entry.starts_with("gridTemplateColumns:")),
        "{grid:?}"
    );
}

#[test]
fn container_calc_with_clamp_and_min_max_resolves() {
    use sm::StyleProperty as P;
    let mut child = element("cq-child", "div", Vec::new());
    child.style.extend([
        declaration(P::Width, cq_calc("calc(min(80cqw, 150px) + 4px)")),
        declaration(P::Height, length(1.0, sm::LengthUnit::Px)),
    ]);
    let container = sized_container(
        "cq-container",
        "size",
        200.0,
        100.0,
        vec![sm::Node::Element(child)],
    );
    let root = element("root", "div", vec![sm::Node::Element(container)]);
    let tree = layout_test_tree(root);
    let child = box_by_id(&tree, "cq-child");
    // min(160, 150) is 150 plus 4px.
    assert!((child.width - 154.0).abs() < 0.001, "{child:?}");
    assert!(child.unresolved.is_empty(), "{child:?}");
}

/// The chat page of shadcn-store: a group of the size of its page, a panel that gets its share of
/// it, and in the panel a box that scrolls the messages. Neither side of that box counts them.
#[test]
fn a_scroll_container_that_fills_a_panel_does_not_count_its_contents() {
    use sm::StyleProperty as P;
    let percent = |property| declaration(property, length(100., sm::LengthUnit::Percent));
    let number = |property, value| declaration(property, sm::StyleValue::Number { value });
    let set = |style: &mut Vec<sm::StyleDeclaration>, changed: Vec<sm::StyleDeclaration>| {
        for rule in changed {
            style.retain(|old| old.property != rule.property);
            style.push(rule);
        }
    };
    let case = |changed: &str, rules: Vec<sm::StyleDeclaration>| {
        let rules_of = |id: &str| if id == changed { rules.clone() } else { vec![] };
        let mut scroller = element("scroller", "div", vec![text("t", "A message")]);
        scroller.style.extend([
            percent(P::MaxHeight),
            percent(P::MaxWidth),
            number(P::Grow, 1.),
            declaration(P::OverflowX, keyword("auto")),
            declaration(P::OverflowY, keyword("auto")),
        ]);
        set(&mut scroller.style, rules_of("scroller"));
        let mut inside = vec![sm::Node::Element(scroller)];
        if changed == "beside" {
            inside.push(sm::Node::Element(element("beside", "div", vec![])));
        }
        let mut panel = element("panel", "div", inside);
        panel.style.extend([
            declaration(P::Display, keyword("flex")),
            declaration(P::FlexBasis, px(0.)),
            declaration(P::MinWidth, px(0.)),
            declaration(P::MinHeight, px(0.)),
            percent(P::MaxWidth),
            percent(P::MaxHeight),
        ]);
        set(&mut panel.style, rules_of("panel"));
        let mut group = element("group", "div", vec![sm::Node::Element(panel)]);
        group.style.extend([
            declaration(P::Display, keyword("flex")),
            percent(P::Width),
            percent(P::Height),
        ]);
        set(&mut group.style, rules_of("group"));
        let mut page = element("page", "div", vec![sm::Node::Element(group)]);
        page.style.push(declaration(P::Height, px(400.)));
        set(&mut page.style, rules_of("page"));
        let root = element("root", "div", vec![sm::Node::Element(page)]);
        layout_test_tree_facts(root).1["scroller"].scroller_holds_contents
    };
    assert!(case("", vec![]));
    assert!(case("panel", vec![number(P::Grow, 70.)]));
    // Lengths need no line to fill. An automatic minimum is zero for a scroll container.
    let sized = vec![
        declaration(P::Width, px(90.)),
        declaration(P::Height, px(40.)),
    ];
    assert!(case("scroller", sized));
    for (changed, rule) in [
        ("scroller", declaration(P::OverflowX, keyword("visible"))),
        ("scroller", number(P::Grow, 0.)),
        ("scroller", number(P::Shrink, 0.)),
        ("scroller", declaration(P::AlignSelf, keyword("start"))),
        ("scroller", declaration(P::MarginTop, keyword("auto"))),
        ("scroller", declaration(P::MarginStart, keyword("auto"))),
        ("panel", declaration(P::FlexBasis, keyword("auto"))),
        ("panel", declaration(P::MinWidth, keyword("auto"))),
        ("panel", declaration(P::AlignSelf, keyword("center"))),
        ("panel", declaration(P::Wrap, keyword("wrap"))),
        // Its own bar would take room from the scroller, and only the contents ask for one.
        ("panel", declaration(P::OverflowY, keyword("auto"))),
        // An auto track counts the contents, and a share of it does so as well.
        ("panel", declaration(P::Display, keyword("grid"))),
        ("group", declaration(P::Height, keyword("auto"))),
        ("group", declaration(P::Wrap, keyword("wrap"))),
        ("page", declaration(P::Height, keyword("auto"))),
        ("beside", declaration(P::Height, px(1.))),
    ] {
        let name = format!("{changed} {:?}", rule.property);
        assert!(!case(changed, vec![rule]), "{name}");
    }
}
