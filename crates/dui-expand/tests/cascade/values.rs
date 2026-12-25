//! Values of single properties that reach the model.

use crate::support::cases::{expand, wrap_case};
use crate::support::model::{class, declaration, element, location, model, model_components};
use crate::support::rules::rule;
use crate::support::values::{assert_keyword, target};
use dui_core::source_model as sm;
use serde_json::json;

#[test]
fn intrinsic_size_keywords_win_as_union_model_size_vocabulary() {
    for keyword in ["max-content", "min-content"] {
        let width_rule = rule(
            "r1",
            "card",
            json!({"compounds":[{"classes":["card"]}]}),
            ([0, 1, 0], None, 1, false),
            "width",
            vec![json!({"cssProperty":"width","value":{"kind":"keyword","value":keyword}})],
            json!(null),
        );
        let target_node = element(
            "target@0",
            "div",
            "card",
            vec![],
            vec![declaration("width", "width")],
        );
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let source = model(root, vec![width_rule], vec![]);
        let expanded = expand(&source, Some(800.0));
        let target = target(&expanded.model);
        let width = target
            .style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::Width)
            .unwrap_or_else(|| panic!("width did not resolve: {target:#?}"));
        assert!(
            matches!(&width.value, sm::StyleValue::Keyword { value } if value == keyword),
            "{keyword} must win as a model keyword: {target:#?}"
        );
        for unmodeled in &target.unmodeled_style {
            assert!(
                !unmodeled.text.contains("width"),
                "{keyword} must not stay unmodeled: {unmodeled:#?}"
            );
        }
    }
}

#[test]
fn align_items_normal_is_the_spec_initial_and_states_no_constraint() {
    let align_rule = rule(
        "r1",
        "card",
        json!({"compounds":[{"classes":["card"]}]}),
        ([0, 1, 0], None, 1, false),
        "align-items",
        vec![json!({"cssProperty":"align-items","value":{"kind":"keyword","value":"normal"}})],
        json!(null),
    );
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("alignItems", "align-items")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![align_rule], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        !target
            .style
            .iter()
            .any(|declaration| declaration.property == sm::StyleProperty::AlignItems),
        "normal is the spec initial and must state no constraint: {target:#?}"
    );
    for unmodeled in &target.unmodeled_style {
        assert!(
            !unmodeled.text.contains("align-items"),
            "normal must not stay unmodeled: {unmodeled:#?}"
        );
    }
    for unresolved in &target.unresolved_style {
        assert!(
            !unresolved.text.contains("align-items"),
            "normal must not stay unresolved: {unresolved:#?}"
        );
    }
}

#[test]
fn subgrid_stays_unresolved_with_the_parent_derived_tracks_reason() {
    let rows_rule = rule(
        "r1",
        "card",
        json!({"compounds":[{"classes":["card"]}]}),
        ([0, 1, 0], None, 1, false),
        "grid-template-rows",
        vec![
            json!({"cssProperty":"grid-template-rows","value":{"kind":"keyword","value":"subgrid"}}),
        ],
        json!(null),
    );
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("gridTemplateRows", "grid-template-rows")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![rows_rule], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let rows = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::GridTemplateRows)
        .unwrap_or_else(|| panic!("grid rows decision missing: {target:#?}"));
    let sm::StyleValue::Unresolved { reason, .. } = &rows.value else {
        panic!("subgrid must stay unresolved: {target:#?}")
    };
    assert!(
        reason.contains("parent grid span") && reason.contains("CSS Grid 2"),
        "the reason must name the missing parent-derived track concept: {reason}"
    );
}

#[test]
fn winning_reverse_flex_directions_from_built_css_are_represented() {
    let base_col_rev = rule(
        "r1",
        ".toolbar",
        json!({"compounds": [class(&["toolbar"])]}),
        ([0, 1, 0], None, 1, false),
        "flex-direction",
        vec![
            json!({"cssProperty": "flex-direction", "value": {"kind": "keyword", "value": "column-reverse"}}),
        ],
        json!(null),
    );
    let mut wide_row = rule(
        "r2",
        ".toolbar",
        json!({"compounds": [class(&["toolbar"])]}),
        ([0, 1, 0], None, 2, false),
        "flex-direction",
        vec![
            json!({"cssProperty": "flex-direction", "value": {"kind": "keyword", "value": "row"}}),
        ],
        json!(null),
    );
    wide_row["when"] =
        json!([{"query": "(width>=640px)", "minWidth": {"value": 640, "unit": "px"}}]);
    let flow_row_rev = rule(
        "r3",
        ".bar",
        json!({"compounds": [class(&["bar"])]}),
        ([0, 1, 0], None, 3, false),
        "flex-flow",
        vec![
            json!({"cssProperty": "flex-direction", "value": {"kind": "keyword", "value": "row-reverse"}}),
            json!({"cssProperty": "flex-wrap", "value": {"kind": "keyword", "value": "wrap"}}),
        ],
        json!(null),
    );
    let toolbar = element("toolbar@0", "div", "toolbar", vec![], vec![]);
    let bar = element("bar@0", "div", "bar", vec![], vec![]);
    let root = element("root@0", "main", "", vec![toolbar, bar], vec![]);
    let source = model_components(
        vec![json!({"id": "root", "name": "root", "location": location(), "root": root})],
        vec![base_col_rev, wide_row, flow_row_rev],
        vec![],
    );

    let narrow = expand(&source, Some(390.0));
    let sm::Node::Element(narrow_root) = &narrow.model.components[0].root else {
        panic!("root");
    };
    let sm::Node::Element(narrow_toolbar) = &narrow_root.children[0] else {
        panic!("toolbar");
    };
    let sm::Node::Element(narrow_bar) = &narrow_root.children[1] else {
        panic!("bar");
    };
    let direction_of = |el: &sm::Element| {
        el.style
            .iter()
            .find(|d| d.property == sm::StyleProperty::Direction)
            .map(|d| d.value.clone())
    };
    assert_eq!(
        direction_of(narrow_toolbar),
        Some(sm::StyleValue::Keyword {
            value: "column-reverse".into()
        })
    );
    assert_eq!(
        direction_of(narrow_bar),
        Some(sm::StyleValue::Keyword {
            value: "row-reverse".into()
        })
    );
    assert!(
        narrow_bar
            .style
            .iter()
            .any(|d| d.property == sm::StyleProperty::Wrap
                && d.value
                    == sm::StyleValue::Keyword {
                        value: "wrap".into()
                    }),
        "flex-flow must also emit wrap: {narrow_bar:#?}"
    );

    let wide = expand(&source, Some(1440.0));
    let sm::Node::Element(wide_root) = &wide.model.components[0].root else {
        panic!("root");
    };
    let sm::Node::Element(wide_toolbar) = &wide_root.children[0] else {
        panic!("toolbar");
    };
    assert_eq!(
        direction_of(wide_toolbar),
        Some(sm::StyleValue::Keyword {
            value: "row".into()
        })
    );
}

#[test]
fn stylesheet_aspect_ratio_is_modeled_not_unmodeled() {
    let sheet =
        dui_css::StylesheetFile::parse("styles/app.css", ".frame { aspect-ratio:16/9; }".into())
            .expect("parse stylesheet");
    let cascade = dui_css::parse_file(&sheet).model;
    let frame = element("frame@0", "div", "frame", vec![], vec![]);
    let root = element("root@0", "main", "", vec![frame], vec![]);
    let mut source = model_components(
        vec![json!({"id": "root", "name": "root", "location": location(), "root": root})],
        vec![],
        vec![],
    );
    source.files.push(sm::SourceFile {
        path: "styles/app.css".into(),
        language: sm::Language::Css,
        sha256: "0".repeat(64),
        imports: vec![],
    });
    source.files.sort_by(|a, b| a.path.cmp(&b.path));
    source.built_css_cascade = Some(cascade);

    let expanded = expand(&source, Some(1440.0));
    let sm::Node::Element(exp_root) = &expanded.model.components[0].root else {
        panic!("root");
    };
    let sm::Node::Element(exp_frame) = &exp_root.children[0] else {
        panic!("frame");
    };
    let ratio = exp_frame
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::AspectRatio)
        .map(|declaration| declaration.value.clone());
    assert!(
        matches!(ratio, Some(sm::StyleValue::Number { value }) if (value - 16.0 / 9.0).abs() < 1e-9),
        "stylesheet aspect-ratio must reach the model: {exp_frame:#?}"
    );
    assert!(
        exp_frame
            .unmodeled_style
            .iter()
            .all(|entry| entry.css_property != "aspect-ratio")
            && exp_frame.unresolved_style.is_empty(),
        "a modeled property must not be recorded as unmodeled: {exp_frame:#?}"
    );
}

#[test]
fn white_space_longhands_compose_into_the_white_space_keyword() {
    const COLLAPSE: &str = "white-space-collapse";
    const MODE: &str = "text-wrap-mode";
    for (rules, expected) in [
        (vec![(COLLAPSE, "preserve")], "pre-wrap"),
        (vec![(COLLAPSE, "preserve"), (MODE, "nowrap")], "pre"),
        (
            vec![
                ("white-space", "nowrap"),
                (COLLAPSE, "preserve-breaks"),
                (MODE, "wrap"),
            ],
            "pre-line",
        ),
        (
            vec![("white-space", "pre"), (COLLAPSE, "initial")],
            "nowrap",
        ),
        (
            vec![(COLLAPSE, "preserve"), ("white-space", "nowrap")],
            "nowrap",
        ),
    ] {
        let rules: Vec<_> = rules
            .into_iter()
            .map(|(name, value)| ("title", name, value, false))
            .collect();
        let expanded = wrap_case(&rules);
        let title = target(&expanded.model);
        assert_keyword(&title, sm::StyleProperty::WhiteSpace, expected);
        assert!(title.unmodeled_style.is_empty(), "{rules:?}");
    }
}

#[test]
fn an_svg_size_that_is_no_size_is_no_declaration() {
    // Chrome 161: a script that does not know its numbers yet writes `width="NaN"`. The
    // attribute has no effect, so the rule applies, or nothing does.
    let width = |attribute: &str, ruled: bool| {
        let class_name = if ruled { "card" } else { "other" };
        let rule = rule(
            "r1",
            "card",
            json!({"compounds":[{"classes":["card"]}]}),
            ([0, 1, 0], None, 1, false),
            "width",
            vec![
                json!({"cssProperty":"width","value":{"kind":"length","value":40.0,"unit":"px"}}),
            ],
            json!(null),
        );
        let mut chart = element("target@0", "svg", class_name, vec![], vec![]);
        chart["props"]["width"] = json!({"kind":"literal","value":attribute});
        let root = element("root@0", "section", "shell", vec![chart], vec![]);
        let expanded = expand(&model(root, vec![rule], vec![]), Some(800.0));
        target(&expanded.model)
            .style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::Width)
            .map(|declaration| serde_json::to_value(&declaration.value).expect("json"))
    };
    let pixels = |value: f64| Some(json!({"kind":"length","value":value,"unit":"px"}));
    for invalid in ["NaN", "undefined", "-1"] {
        assert_eq!(width(invalid, false), None, "{invalid}");
        assert_eq!(width(invalid, true), pixels(40.0), "{invalid}");
    }
    assert_eq!(width("300", false), pixels(300.0));
}
