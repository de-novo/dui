//! Percentage heights inside atomic inline boxes.

use super::*;

fn percentage_rule_text_metrics(element: &mut sm::Element) {
    use sm::StyleProperty as P;
    element.style.extend([
        declaration(P::FontSize, px(16.0)),
        declaration(P::LineHeight, px(24.0)),
    ]);
}

fn percentage_vertical_rule() -> sm::Element {
    use sm::StyleProperty as P;
    let mut rule = element("rule", "div", Vec::new());
    rule.style.extend([
        declaration(P::Display, keyword("inline-block")),
        declaration(P::Width, px(1.0)),
        declaration(P::Height, length(100.0, sm::LengthUnit::Percent)),
        declaration(P::MinHeight, length(1.0, sm::LengthUnit::Em)),
        declaration(P::MarginStart, px(8.0)),
        declaration(P::MarginEnd, px(8.0)),
    ]);
    rule
}

fn padded_percentage_rule_item(extra: Vec<sm::StyleDeclaration>) -> sm::Element {
    use sm::StyleProperty as P;
    let mut item = element(
        "item",
        "div",
        vec![sm::Node::Element(percentage_vertical_rule())],
    );
    item.style.extend([
        declaration(P::PaddingTop, px(4.0)),
        declaration(P::PaddingBottom, px(4.0)),
    ]);
    item.style.extend(extra);
    item
}

fn percentage_rule_container(
    styles: Vec<sm::StyleDeclaration>,
    children: Vec<sm::Node>,
) -> sm::Element {
    let mut container = element("case", "div", children);
    percentage_rule_text_metrics(&mut container);
    container.style.extend(styles);
    container
}

fn layout_percentage_rule_case(container: sm::Element) -> BoxTree {
    layout_test_tree(element("root", "div", vec![sm::Node::Element(container)]))
}

#[test]
fn atomic_inline_percentage_height_uses_specified_flex_and_grid_bases() {
    use sm::StyleProperty as P;

    // Chrome 158 at 16px/24px: the stretched row item is 40px high, so the
    // rule's 100% height is its 32px content box.
    let item = padded_percentage_rule_item(Vec::new());
    let mut sibling = element("sibling", "div", Vec::new());
    sibling.style.push(declaration(P::Height, px(40.0)));
    let container = percentage_rule_container(
        vec![declaration(P::Display, keyword("flex"))],
        vec![sm::Node::Element(item), sm::Node::Element(sibling)],
    );
    let tree = layout_percentage_rule_case(container);
    let item_box = box_by_id(&tree, "item");
    let rule = box_by_id(&tree, "rule");
    assert!(
        (item_box.height - 40.0).abs() < 0.01
            && (rule.height - 32.0).abs() < 0.01
            && rule.unresolved.is_empty(),
        "stretched row: {item_box:?} {rule:?}"
    );

    // A plain auto-height block is content-dependent, so the percentage acts
    // as auto and the 1em minimum wins. The line box still makes the block 24px.
    let mut block = element(
        "item",
        "div",
        vec![sm::Node::Element(percentage_vertical_rule())],
    );
    percentage_rule_text_metrics(&mut block);
    block.style.push(declaration(P::Width, px(100.0)));
    let tree = layout_percentage_rule_case(block);
    let block_box = box_by_id(&tree, "item");
    let rule = box_by_id(&tree, "rule");
    assert!(
        (block_box.height - 24.0).abs() < 0.01
            && (rule.height - 16.0).abs() < 0.01
            && rule.unresolved.is_empty(),
        "auto block: {block_box:?} {rule:?}"
    );

    // The specified 50px content-box height is definite even though padding
    // makes the border box taller.
    let mut block = element(
        "item",
        "div",
        vec![sm::Node::Element(percentage_vertical_rule())],
    );
    percentage_rule_text_metrics(&mut block);
    block.style.extend([
        declaration(P::Height, px(50.0)),
        declaration(P::PaddingTop, px(5.0)),
        declaration(P::PaddingBottom, px(5.0)),
    ]);
    let tree = layout_percentage_rule_case(block);
    let rule = box_by_id(&tree, "rule");
    assert!(
        (rule.height - 50.0).abs() < 0.01 && rule.unresolved.is_empty(),
        "definite block: {rule:?}"
    );

    // Without stretch the row item's content-dependent height is indefinite:
    // the percentage acts as auto, while the 24px line box plus padding makes
    // the item 32px high.
    let item = padded_percentage_rule_item(Vec::new());
    let mut sibling = element("sibling", "div", Vec::new());
    sibling.style.push(declaration(P::Height, px(40.0)));
    let container = percentage_rule_container(
        vec![
            declaration(P::Display, keyword("flex")),
            declaration(P::AlignItems, keyword("start")),
        ],
        vec![sm::Node::Element(item), sm::Node::Element(sibling)],
    );
    let tree = layout_percentage_rule_case(container);
    let item_box = box_by_id(&tree, "item");
    let rule = box_by_id(&tree, "rule");
    assert!(
        (item_box.height - 32.0).abs() < 0.01
            && (rule.height - 16.0).abs() < 0.01
            && rule.unresolved.is_empty(),
        "cross-start row: {item_box:?} {rule:?}"
    );

    // In a definite column flex container the flexed main size is definite.
    let item = padded_percentage_rule_item(vec![
        declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
        declaration(P::FlexBasis, length(0.0, sm::LengthUnit::Percent)),
    ]);
    let container = percentage_rule_container(
        vec![
            declaration(P::Display, keyword("flex")),
            declaration(P::Direction, keyword("column")),
            declaration(P::Height, px(60.0)),
        ],
        vec![sm::Node::Element(item)],
    );
    let tree = layout_percentage_rule_case(container);
    let item_box = box_by_id(&tree, "item");
    let rule = box_by_id(&tree, "rule");
    assert!(
        (item_box.height - 60.0).abs() < 0.01
            && (rule.height - 52.0).abs() < 0.01
            && rule.unresolved.is_empty(),
        "flexed column main size: {item_box:?} {rule:?}"
    );

    // After fixed track sizing the grid area is definite; the stretched item's
    // content box is 44px - 8px padding = 36px.
    let item = padded_percentage_rule_item(Vec::new());
    let container = percentage_rule_container(
        vec![
            declaration(P::Display, keyword("grid")),
            declaration(P::GridTemplateRows, fixed_grid_tracks(&[44.0])),
        ],
        vec![sm::Node::Element(item)],
    );
    let tree = layout_percentage_rule_case(container);
    let item_box = box_by_id(&tree, "item");
    let rule = box_by_id(&tree, "rule");
    assert!(
        (item_box.height - 44.0).abs() < 0.01
            && (rule.height - 36.0).abs() < 0.01
            && rule.unresolved.is_empty(),
        "grid area: {item_box:?} {rule:?}"
    );
}

#[test]
fn atomic_inline_percentage_calc_height_uses_the_outer_definite_basis() {
    use sm::StyleProperty as P;
    let mut rule = percentage_vertical_rule();
    rule.style
        .retain(|declaration| declaration.property != P::Height);
    rule.style
        .push(declaration(P::Height, flow_calc("calc(100% - 2px)")));
    let mut item = element("item", "div", vec![sm::Node::Element(rule)]);
    item.style.extend([
        declaration(P::PaddingTop, px(4.0)),
        declaration(P::PaddingBottom, px(4.0)),
    ]);
    let mut sibling = element("sibling", "div", Vec::new());
    sibling.style.push(declaration(P::Height, px(40.0)));
    let container = percentage_rule_container(
        vec![declaration(P::Display, keyword("flex"))],
        vec![sm::Node::Element(item), sm::Node::Element(sibling)],
    );
    let tree = layout_percentage_rule_case(container);
    let item_box = box_by_id(&tree, "item");
    let rule = box_by_id(&tree, "rule");
    assert!(
        (item_box.height - 40.0).abs() < 0.01
            && (rule.height - 30.0).abs() < 0.01
            && rule.unresolved.is_empty(),
        "{item_box:?} {rule:?}"
    );
}

#[test]
fn atomic_inline_percentage_height_stays_unknown_for_unproven_flex_context() {
    use sm::StyleProperty as P;
    for property in [P::Direction, P::AlignItems] {
        let item = padded_percentage_rule_item(Vec::new());
        let mut sibling = element("sibling", "div", Vec::new());
        sibling.style.push(declaration(P::Height, px(40.0)));
        let container = percentage_rule_container(
            vec![
                declaration(P::Display, keyword("flex")),
                declaration(
                    property,
                    sm::StyleValue::Unresolved {
                        reason: "unresolved test value".to_owned(),
                        text: "var(--unproven)".to_owned(),
                        refinement: None,
                    },
                ),
            ],
            vec![sm::Node::Element(item), sm::Node::Element(sibling)],
        );
        let tree = layout_percentage_rule_case(container);
        let rule = box_by_id(&tree, "rule");
        assert!(
            rule.unresolved.iter().any(|entry| {
                entry == "height: atomic inline percentage height basis is not proven"
            }),
            "{property:?}: {rule:?}"
        );
    }
}

#[test]
fn atomic_inline_percentage_height_does_not_call_aspect_ratio_auto_content_dependent() {
    use sm::StyleProperty as P;
    let mut block = element(
        "item",
        "div",
        vec![sm::Node::Element(percentage_vertical_rule())],
    );
    percentage_rule_text_metrics(&mut block);
    block.style.extend([
        declaration(P::Width, px(100.0)),
        declaration(P::AspectRatio, sm::StyleValue::Number { value: 1.0 }),
    ]);
    let tree = layout_percentage_rule_case(block);
    let rule = box_by_id(&tree, "rule");
    assert!(
        rule.unresolved.iter().any(|entry| {
            entry == "height: atomic inline percentage height basis is not proven"
        }),
        "{rule:?}"
    );
}

#[test]
fn atomic_inline_percentage_height_respects_flex_main_and_grid_track_proofs() {
    use sm::StyleProperty as P;

    // Even without positive free-space distribution, the post-flexing main
    // size in a definite column container is definite (Flexbox §9.8). The
    // 32px item has a 24px content box after its vertical padding.
    let item = padded_percentage_rule_item(Vec::new());
    let container = percentage_rule_container(
        vec![
            declaration(P::Display, keyword("flex")),
            declaration(P::Direction, keyword("column")),
            declaration(P::Height, px(60.0)),
        ],
        vec![sm::Node::Element(item)],
    );
    let tree = layout_percentage_rule_case(container);
    let item_box = box_by_id(&tree, "item");
    let rule = box_by_id(&tree, "rule");
    assert!(
        (item_box.height - 32.0).abs() < 0.01
            && (rule.height - 24.0).abs() < 0.01
            && rule.unresolved.is_empty(),
        "post-flex column main size: {item_box:?} {rule:?}"
    );

    // A definite main-size property is also a definite flex base size when
    // `flex-basis` is auto. Shrinking can change the used size, but that
    // post-flexing size remains definite for the item's contents.
    let item = padded_percentage_rule_item(vec![declaration(P::Height, px(100.0))]);
    let container = percentage_rule_container(
        vec![
            declaration(P::Display, keyword("flex")),
            declaration(P::Direction, keyword("column")),
            declaration(P::Height, px(60.0)),
        ],
        vec![sm::Node::Element(item)],
    );
    let tree = layout_percentage_rule_case(container);
    let item_box = box_by_id(&tree, "item");
    let rule = box_by_id(&tree, "rule");
    assert!(
        (item_box.height - 60.0).abs() < 0.01
            && (rule.height - 52.0).abs() < 0.01
            && rule.unresolved.is_empty(),
        "shrunk definite flex basis: {item_box:?} {rule:?}"
    );

    // An unresolved track input cannot prove that the used row really is the
    // item's definite grid area.
    let unresolved_tracks = sm::StyleValue::Unresolved {
        reason: "unresolved test value".to_owned(),
        text: "var(--row)".to_owned(),
        refinement: None,
    };
    let item = padded_percentage_rule_item(Vec::new());
    let container = percentage_rule_container(
        vec![
            declaration(P::Display, keyword("grid")),
            declaration(P::GridTemplateRows, unresolved_tracks),
        ],
        vec![sm::Node::Element(item)],
    );
    let tree = layout_percentage_rule_case(container);
    let rule = box_by_id(&tree, "rule");
    assert!(
        rule.unresolved.iter().any(|entry| {
            entry == "height: atomic inline percentage height basis is not proven"
        }),
        "unresolved grid track: {rule:?}"
    );
}

#[test]
fn atomic_inline_percentage_min_max_heights_use_their_indefinite_fallbacks() {
    use sm::StyleProperty as P;
    let atomic = |vertical: Vec<sm::StyleDeclaration>| {
        let mut child = element("child", "div", Vec::new());
        child.style.push(declaration(P::Height, px(10.0)));
        let mut atomic = element("rule", "div", vec![sm::Node::Element(child)]);
        atomic.style.extend([
            declaration(P::Display, keyword("inline-block")),
            declaration(P::Width, px(1.0)),
        ]);
        atomic.style.extend(vertical);
        atomic
    };
    let block = |child: sm::Element, height: Option<f64>| {
        let mut block = element("item", "div", vec![sm::Node::Element(child)]);
        if let Some(height) = height {
            block.style.push(declaration(P::Height, px(height)));
        }
        block
    };

    let tree = layout_percentage_rule_case(block(
        atomic(vec![declaration(
            P::MinHeight,
            length(50.0, sm::LengthUnit::Percent),
        )]),
        None,
    ));
    let rule = box_by_id(&tree, "rule");
    assert!(
        (rule.height - 10.0).abs() < 0.01 && rule.unresolved.is_empty(),
        "indefinite percentage minimum: {rule:?}"
    );

    let tree = layout_percentage_rule_case(block(
        atomic(vec![declaration(
            P::MinHeight,
            length(50.0, sm::LengthUnit::Percent),
        )]),
        Some(40.0),
    ));
    let rule = box_by_id(&tree, "rule");
    assert!(
        (rule.height - 20.0).abs() < 0.01 && rule.unresolved.is_empty(),
        "definite percentage minimum: {rule:?}"
    );

    let mut child = element("child", "div", Vec::new());
    child.style.push(declaration(P::Height, px(30.0)));
    let mut tall_atomic = element("rule", "div", vec![sm::Node::Element(child)]);
    tall_atomic.style.extend([
        declaration(P::Display, keyword("inline-block")),
        declaration(P::Width, px(1.0)),
        declaration(P::MaxHeight, length(50.0, sm::LengthUnit::Percent)),
    ]);
    let tree = layout_percentage_rule_case(block(tall_atomic, None));
    let rule = box_by_id(&tree, "rule");
    assert!(
        (rule.height - 30.0).abs() < 0.01 && rule.unresolved.is_empty(),
        "indefinite percentage maximum: {rule:?}"
    );

    let mut child = element("child", "div", Vec::new());
    child.style.push(declaration(P::Height, px(30.0)));
    let mut tall_atomic = element("rule", "div", vec![sm::Node::Element(child)]);
    tall_atomic.style.extend([
        declaration(P::Display, keyword("inline-block")),
        declaration(P::Width, px(1.0)),
        declaration(P::MaxHeight, length(50.0, sm::LengthUnit::Percent)),
    ]);
    let tree = layout_percentage_rule_case(block(tall_atomic, Some(40.0)));
    let rule = box_by_id(&tree, "rule");
    assert!(
        (rule.height - 20.0).abs() < 0.01 && rule.unresolved.is_empty(),
        "definite percentage maximum: {rule:?}"
    );
}

#[test]
fn atomic_flex_item_percentage_calc_resolves_against_definite_container() {
    use sm::StyleProperty as P;
    // Chrome: a 36px border-box inline-flex container with 3px vertical padding has a
    // 30px content box, so the button's calc(100% - 1px) is 29px at y = 3px (border-box
    // item), or 29px plus its own 2px + 2px padding (content-box item).
    for (sizing, item_padding, expected) in [("border-box", 0.0, 29.0), ("content-box", 2.0, 33.0)]
    {
        let item = vec![
            declaration(P::Height, flow_calc("calc(100% - 1px)")),
            declaration(P::BoxSizing, keyword(sizing)),
            declaration(P::PaddingTop, px(item_padding)),
            declaration(P::PaddingBottom, px(item_padding)),
        ];
        let tree = layout_test_tree(atomic_percentage_calc_tree(
            definite_flex_container(),
            item,
            false,
        ));
        let parent = box_by_id(&tree, "parent");
        let node = box_by_id(&tree, "probe");
        assert!(
            node.unresolved.is_empty()
                && (node.height - expected).abs() < 0.01
                && (node.y - parent.y - 3.0).abs() < 0.01,
            "{sizing}: {node:?} in {parent:?}"
        );
    }
    // An inline-block container is a block container, so CSS2 §10.5 alone applies. Its
    // content-box height is the specified 40px; the border does not reduce it.
    let container = vec![
        declaration(P::Display, keyword("inline-block")),
        declaration(P::Height, px(40.0)),
        declaration(P::BorderTopStyle, keyword("solid")),
        declaration(P::BorderTopWidth, px(2.0)),
    ];
    let item = vec![declaration(P::Height, flow_calc("calc(50% + 4px)"))];
    let tree = layout_test_tree(atomic_percentage_calc_tree(container, item, false));
    let node = box_by_id(&tree, "probe");
    assert!(
        node.unresolved.is_empty() && (node.height - 24.0).abs() < 0.01,
        "{node:?}"
    );
}

#[test]
fn atomic_flex_item_percentage_calc_uses_the_constrained_container_height() {
    use sm::StyleProperty as P;
    // CSS Sizing 3 §5 keeps a height definite when definite min/max constraints clamp
    // it. The 36px border-box height clamps to 20px, so calc(100% - 1px) is 19px.
    let container = vec![
        declaration(P::Display, keyword("inline-flex")),
        declaration(P::Height, px(36.0)),
        declaration(P::MaxHeight, px(20.0)),
        declaration(P::BoxSizing, keyword("border-box")),
    ];
    let item = vec![declaration(P::Height, flow_calc("calc(100% - 1px)"))];
    let tree = layout_test_tree(atomic_percentage_calc_tree(container, item, false));
    let node = box_by_id(&tree, "probe");
    assert!(
        node.unresolved.is_empty() && (node.height - 19.0).abs() < 0.01,
        "{node:?}"
    );
}

#[test]
fn atomic_flex_item_percentage_calc_resolves_known_font_metrics() {
    use sm::StyleProperty as P;
    let container = vec![
        declaration(P::Display, keyword("inline-flex")),
        declaration(P::Height, px(36.0)),
        declaration(P::BoxSizing, keyword("border-box")),
    ];
    let item = vec![declaration(P::Height, flow_calc("calc(100% - 1ch)"))];
    let tree = layout_test_tree(atomic_percentage_calc_tree(container, item, false));
    let node = box_by_id(&tree, "probe");
    assert!(
        node.unresolved.is_empty() && (node.height - 27.68).abs() < 0.01,
        "{node:?}"
    );
}

#[test]
fn atomic_inline_percentage_height_uses_auto_not_the_viewport() {
    use sm::StyleProperty as P;
    let container = vec![
        declaration(P::Display, keyword("inline-flex")),
        declaration(P::Height, length(50.0, sm::LengthUnit::Percent)),
    ];
    let item = vec![declaration(P::Width, px(10.0))];
    let tree = layout_test_tree(atomic_percentage_calc_tree(container, item, false));
    let parent = box_by_id(&tree, "parent");
    assert!(
        (parent.height - 19.2).abs() < 0.01 && parent.unresolved.is_empty(),
        "{parent:?}"
    );
}

#[test]
fn atomic_flex_item_percentage_calc_stays_unresolved_without_a_proven_basis() {
    use sm::StyleProperty as P;
    let base = || {
        vec![
            declaration(P::Display, keyword("inline-flex")),
            declaration(P::BoxSizing, keyword("border-box")),
        ]
    };
    let with = |extra: Vec<sm::StyleDeclaration>| {
        let mut container = base();
        container.extend(extra);
        container
    };
    let cases: Vec<(
        &str,
        Vec<sm::StyleDeclaration>,
        Option<sm::StyleValue>,
        bool,
    )> = vec![
        ("content-sized container", base(), None, false),
        (
            "auto height",
            with(vec![declaration(P::Height, keyword("auto"))]),
            None,
            false,
        ),
        (
            "percentage container height",
            with(vec![declaration(
                P::Height,
                length(50.0, sm::LengthUnit::Percent),
            )]),
            None,
            false,
        ),
        (
            "pending container calc",
            with(vec![declaration(P::Height, flow_calc("calc(100% - 4px)"))]),
            None,
            false,
        ),
        (
            "column flex main size",
            with(vec![
                declaration(P::Height, px(36.0)),
                declaration(P::Direction, keyword("column")),
            ]),
            None,
            false,
        ),
        (
            "inline grid area",
            vec![
                declaration(P::Display, keyword("inline-grid")),
                declaration(P::Height, px(36.0)),
            ],
            None,
            false,
        ),
        (
            "container percentage padding",
            with(vec![
                declaration(P::Height, px(36.0)),
                declaration(P::PaddingTop, length(5.0, sm::LengthUnit::Percent)),
            ]),
            None,
            false,
        ),
        (
            "unknown term",
            with(vec![declaration(P::Height, px(36.0))]),
            Some(flow_calc("calc(100% - var(--gap))")),
            false,
        ),
        (
            "other unresolved reason",
            with(vec![declaration(P::Height, px(36.0))]),
            Some(sm::StyleValue::Unresolved {
                reason: "unproven cascade".into(),
                text: "calc(100% - 1px)".into(),
                refinement: None,
            }),
            false,
        ),
        (
            "indirect child",
            with(vec![declaration(P::Height, px(36.0))]),
            None,
            true,
        ),
    ];
    for (label, container, value, wrap) in cases {
        let value = value.unwrap_or_else(|| flow_calc("calc(100% - 1px)"));
        let tree = layout_test_tree(atomic_percentage_calc_tree(
            container,
            vec![declaration(P::Height, value)],
            wrap,
        ));
        let node = box_by_id(&tree, "probe");
        assert!(
            node.unresolved
                .iter()
                .any(|entry| entry.starts_with("height:")),
            "{label}: {node:?}"
        );
    }
}
