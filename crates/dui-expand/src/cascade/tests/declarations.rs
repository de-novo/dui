//! Built declarations that reach the expanded style.

use super::selectors::namespace_test_record;
use super::support::{expansion_model, location};
use crate::cascade::contribution::shorthand_covers;
use crate::cascade::element_ctx::ElementCascadeCtx;
use crate::cascade::element_tree::ElementTree;
use dui_core::source_model as sm;
use serde_json::json;

#[test]
fn place_shorthands_cover_their_alignment_longhands() {
    assert!(shorthand_covers("place-items", "align-items"));
    assert!(shorthand_covers("place-items", "justify-items"));
    assert!(shorthand_covers("place-self", "align-self"));
    assert!(shorthand_covers("place-self", "justify-self"));
    assert!(shorthand_covers("place-content", "align-content"));
    assert!(shorthand_covers("place-content", "justify-content"));
    assert!(!shorthand_covers("place-items", "align-self"));
    assert!(!shorthand_covers("place-content", "justify-items"));
}

#[test]
fn inherited_keywords_follow_the_parent_chain_at_any_depth() {
    use crate::cascade::evidence::InheritedKeyword::{Initial, Unknown, Value};
    for (property, keyword, expected) in [
        ("direction", "rtl", Value("rtl".into())),
        ("direction", "ltr", Value("ltr".into())),
        ("writing-mode", "vertical-rl", Value("vertical-rl".into())),
        (
            "writing-mode",
            "horizontal-tb",
            Value("horizontal-tb".into()),
        ),
        ("direction", "initial", Initial),
        ("direction", "revert", Unknown),
    ] {
        let file = dui_css::StylesheetFile::parse("test.css", format!(
            "main{{{property}:{keyword}}} section{{{property}:inherit}} aside{{{property}:unset}}"
        )).expect("built CSS");
        let table = dui_css::parse_file(&file).model;
        let ids = crate::cascade::rule_lookup::exact_rule_ids_uncached(&table, property);
        let elements = (0usize..68)
            .map(|i| {
                namespace_test_record(
                    match i {
                        0 => "main",
                        1 => "section",
                        2 => "aside",
                        _ => "div",
                    },
                    i.checked_sub(1),
                )
            })
            .collect();
        let tree = ElementTree {
            subject_index: None,
            autofocus: Default::default(),
            elements,
            by_id: Default::default(),
            table_identity: crate::cascade::identity::next_table_identity(),
            evaluation_scope: crate::cascade::identity::next_evaluation_scope(),
            container_inline_sizes: std::collections::BTreeMap::new(),
            font_minimums: None,
            scrollbar: None,
            execution_quiet_ms: None,
        };
        for depth in [2, 32, 33, 67] {
            assert_eq!(
                crate::cascade::inherited_keyword::inherited_keyword(
                    ElementCascadeCtx {
                        table: &table,
                        tree: &tree,
                        element: depth,
                        viewport: None,
                        color_scheme: None
                    },
                    ids.clone(),
                    property
                ),
                expected,
                "{property} {keyword} at {depth}"
            );
        }
    }
}

#[test]
fn built_css_float_and_clear_reach_the_expanded_style() {
    let mut value = serde_json::to_value(expansion_model(0)).expect("model json");
    let declarations = value["builtCssCascade"]["rules"][0]["declarations"]
        .as_array_mut()
        .expect("rule declarations");
    for (css_property, keyword_value) in [("float", "left"), ("clear", "both")] {
        declarations.push(json!({
            "cssProperty": css_property,
            "important": false,
            "longhands": [{
                "cssProperty": css_property,
                "value": {"kind":"keyword","value":keyword_value}
            }],
            "from": {"syntax":"stylesheet","text":format!("{css_property}:{keyword_value}"),"location":location()}
        }));
    }
    let model: sm::SourceModel = serde_json::from_value(value).expect("float source model");
    let expanded = crate::expand_model(
        &model,
        &crate::options::ExpandOptions {
            component: "root".into(),
            values: crate::options::InputValues::default(),
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion");
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("element root");
    };
    for (property, expected) in [
        (sm::StyleProperty::Float, "left"),
        (sm::StyleProperty::Clear, "both"),
    ] {
        assert!(
            root.style.iter().any(|declaration| {
                declaration.property == property
                    && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == expected)
            }),
            "missing {property:?}: {:?}",
            root.style
        );
    }
}

#[test]
fn object_fit_and_position_reach_the_expanded_style() {
    let style = expanded_declaration_style(&[
        ("object-fit", "cover", false),
        ("object-position", "right 10px bottom 20px", false),
    ]);
    assert!(
        style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::ReplacedContentFit
                && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "cover")
        }),
        "missing replacedContentFit: {style:?}"
    );
    let position = style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::ReplacedContentPosition)
        .unwrap_or_else(|| panic!("missing replacedContentPosition: {style:?}"));
    let sm::StyleValue::Position { x, y } = &position.value else {
        panic!("replacedContentPosition must be typed: {position:?}")
    };
    assert_eq!(x.alignment, 1.0);
    assert_eq!(
        x.offset.as_ref().map(|length| (length.value, length.unit)),
        Some((-10.0, sm::LengthUnit::Px))
    );
    assert_eq!(y.alignment, 1.0);
    assert_eq!(
        y.offset.as_ref().map(|length| (length.value, length.unit)),
        Some((-20.0, sm::LengthUnit::Px))
    );
}

#[test]
fn object_fit_and_position_use_the_consuming_grammar_after_substitution() {
    let style = expanded_declaration_style(&[
        ("--fit", "cover", false),
        ("--position", "right 10px bottom 20px", false),
        ("object-fit", "var(--fit)", false),
        ("object-position", "var(--position)", false),
    ]);
    assert!(
        style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::ReplacedContentFit
                && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "cover")
        }),
        "missing substituted replacedContentFit: {style:?}"
    );
    let position = style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::ReplacedContentPosition)
        .unwrap_or_else(|| panic!("missing substituted replacedContentPosition: {style:?}"));
    assert!(
        matches!(
            &position.value,
            sm::StyleValue::Position { x, y }
                if x.alignment == 1.0
                    && matches!(x.offset, Some(sm::Length { value, unit: sm::LengthUnit::Px }) if value == -10.0)
                    && y.alignment == 1.0
                    && matches!(y.offset, Some(sm::Length { value, unit: sm::LengthUnit::Px }) if value == -20.0)
        ),
        "substituted position: {position:?}"
    );
}

#[test]
fn object_fit_css_wide_initial_uses_the_spec_initial_value() {
    for keyword in ["initial", "unset"] {
        let style = expanded_declaration_style(&[("object-fit", keyword, false)]);
        let fit = style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::ReplacedContentFit)
            .unwrap_or_else(|| panic!("missing replacedContentFit for {keyword}: {style:?}"));
        assert!(
            matches!(&fit.value, sm::StyleValue::Keyword { value } if value == "fill"),
            "{keyword}: {fit:?}"
        );
    }
}

#[test]
fn shape_outside_winners_become_wrap_shapes_with_the_margin_box_default() {
    let style = expanded_declaration_style(&[
        ("shape-outside", "circle(50%)", false),
        ("shape-margin", "10px", false),
    ]);
    let wrap = style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::WrapShape)
        .map(|declaration| declaration.value.clone());
    let Some(sm::StyleValue::ClipShape { clips }) = wrap else {
        panic!("wrap shape: {style:?}");
    };
    assert_eq!(
        clips[0].reference_box,
        Some(sm::ClipShapeReferenceBox::MarginBox)
    );
    assert!(
        style
            .iter()
            .any(|declaration| declaration.property == sm::StyleProperty::WrapShapeMargin)
    );
}

#[test]
fn offset_path_winners_become_motion_styles_and_place_the_offset_transform() {
    let style = expanded_declaration_style(&[
        ("offset-path", "ray(90deg closest-side)", false),
        ("offset-distance", "50%", false),
        ("offset-rotate", "reverse 10deg", false),
        ("offset-anchor", "left top", false),
        ("transform", "scale(2)", false),
        ("rotate", "45deg", false),
    ]);
    let value = |property| {
        style
            .iter()
            .find(|declaration| declaration.property == property)
            .map(|declaration| declaration.value.clone())
            .unwrap_or_else(|| panic!("missing {property:?}: {style:?}"))
    };
    assert!(matches!(
        value(sm::StyleProperty::OffsetPath),
        sm::StyleValue::ClipShape { .. }
    ));
    assert_eq!(
        value(sm::StyleProperty::OffsetRotateMode),
        sm::StyleValue::Keyword {
            value: "reverse".into()
        }
    );
    assert_eq!(
        value(sm::StyleProperty::OffsetRotateAngle),
        sm::StyleValue::Number { value: 10.0 }
    );
    assert!(matches!(
        value(sm::StyleProperty::OffsetDistance),
        sm::StyleValue::Length { .. }
    ));
    // CSS Transforms 2 §6: `transform` applies first, then the offset transform, then
    // `rotate`, in paint-time order.
    let sm::StyleValue::Transforms { operations } = value(sm::StyleProperty::Transform) else {
        panic!("transforms: {style:?}");
    };
    assert!(matches!(operations[0], sm::TransformOperation::Scale(_)));
    assert!(matches!(operations[1], sm::TransformOperation::Offset(_)));
    assert!(matches!(operations[2], sm::TransformOperation::Rotate(_)));
    // Without an offset path no place is recorded.
    let style = expanded_declaration_style(&[("transform", "scale(2)", false)]);
    let Some(sm::StyleValue::Transforms { operations }) = style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Transform)
        .map(|declaration| declaration.value.clone())
    else {
        panic!("transforms: {style:?}");
    };
    assert_eq!(operations.len(), 1);
}

#[test]
fn object_position_css_wide_initial_uses_the_spec_initial_value() {
    for keyword in ["initial", "unset"] {
        let style = expanded_declaration_style(&[("object-position", keyword, false)]);
        let position = style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::ReplacedContentPosition)
            .unwrap_or_else(|| panic!("missing replacedContentPosition for {keyword}: {style:?}"));
        assert!(
            matches!(
                &position.value,
                sm::StyleValue::Position { x, y }
                    if x.alignment == 0.5
                        && x.offset.is_none()
                        && y.alignment == 0.5
                        && y.offset.is_none()
            ),
            "{keyword}: {position:?}"
        );
    }
}

fn expanded_declaration_style(declarations: &[(&str, &str, bool)]) -> Vec<sm::StyleDeclaration> {
    let mut model = expansion_model(0);
    let table = model.built_css_cascade.as_mut().expect("cascade");
    for &(name, raw, important) in declarations {
        let mut rule = table.rules[0].clone();
        rule.id = format!("rule-{:04}", table.rules.len());
        rule.source_order = table.rules.len() as u32 + 1;
        rule.important = important;
        let mut from = rule.declarations[0].from.clone();
        from.text = format!("{name}:{raw}");
        rule.declarations = vec![dui_css::expand_declaration(name, raw, important, from)];
        table.candidate_sets[0].rule_ids.push(rule.id.clone());
        table.rules.push(rule);
    }
    let expanded = crate::expand_model(
        &model,
        &crate::options::ExpandOptions {
            component: "root".into(),
            values: crate::options::InputValues::default(),
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion");
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("element root");
    };
    root.style.clone()
}

#[test]
fn built_css_scrollbar_properties_reach_the_expanded_model() {
    use sm::{StyleProperty as P, StyleValue as V};
    let style = expanded_declaration_style(&[
        ("scrollbar-width", "thin", false),
        ("scrollbar-color", "#112233 rgb(10 20 30 / 50%)", false),
        ("scrollbar-gutter", "both-edges stable", false),
    ]);
    assert!(
        style.iter().any(|declaration| {
            declaration.property == P::ScrollbarWidth
                && matches!(&declaration.value, V::Keyword { value } if value == "thin")
        }),
        "missing modeled scrollbar-width: {style:?}"
    );
    assert!(
        style.iter().any(|declaration| {
            declaration.property == P::ScrollbarGutter
                && matches!(&declaration.value, V::Keyword { value } if value == "stable both-edges")
        }),
        "missing canonical modeled scrollbar-gutter: {style:?}"
    );
    assert!(
        style.iter().any(|declaration| {
            declaration.property == P::ScrollbarColor
                && matches!(
                    &declaration.value,
                    V::ScrollbarColor { thumb, track, .. }
                        if thumb == "#112233" && track == "#0a141e80"
                )
        }),
        "missing modeled scrollbar-color pair: {style:?}"
    );
}

#[test]
fn scrollbar_color_inherits_and_scrollbar_properties_leave_unmodeled_style() {
    use sm::{StyleProperty as P, StyleValue as V};
    let mut model = expansion_model(0);
    {
        let table = model.built_css_cascade.as_mut().expect("cascade");
        let from = table.rules[0].declarations[0].from.clone();
        table.rules[0].declarations = [
            ("scrollbar-width", "none"),
            ("scrollbar-color", "#112233 #445566"),
            ("scrollbar-gutter", "stable"),
        ]
        .into_iter()
        .map(|(name, raw)| {
            let mut source = from.clone();
            source.text = format!("{name}:{raw}");
            dui_css::expand_declaration(name, raw, false, source)
        })
        .collect();
    }
    {
        let sm::Node::Element(root) = &mut model.components[0].root else {
            panic!("element root")
        };
        let mut child = root.clone();
        child.id = "child".into();
        child.props.clear();
        child.style.clear();
        child.children.clear();
        child.unmodeled_style.clear();
        root.children.push(sm::Node::Element(child));
    }
    let expanded = crate::expand_model(
        &model,
        &crate::options::ExpandOptions {
            component: "root".into(),
            values: crate::options::InputValues::default(),
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion");
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("element root")
    };
    let sm::Node::Element(child) = &root.children[0] else {
        panic!("element child")
    };
    for (element, name) in [(root, "root"), (child, "child")] {
        assert!(
            !element.unmodeled_style.iter().any(|entry| {
                matches!(
                    entry.css_property.as_str(),
                    "scrollbar-width" | "scrollbar-color" | "scrollbar-gutter"
                )
            }),
            "{name} kept a modeled scrollbar property in unmodeledStyle: {:?}",
            element.unmodeled_style
        );
    }
    for (property, keyword) in [(P::ScrollbarWidth, "none"), (P::ScrollbarGutter, "stable")] {
        assert!(
            root.style.iter().any(|declaration| {
                declaration.property == property
                    && matches!(&declaration.value, V::Keyword { value } if value == keyword)
            }),
            "missing root {property:?}: {:?}",
            root.style
        );
        assert!(
            !child
                .style
                .iter()
                .any(|declaration| declaration.property == property),
            "non-inherited {property:?} reached the child: {:?}",
            child.style
        );
    }
    for (element, name) in [(root, "root"), (child, "child")] {
        assert!(
            element.style.iter().any(|declaration| {
                declaration.property == P::ScrollbarColor
                    && matches!(
                        &declaration.value,
                        V::ScrollbarColor { thumb, track, .. }
                            if thumb == "#112233" && track == "#445566"
                    )
            }),
            "{name} missing the inherited scrollbar-color pair: {:?}",
            element.style
        );
    }
}

#[test]
fn named_colors_survive_cascade_priority_and_custom_property_substitution() {
    use sm::{StyleProperty as P, StyleValue as V};
    let style = expanded_declaration_style(&[
        ("--ink", "WhItE", false),
        ("color", "var(--ink)", true),
        ("color", "green", false),
        ("background-color", "var(--missing, ReBeccAPurple)", false),
        ("border-top-color", "var(--ink)", false),
        ("font-family", "var(--ink)", false),
    ]);
    for (property, hex) in [
        (P::Color, "#ffffff"),
        (P::Background, "#663399"),
        (P::BorderTopColor, "#ffffff"),
    ] {
        assert!(
            style.iter().any(|d| d.property == property
                && matches!(&d.value, V::Color {value, ..} if value == hex)),
            "{property:?} {style:?}"
        );
    }
    assert!(
        style.iter().any(|d| d.property == P::FontFamily
            && matches!(&d.value, V::Keyword {value} if value == "WhItE")),
        "{style:?}"
    );
    // A page is light unless it says otherwise.
    let style = expanded_declaration_style(&[("color", "CanvasText", false)]);
    assert!(
        style.iter().any(|d| d.property == P::Color
            && matches!(&d.value, V::Color {value, ..} if value == "#000000")),
        "{style:?}"
    );
    let style =
        expanded_declaration_style(&[("color", "white", false), ("color", "mysterycolor", false)]);
    assert!(
        style
            .iter()
            .any(|d| d.property == P::Color && matches!(d.value, V::Unresolved { .. })),
        "{style:?}"
    );
}

#[test]
fn implicit_grid_winners_use_the_consuming_grammar_after_substitution() {
    use sm::{StyleProperty as P, StyleValue as V};
    let style = expanded_declaration_style(&[
        ("--size", "42px", false),
        ("--flow", "column", false),
        ("grid-auto-flow", "var(--flow)", true),
        ("grid-auto-flow", "row", false),
        ("grid-auto-columns", "var(--size)", false),
        ("grid-auto-rows", "minmax(0, 1fr) var(--size)", false),
    ]);
    let value = |p| {
        &style
            .iter()
            .find(|d| d.property == p)
            .expect("grid longhand")
            .value
    };
    assert!(matches!(value(P::GridAutoFlow), V::Keyword { value } if value == "column"));
    assert!(matches!(value(P::GridAutoColumns), V::Tracks { tracks }
        if matches!(tracks.as_slice(), [sm::GridTrack::Length(length)] if length.value == 42. && length.unit == sm::LengthUnit::Px)));
    assert!(matches!(value(P::GridAutoRows), V::Tracks { tracks }
        if matches!(tracks.as_slice(), [sm::GridTrack::MinMax(_), sm::GridTrack::Length(_)])));
}

#[test]
fn implicit_grid_opaque_winners_block_prior_values_until_overridden() {
    use sm::{StyleProperty as P, StyleValue as V};
    for raw in ["auto-flow dense 40px / 1fr", "var(--opaque-grid)"] {
        let style = expanded_declaration_style(&[
            ("--opaque-grid", "auto-flow dense 40px / 1fr", false),
            ("grid-auto-flow", "column", false),
            ("grid-auto-columns", "12px", false),
            ("grid", raw, false),
            ("grid-auto-rows", "initial", false),
        ]);
        for property in [P::GridAutoFlow, P::GridAutoColumns] {
            assert!(
                style
                    .iter()
                    .any(|d| d.property == property && matches!(d.value, V::Unresolved { .. })),
                "{property:?} via {raw}: {style:?}"
            );
        }
        assert!(
            style.iter().any(|d| d.property == P::GridAutoRows
                && matches!(&d.value, V::Tracks { tracks }
            if matches!(tracks.as_slice(), [sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto)]))),
            "{style:?}"
        );
    }
    let substituted = expanded_declaration_style(&[
        ("--grid", "1fr / 2fr", false),
        ("grid-auto-flow", "column", false),
        ("grid-auto-columns", "12px", false),
        ("grid", "var(--grid)", false),
        ("grid-auto-rows", "initial", false),
    ]);
    assert!(substituted.iter().any(|d| d.property == P::GridTemplateRows
        && matches!(&d.value, V::Tracks { tracks } if matches!(tracks.as_slice(), [sm::GridTrack::Fraction(f)] if f.fr == 1.0))), "{substituted:?}");
    assert!(substituted.iter().any(|d| d.property == P::GridTemplateColumns
        && matches!(&d.value, V::Tracks { tracks } if matches!(tracks.as_slice(), [sm::GridTrack::Fraction(f)] if f.fr == 2.0))), "{substituted:?}");
    assert!(
        substituted.iter().any(|d| d.property == P::GridAutoFlow
            && matches!(&d.value, V::Keyword { value } if value == "row")),
        "{substituted:?}"
    );
    let modeled = expanded_declaration_style(&[
        ("grid-auto-flow", "column", false),
        ("grid-auto-columns", "12px", false),
        ("grid", "auto-flow 40px / 1fr", false),
        ("grid-auto-rows", "initial", false),
    ]);
    assert!(
        modeled.iter().any(|d| d.property == P::GridAutoFlow
            && matches!(&d.value, V::Keyword { value } if value == "row")),
        "{modeled:?}"
    );
    assert!(modeled.iter().any(|d| d.property == P::GridAutoColumns
        && matches!(&d.value, V::Tracks { tracks } if matches!(tracks.as_slice(), [sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto)]))), "{modeled:?}");
    assert!(modeled.iter().any(|d| d.property == P::GridTemplateColumns
        && matches!(&d.value, V::Tracks { tracks } if matches!(tracks.as_slice(), [sm::GridTrack::Fraction(f)] if f.fr == 1.0))), "{modeled:?}");
    assert!(
        modeled.iter().any(|d| d.property == P::GridTemplateAreas
            && matches!(&d.value, V::Keyword { value } if value == "none")),
        "{modeled:?}"
    );
    assert!(
        !modeled.iter().any(|d| d.property == P::GridTemplateRows),
        "{modeled:?}"
    );
    assert!(
        !modeled.iter().any(|d| d.property == P::GridColumnMinimum),
        "{modeled:?}"
    );
    let style = expanded_declaration_style(&[
        ("--flow", "dense", false),
        ("grid-auto-flow", "row", false),
        ("grid-auto-flow", "var(--flow)", false),
    ]);
    assert!(
        style
            .iter()
            .any(|d| d.property == P::GridAutoFlow && matches!(d.value, V::Unresolved { .. })),
        "{style:?}"
    );
}

#[test]
fn built_css_multicol_longhands_reach_the_expanded_style() {
    let mut value = serde_json::to_value(expansion_model(0)).expect("model json");
    let declarations = value["builtCssCascade"]["rules"][0]["declarations"]
        .as_array_mut()
        .expect("rule declarations");
    declarations.push(json!({
        "cssProperty": "columns",
        "important": false,
        "longhands": [
            {"cssProperty":"column-width","value":{"kind":"length","value":12,"unit":"px"}},
            {"cssProperty":"column-count","value":{"kind":"number","value":3}}
        ],
        "from": {"syntax":"stylesheet","text":"columns:12px 3","location":location()}
    }));
    declarations.push(json!({
        "cssProperty": "break-inside",
        "important": false,
        "longhands": [{
            "cssProperty":"break-inside",
            "value":{"kind":"keyword","value":"avoid"}
        }],
        "from": {"syntax":"stylesheet","text":"break-inside:avoid","location":location()}
    }));
    let model: sm::SourceModel = serde_json::from_value(value).expect("multicol source model");
    let expanded = crate::expand_model(
        &model,
        &crate::options::ExpandOptions {
            component: "root".into(),
            values: crate::options::InputValues::default(),
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion");
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("element root");
    };
    assert!(
        root.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::ColumnCount
                && matches!(&declaration.value, sm::StyleValue::Number { value } if *value == 3.0)
        }),
        "missing columnCount: {:?}",
        root.style
    );
    assert!(root.style.iter().any(|declaration| {
        declaration.property == sm::StyleProperty::ColumnWidth
            && matches!(&declaration.value, sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if *value == 12.0)
    }), "missing columnWidth: {:?}", root.style);
    assert!(root.style.iter().any(|declaration| {
        declaration.property == sm::StyleProperty::BreakInside
            && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "avoid")
    }), "missing breakInside: {:?}", root.style);
}
