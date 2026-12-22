use dui_core::source_model as sm;
use dui_expand::{ExpandOptions, InputValues, MediaEnvironment, Viewport, expand_model};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn location() -> Value {
    json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1})
}

fn element(id: &str, tag: &str, class: &str, children: Vec<Value>, style: Vec<Value>) -> Value {
    json!({
        "kind":"element","id":id,"tag":tag,
        "props":{"className":{"kind":"literal","value":class},"data-kind":{"kind":"literal","value":"main"}},
        "style":style,"children":children,"location":location(),
    })
}

fn declaration(property: &str, css_property: &str) -> Value {
    json!({
        "property":property,
        "value":{"kind":"unresolved","text":format!("{css_property}:test"),"reason":"Cannot prove the winning built CSS cascade"},
        "cascade":{"candidateSetId":"c000001","cssProperty":css_property,"proof":"definition-local-incomplete"},
        "from":{"syntax":"stylesheet","text":format!("{css_property}:test"),"location":location()},
    })
}

fn rule(
    id: &str,
    selector: &str,
    ast: Value,
    (specificity, layer, order, important): ([u32; 3], Option<&str>, u32, bool),
    css_property: &str,
    longhands: Vec<Value>,
    value: Value,
) -> Value {
    let mut rule = json!({
        "id":id,"selector":selector,"selectorAst":ast,"specificity":specificity,
        "sourceOrder":order,"important":important,
        "declarations":[{"cssProperty":css_property,"important":important,"longhands":longhands,
            "from":{"syntax":"stylesheet","text":format!("{css_property}:x"),"location":location()}}],
    });
    if let Some(layer) = layer {
        rule["layer"] = json!(layer);
    }
    if longhands.is_empty() {
        rule["declarations"][0]["longhands"] = json!([{"cssProperty":css_property,"value":value}]);
    }
    if css_property.starts_with("--") {
        let raw = rule["declarations"][0]["longhands"][0]["value"].clone();
        rule["declarations"][0]["from"]["text"] =
            json!(format!("{css_property}:{}", custom_value_raw_text(&raw)));
    }
    rule
}

fn width_rule(id: &str, ast: Value, order: u32, width: f64) -> Value {
    rule(
        id,
        "test",
        ast,
        ([0, 1, 0], None, order, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":width,"unit":"px"}})],
        json!(null),
    )
}

fn model(root: Value, rules: Vec<Value>, layers: Vec<Value>) -> sm::SourceModel {
    model_with_keyframes(root, rules, layers, vec![])
}

fn model_with_keyframes(
    root: Value,
    rules: Vec<Value>,
    layers: Vec<Value>,
    keyframes: Vec<Value>,
) -> sm::SourceModel {
    model_components_with_keyframes(
        vec![json!({"id":"root","name":"root","location":location(),"root":root})],
        rules,
        layers,
        keyframes,
    )
}

fn model_components(
    components: Vec<Value>,
    rules: Vec<Value>,
    layers: Vec<Value>,
) -> sm::SourceModel {
    model_components_with_keyframes(components, rules, layers, vec![])
}

fn model_components_with_keyframes(
    components: Vec<Value>,
    rules: Vec<Value>,
    layers: Vec<Value>,
    keyframes: Vec<Value>,
) -> sm::SourceModel {
    let rule_ids: Vec<Value> = rules.iter().map(|rule| rule["id"].clone()).collect();
    let match_limits: Vec<String> = rules
        .iter()
        .flat_map(|rule| {
            rule.get("matchLimits")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter_map(|value| value.as_str().map(str::to_owned))
                .collect::<Vec<_>>()
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    serde_json::from_value(json!({
        "schemaVersion":1,"extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "components":components,
        "builtCssCascade":{"version":1,"layers":layers,"rules":rules,"keyframes":keyframes,
            "candidateSets":[{"id":"c000001","ruleIds":rule_ids}],
            "matchLimits":match_limits,},
    }))
    .expect("test model")
}

fn class(classes: &[&str]) -> Value {
    json!({"classes":classes})
}

fn expand_with_execution(
    source: &sm::SourceModel,
    width: Option<f64>,
    settled_execution: bool,
) -> dui_expand::ExpandedModel {
    expand_with_media(
        source,
        width,
        settled_execution,
        MediaEnvironment::default(),
    )
}

fn expand_with_media(
    source: &sm::SourceModel,
    width: Option<f64>,
    settled_execution: bool,
    media: MediaEnvironment,
) -> dui_expand::ExpandedModel {
    expand_model(
        source,
        &ExpandOptions {
            component: "root".into(),
            values: InputValues::default(),
            viewport: width.map(|width| Viewport {
                width,
                height: Some(844.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media,
            }),
            root_font_size: None,
            settled_execution,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion")
}

fn expand(source: &sm::SourceModel, width: Option<f64>) -> dui_expand::ExpandedModel {
    expand_with_execution(source, width, false)
}

fn expand_with_container_sizes(
    source: &sm::SourceModel,
    width: Option<f64>,
    proven_container_inline_sizes: BTreeMap<String, f64>,
) -> dui_expand::ExpandedModel {
    expand_model(
        source,
        &ExpandOptions {
            component: "root".into(),
            values: InputValues::default(),
            viewport: width.map(|width| Viewport {
                width,
                height: Some(844.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media: MediaEnvironment::default(),
            }),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes,
        },
    )
    .expect("expansion")
}

fn target(model: &sm::SourceModel) -> sm::Element {
    let sm::Node::Element(root) = &model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(target) = &root.children[0] else {
        panic!("target")
    };
    target.clone()
}

fn case(ast: Value) -> (dui_expand::ExpandedModel, sm::Element) {
    let target_decl = declaration("width", "width");
    let target_node = element(
        "target@0",
        "div",
        "card w-[700px]",
        vec![],
        vec![target_decl],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![width_rule("r1", ast, 1, 42.0)], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    (expanded, target)
}

fn width(target: &sm::Element) -> Option<&sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Width)
        .map(|declaration| &declaration.value)
}

fn opacity(target: &sm::Element) -> Option<&sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Opacity)
        .map(|declaration| &declaration.value)
}

fn transform(target: &sm::Element) -> Option<&sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Transform)
        .map(|declaration| &declaration.value)
}

fn keyframes(name: &str, properties: &[&str]) -> Value {
    json!({
        "name":name,
        "sourceOrder":1,
        "properties":properties,
        "location":location(),
    })
}

fn grid_rule(id: &str, order: u32, css_property: &str, raw: &str) -> Value {
    let source = sm::StyleSource {
        syntax: sm::StyleSyntax::Stylesheet,
        text: format!("{css_property}: {raw};"),
        location: serde_json::from_value(location()).expect("location"),
    };
    let declaration = dui_css::expand_declaration(css_property, raw, false, source);
    let longhands = declaration
        .longhands
        .iter()
        .map(serde_json::to_value)
        .collect::<Result<Vec<_>, _>>()
        .expect("longhands");
    rule(
        id,
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, order, false),
        css_property,
        longhands,
        json!(null),
    )
}

fn grid_target(css_property: &str, raw: &str) -> sm::Element {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![grid_rule("r1", 1, css_property, raw)], vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    target(&expanded.model)
}

fn grid_style_value(target: &sm::Element, property: sm::StyleProperty) -> Option<&sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == property)
        .map(|declaration| &declaration.value)
}

fn number(value: Option<&sm::StyleValue>) -> Option<f64> {
    match value {
        Some(sm::StyleValue::Number { value }) => Some(*value),
        _ => None,
    }
}

fn grid_span(value: Option<&sm::StyleValue>) -> Option<f64> {
    value.and_then(dui_css::value::numeric_grid_span)
}

fn keyword_auto(value: Option<&sm::StyleValue>) -> bool {
    matches!(
        value,
        Some(sm::StyleValue::Keyword { value }) if value == "auto"
    )
}

#[test]
fn grid_column_and_row_shorthand_spans_reach_the_expanded_model() {
    let both = grid_target("grid-column", "span 2 / span 2");
    assert_eq!(
        number(grid_style_value(&both, sm::StyleProperty::GridColumnSpan)),
        Some(2.0)
    );
    assert_eq!(
        grid_span(grid_style_value(&both, sm::StyleProperty::GridColumnStart)),
        Some(2.0)
    );
    assert_eq!(
        grid_span(grid_style_value(&both, sm::StyleProperty::GridColumnEnd)),
        Some(2.0)
    );

    let row = grid_target("grid-row", "span 3");
    assert_eq!(
        number(grid_style_value(&row, sm::StyleProperty::GridRowSpan)),
        Some(3.0)
    );
    assert_eq!(
        grid_span(grid_style_value(&row, sm::StyleProperty::GridRowStart)),
        Some(3.0)
    );
    assert!(keyword_auto(grid_style_value(
        &row,
        sm::StyleProperty::GridRowEnd
    )));

    let lines = grid_target("grid-column", "1 / -1");
    assert_eq!(
        number(grid_style_value(&lines, sm::StyleProperty::GridColumnStart)),
        Some(1.0)
    );
    assert_eq!(
        number(grid_style_value(&lines, sm::StyleProperty::GridColumnEnd)),
        Some(-1.0)
    );
    assert!(grid_style_value(&lines, sm::StyleProperty::GridColumnSpan).is_none());

    let end_span = grid_target("grid-column", "2 / span 3");
    assert_eq!(
        number(grid_style_value(
            &end_span,
            sm::StyleProperty::GridColumnStart
        )),
        Some(2.0)
    );
    assert_eq!(
        grid_span(grid_style_value(
            &end_span,
            sm::StyleProperty::GridColumnEnd
        )),
        Some(3.0)
    );
    assert_eq!(
        number(grid_style_value(
            &end_span,
            sm::StyleProperty::GridColumnSpan
        )),
        Some(3.0)
    );

    let start_span = grid_target("grid-column", "span 2 / 4");
    assert_eq!(
        grid_span(grid_style_value(
            &start_span,
            sm::StyleProperty::GridColumnStart
        )),
        Some(2.0)
    );
    assert_eq!(
        number(grid_style_value(
            &start_span,
            sm::StyleProperty::GridColumnEnd
        )),
        Some(4.0)
    );
    assert_eq!(
        number(grid_style_value(
            &start_span,
            sm::StyleProperty::GridColumnSpan
        )),
        Some(2.0)
    );
}

fn style_declaration(
    target: &sm::Element,
    property: sm::StyleProperty,
) -> Option<&sm::StyleDeclaration> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == property)
}

fn px_length(declaration: Option<&sm::StyleDeclaration>) -> Option<f64> {
    match declaration.map(|declaration| &declaration.value) {
        Some(sm::StyleValue::Length { value, unit }) if *unit == sm::LengthUnit::Px => Some(*value),
        _ => None,
    }
}

#[test]
fn environment_variables_resolve_in_expanded_lengths() {
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![
            declaration("paddingStart", "padding-inline-start"),
            declaration("paddingEnd", "padding-inline-end"),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        vec![grid_rule(
            "r1",
            1,
            "padding",
            "env(safe-area-inset-top, 8px)",
        )],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    for property in [
        sm::StyleProperty::PaddingTop,
        sm::StyleProperty::PaddingBottom,
        sm::StyleProperty::PaddingStart,
        sm::StyleProperty::PaddingEnd,
    ] {
        let declaration = style_declaration(&target, property);
        assert_eq!(px_length(declaration), Some(0.0), "{target:#?}");
        assert_eq!(
            declaration.and_then(|declaration| declaration.provenance),
            Some(sm::StyleDeclarationProvenance::Environment),
            "{target:#?}"
        );
    }

    let logical = grid_target("padding-inline-start", "env(safe-area-inset-left, 8px)");
    assert_eq!(
        px_length(style_declaration(&logical, sm::StyleProperty::PaddingStart)),
        Some(0.0),
        "{logical:#?}"
    );

    let fallback = grid_target("padding-top", "env(project-safe-pad, 8px)");
    assert_eq!(
        px_length(style_declaration(&fallback, sm::StyleProperty::PaddingTop)),
        Some(8.0),
        "{fallback:#?}"
    );

    let calc = grid_target("padding-top", "calc(8px + env(safe-area-inset-top))");
    assert_eq!(
        px_length(style_declaration(&calc, sm::StyleProperty::PaddingTop)),
        Some(8.0),
        "{calc:#?}"
    );

    let invalid = grid_target("padding-top", "env(project-safe-pad)");
    let invalid_declaration = style_declaration(&invalid, sm::StyleProperty::PaddingTop);
    assert!(
        matches!(
            invalid_declaration.map(|declaration| &declaration.value),
            Some(sm::StyleValue::Unresolved { .. })
        ),
        "{invalid:#?}"
    );
    assert_eq!(
        invalid_declaration.and_then(|declaration| declaration.provenance),
        None
    );
}

#[test]
fn environment_variables_resolve_through_var_fallbacks_and_values() {
    let (_, fallback_target) = custom_width_case(vec![var_width_rule(
        "r1",
        1,
        "var(--missing, env(safe-area-inset-top, 8px))",
    )]);
    assert!(
        matches!(width(&fallback_target), Some(sm::StyleValue::Length { value, .. }) if *value == 0.0),
        "{fallback_target:#?}"
    );

    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--pad",
        json!({"kind":"unresolved","text":"calc(8px + env(safe-area-inset-top))","reason":"CSS custom property depends on the element cascade environment"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--pad)");
    let (_, target) = custom_width_case(vec![custom, width_rule]);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 8.0),
        "{target:#?}"
    );
}

#[test]
fn grid_area_spans_reach_row_and_column_model_properties() {
    let target = grid_target("grid-area", "span 2 / 1 / 2 / span 3");
    assert_eq!(
        number(grid_style_value(&target, sm::StyleProperty::GridRowSpan)),
        Some(2.0)
    );
    assert_eq!(
        number(grid_style_value(&target, sm::StyleProperty::GridColumnSpan)),
        Some(3.0)
    );
}

#[test]
fn named_grid_lines_expand_to_typed_grid_lines_after_shorthand_expansion() {
    let target = grid_target("grid-column", "main / span 2");
    assert_eq!(
        grid_style_value(&target, sm::StyleProperty::GridColumnStart),
        Some(&sm::StyleValue::GridLine {
            name: "main".into(),
            index: None,
            span: false,
        })
    );
    assert_eq!(
        number(grid_style_value(&target, sm::StyleProperty::GridColumnSpan)),
        Some(2.0)
    );

    let plain_named_end = grid_target("grid-column", "2 / main");
    assert_eq!(
        grid_style_value(&plain_named_end, sm::StyleProperty::GridColumnEnd),
        Some(&sm::StyleValue::GridLine {
            name: "main".into(),
            index: None,
            span: false,
        })
    );
    assert!(grid_style_value(&plain_named_end, sm::StyleProperty::GridColumnSpan).is_none());
}

#[test]
fn cached_ancestor_contexts_follow_sibling_branches_and_changed_selectors() {
    for combinator in ["child", "descendant"] {
        let rules = vec![
            width_rule("default", json!({"compounds":[class(&["card"])]}), 1, 40.0),
            width_rule(
                "nested",
                json!({"compounds":[class(&["wide"]),class(&["card"])],"combinators":[combinator]}),
                2,
                80.0,
            ),
        ];
        for first_wide in [true, false, false, true] {
            let branches = [first_wide, !first_wide]
                .into_iter()
                .enumerate()
                .map(|(i, wide)| {
                    let cards = (0..2)
                        .map(|j| element(&format!("card-{i}-{j}"), "div", "card", vec![], vec![]))
                        .collect();
                    element(
                        &format!("group-{i}"),
                        "section",
                        if wide { "wide" } else { "narrow" },
                        cards,
                        vec![],
                    )
                })
                .collect();
            let source = model(
                element("root@0", "main", "shell", branches, vec![]),
                rules.clone(),
                vec![],
            );
            let result = expand(&source, Some(800.0));
            let sm::Node::Element(root) = &result.model.components[0].root else {
                panic!("root")
            };
            assert_eq!(root.children.len(), 2);
            for (index, branch) in root.children.iter().enumerate() {
                let sm::Node::Element(group) = branch else {
                    panic!("group")
                };
                assert_eq!(group.children.len(), 2);
                let wide = first_wide == (index == 0);
                for node in &group.children {
                    let sm::Node::Element(card) = node else {
                        panic!("card")
                    };
                    if !wide && combinator == "descendant" {
                        // The component can still be mounted below an unknown .wide.
                        assert!(
                            matches!(width(card), Some(sm::StyleValue::Unresolved { .. })),
                            "{card:#?}"
                        );
                    } else {
                        let expected = if wide { 80.0 } else { 40.0 };
                        assert!(
                            matches!(width(card), Some(sm::StyleValue::Length {value, ..}) if *value == expected),
                            "{card:#?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn descendant_child_attribute_escaped_and_logical_selectors_match() {
    for ast in [
        json!({"compounds":[class(&["shell"]),class(&["card"])],"combinators":["descendant"]}),
        json!({"compounds":[class(&["shell"]),class(&["card"])],"combinators":["child"]}),
        json!({"compounds":[{"classes":["card"],"attributes":[{"name":"data-kind","operator":"equals","value":"main"}]}]}),
        json!({"compounds":[class(&["w-[700px]"])]}),
        json!({"compounds":[{"pseudoClasses":[{"name":"is","selectors":[{"compounds":[class(&["card"])]}]}]}]}),
        json!({"compounds":[{"pseudoClasses":[{"name":"where","selectors":[{"compounds":[class(&["shell"])]}]}]},class(&["card"])],"combinators":["descendant"]}),
        json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"not","selectors":[{"compounds":[class(&["other"])]}]}]}]}),
    ] {
        let (_, target) = case(ast);
        assert!(
            matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
            "{target:#?}"
        );
    }
}

#[test]
fn viewport_conditional_stylesheet_declarations_are_redecided_at_the_expansion_width() {
    let conditional = json!({"maxWidth":{"value":600,"unit":"px"}});
    let target_decl = json!({
        "property":"width",
        "value":{"kind":"length","value":21,"unit":"px"},
        "when":conditional,
        "from":{"syntax":"stylesheet","text":"width:21px","location":location()},
    });
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut media_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    media_rule["when"] = json!([{"query":"(width<=600px)","maxWidth":{"value":600,"unit":"px"}}]);

    let wide_source = model(root.clone(), vec![media_rule.clone()], vec![]);
    let wide = expand(&wide_source, Some(800.0));
    assert!(width(&target(&wide.model)).is_none());

    let narrow_source = model(root, vec![media_rule], vec![]);
    let narrow = expand(&narrow_source, Some(500.0));
    let narrow_target = target(&narrow.model);
    assert!(
        matches!(width(&narrow_target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0)
    );
    assert!(
        narrow_target
            .style
            .iter()
            .all(|declaration| declaration.when.is_none())
    );
}

#[test]
fn absence_removes_the_declaration_and_is_deterministic() {
    let ast = json!({"compounds":[class(&["other"])]});
    let (expanded, target) = case(ast);
    assert!(width(&target).is_none());
    assert_eq!(expanded.report.built_css_cascade.decided_absent, 1);
    let repeat_ast = json!({"compounds":[class(&["other"])]});
    let (_, repeat_target) = case(repeat_ast.clone());
    let (_, second_target) = case(repeat_ast);
    assert_eq!(
        serde_json::to_value(&repeat_target).expect("serialize"),
        serde_json::to_value(&second_target).expect("serialize")
    );
}

#[test]
fn closed_dynamic_class_expressions_add_matching_missing_declarations() {
    let tones = json!({"kind":"object","properties":{
        "calm":{"kind":"literal","value":"tone-calm"},
        "alert":{"kind":"literal","value":"tone-alert"},
    }});
    let class_name = json!({"kind":"array","items":[
        {"kind":"literal","value":"card"},
        {"kind":"index","object":tones,"key":{"kind":"literal","value":"alert"}},
        {"kind":"binary","operator":"&&","left":{"kind":"literal","value":false},"right":{"kind":"literal","value":"tone-pulse"}},
    ]});
    let mut target_node = element("target@0", "div", "", vec![], vec![]);
    target_node["props"]["className"] = class_name;
    target_node["location"] = json!({"file":"src/test.tsx","line":2,"column":1,"start":2,"end":3});
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let color_rule = rule(
        "r1",
        ".tone-alert",
        json!({"compounds":[class(&["tone-alert"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#123456"}})],
        json!(null),
    );
    let width_rule_value = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 42.0);
    let source = model(root, vec![color_rule, width_rule_value], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let color = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Color)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(color, Some(sm::StyleValue::Color { value, .. }) if value == "#123456"),
        "the selected finite lookup class must add its proven color: {target:#?}"
    );
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "the closed class list must add the matching width winner: {target:#?}"
    );
    assert!(
        !target.style.iter().any(|declaration| matches!(&declaration.value, sm::StyleValue::Unresolved { text, .. } if text.contains("tone-pulse"))),
        "the proven-false && input must not contribute a class: {target:#?}"
    );
}

#[test]
fn closed_static_classes_add_every_matching_shorthand_longhand() {
    let target_node = element("target@0", "svg", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let overflow = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "overflow",
        vec![
            json!({"cssProperty":"overflow-x","value":{"kind":"keyword","value":"visible"}}),
            json!({"cssProperty":"overflow-y","value":{"kind":"keyword","value":"visible"}}),
        ],
        json!(null),
    );
    let expanded = expand(&model(root, vec![overflow], vec![]), Some(800.0));
    let target = target(&expanded.model);
    for property in [sm::StyleProperty::OverflowX, sm::StyleProperty::OverflowY] {
        assert!(
            target.style.iter().any(|declaration| {
                declaration.property == property
                    && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "visible")
            }),
            "{property:?}: {target:#?}"
        );
    }
}

#[test]
fn cascade_completion_applies_type_rules_without_a_local_declaration() {
    let target_node = element("target@0", "svg", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let display = rule(
        "r1",
        "svg",
        json!({"compounds":[{"tag":"svg"}]}),
        ([0, 0, 1], None, 1, false),
        "display",
        vec![json!({"cssProperty":"display","value":{"kind":"keyword","value":"block"}})],
        json!(null),
    );
    let expanded = expand(&model(root, vec![display], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        target.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Display
                && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "block")
        }),
        "the per-instance cascade must not depend on extraction attaching a local row: {target:#?}"
    );
}

#[test]
fn cascade_completion_projects_grid_tracks_without_a_local_declaration() {
    let target_node = element("target@0", "div", "grid-2", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let grid = rule(
        "r1",
        ".grid-2",
        json!({"compounds":[class(&["grid-2"])]}),
        ([0, 1, 0], None, 1, false),
        "grid-template-columns",
        vec![
            json!({"cssProperty":"grid-template-columns","value":{"kind":"length","unit":"px","value":300.0}}),
        ],
        json!(null),
    );
    let expanded = expand(&model(root, vec![grid], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        target.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::GridColumnMinimum
                && matches!(&declaration.value, sm::StyleValue::Length { value, .. } if *value == 300.0)
        }),
        "grid track evidence must be completed from the shared cascade: {target:#?}"
    );
}

#[test]
fn cascade_completion_keeps_an_unproven_winner_unresolved() {
    let mut target_node = element("target@0", "div", "card", vec![], vec![]);
    target_node["classEvidence"] = json!({
        "closed":true,
        "classes":[{"name":"card","presence":"maybe","sources":[]}],
    });
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let expanded = expand(&model(root, vec![width_rule], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Unresolved { .. })),
        "an unproven completion winner must stay visible as unresolved, not disappear: {target:#?}"
    );
    assert!(
        expanded
            .report
            .built_css_cascade
            .rows
            .iter()
            .any(|row| row.property == sm::StyleProperty::Width && row.outcome == "unresolved"),
        "{:#?}",
        expanded.report.built_css_cascade.rows
    );
}

#[test]
fn cascade_completion_writes_an_unrepresentable_non_inherited_winner_as_unresolved() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut width_rule = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "width",
        // `stretch` is a valid CSS Sizing 4 width keyword the union model does
        // not represent, so it exercises the unrepresentable-winner path.
        vec![json!({"cssProperty":"width","value":{"kind":"keyword","value":"stretch"}})],
        json!(null),
    );
    width_rule["declarations"][0]["from"]["text"] = json!("width:stretch;");
    let expanded = expand(&model(root, vec![width_rule], vec![]), Some(800.0));
    let target = target(&expanded.model);
    let Some(sm::StyleValue::Unresolved { text, reason, .. }) = width(&target) else {
        panic!(
            "the unrepresentable width winner must remain as an unresolved declaration: {target:#?}"
        )
    };
    assert_eq!(text.as_str(), "width:stretch;");
    assert_eq!(
        reason.as_str(),
        "the winning built-CSS intrinsic sizing keyword `stretch` for `width` is outside the union model vocabulary of `width`"
    );
    assert!(
        expanded
            .report
            .built_css_cascade
            .rows
            .iter()
            .any(|row| row.property == sm::StyleProperty::Width && row.outcome == "unresolved"),
        "{:#?}",
        expanded.report.built_css_cascade.rows
    );
}

#[test]
fn proven_inherited_typography_is_materialized_on_children() {
    let child = element("target@0", "span", "child", vec![], vec![]);
    let mut middle = element("middle@0", "div", "middle", vec![child], vec![]);
    middle["style"] = json!([direct_declaration(
        "fontSize",
        json!({"kind":"length","value":20.0,"unit":"px"}),
        "font-size:20px;",
    )]);
    let root = element("root@0", "section", "shell", vec![middle], vec![]);
    let dummy = width_rule("r1", json!({"compounds":[class(&["unused"])]}), 1, 1.0);
    let expanded = expand(&model(root, vec![dummy], vec![]), Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(middle) = &root.children[0] else {
        panic!("middle")
    };
    let sm::Node::Element(child) = &middle.children[0] else {
        panic!("child")
    };
    assert!(
        child.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::FontSize
                && matches!(&declaration.value, sm::StyleValue::Length { value, .. } if *value == 20.0)
        }),
        "the child must receive the parent's proven computed font size: {child:#?}"
    );
}

fn nested_target(model: &sm::SourceModel, path: &[usize]) -> sm::Element {
    let mut node = &model.components[0].root;
    for index in path {
        node = node.children()[*index];
    }
    let sm::Node::Element(element) = node else {
        panic!("target element")
    };
    element.clone()
}

fn svg_font_size_case(font_size: &str, rules: Vec<Value>) -> sm::Element {
    let mut group = element("group@0", "g", "tick", vec![], vec![]);
    group["props"]["fontSize"] = json!({"kind":"literal","value":font_size});
    let image = element("image@0", "svg", "chart", vec![group], vec![]);
    let mut root = element("root@0", "section", "shell", vec![image], vec![]);
    root["style"] = json!([direct_declaration(
        "fontSize",
        json!({"kind":"length","value":0.75,"unit":"rem"}),
        "font-size:0.75rem;",
    )]);
    let mut all_rules = vec![width_rule(
        "r-unused",
        json!({"compounds":[class(&["unused"])]}),
        1,
        42.0,
    )];
    all_rules.extend(rules);
    let expanded = expand(&model(root, all_rules, vec![]), Some(800.0));
    nested_target(&expanded.model, &[0, 0])
}

fn font_size(element: &sm::Element) -> Option<&sm::StyleValue> {
    element
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FontSize)
        .map(|declaration| &declaration.value)
}

#[test]
fn svg_presentation_attribute_beats_inherited_font_size() {
    let group = svg_font_size_case("10", vec![]);
    assert!(
        matches!(font_size(&group), Some(sm::StyleValue::Length { value, unit }) if *value == 10.0 && *unit == sm::LengthUnit::Px),
        "the presentation attribute must become a 10px author declaration rather than inherit 0.75rem: {group:#?}"
    );
}

#[test]
fn author_font_size_rule_beats_svg_presentation_attribute() {
    let author = rule(
        "r1",
        "g",
        json!({"compounds":[{"tag":"g"}]}),
        ([0, 0, 1], None, 1, false),
        "font-size",
        vec![json!({"cssProperty":"font-size","value":{"kind":"length","value":12.0,"unit":"px"}})],
        json!(null),
    );
    let group = svg_font_size_case("10", vec![author]);
    assert!(
        matches!(font_size(&group), Some(sm::StyleValue::Length { value, unit }) if *value == 12.0 && *unit == sm::LengthUnit::Px),
        "any author-origin rule must beat the lower precedence presentation attribute: {group:#?}"
    );
}

#[test]
fn untypable_svg_presentation_attribute_is_unresolved_not_inherited() {
    let group = svg_font_size_case("bogus", vec![]);
    assert!(
        matches!(font_size(&group), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "Cannot type SVG presentation attribute value"),
        "the invalid attribute must block inheritance with an unresolved winner: {group:#?}"
    );
}

#[test]
fn match_limits_make_otherwise_matching_rules_uncertain() {
    let ast = json!({"compounds":[class(&["card"])]});
    let mut candidate = width_rule("r1", ast, 1, 42.0);
    candidate["matchLimits"] = json!([":has()"]);
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![candidate], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(matches!(
        width(&target),
        Some(sm::StyleValue::Unresolved { .. })
    ));
    assert_eq!(expanded.report.built_css_cascade.still_unresolved, 1);
}

#[test]
fn media_width_negation_and_colour_scheme_are_evaluated() {
    let mut media_rule = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 20.0);
    media_rule["specificity"] = json!([0, 2, 0]);
    media_rule["when"] = json!([{"query":"not all and (width>=40rem)","unsupported":["media-logic:not all and (width>=40rem)"]}]);
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(
        root,
        vec![
            width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0),
            media_rule,
        ],
        vec![],
    );
    let narrow = expand(&source, Some(390.0));
    assert!(
        matches!(width(&target(&narrow.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 20.0)
    );
    let wide = expand(&source, Some(800.0));
    assert!(
        matches!(width(&target(&wide.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0)
    );
}

#[test]
fn legacy_min_width_negation_is_width_evidence() {
    let mut media_rule = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 20.0);
    media_rule["specificity"] = json!([0, 2, 0]);
    media_rule["when"] = json!([{"query":"not (min-width: 40rem)","unsupported":["media-logic:not (min-width: 40rem)"]}]);
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(
        root,
        vec![
            width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0),
            media_rule,
        ],
        vec![],
    );
    let narrow = expand(&source, Some(390.0));
    assert!(
        matches!(width(&target(&narrow.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 20.0),
        "the negated legacy minimum must apply below its width: {:#?}",
        width(&target(&narrow.model))
    );
    let wide = expand(&source, Some(800.0));
    assert!(
        matches!(width(&target(&wide.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "the negated legacy minimum must not apply above its width: {:#?}",
        width(&target(&wide.model))
    );
}

#[test]
fn important_layer_order_is_reversed_and_shorthand_resets_participate() {
    let layers = vec![
        json!({"name":"base","order":0}),
        json!({"name":"utilities","order":1}),
    ];
    let ast = json!({"compounds":[class(&["card"])]});
    let value = |width: f64| {
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":width,"unit":"px"}})]
    };
    let rules = vec![
        rule(
            "a-base-normal",
            "x",
            ast.clone(),
            ([0, 1, 0], Some("base"), 1, false),
            "width",
            value(1.0),
            json!(null),
        ),
        rule(
            "b-utility-normal",
            "x",
            ast.clone(),
            ([0, 1, 0], Some("utilities"), 2, false),
            "width",
            value(2.0),
            json!(null),
        ),
        rule(
            "c-base-important",
            "x",
            ast.clone(),
            ([0, 1, 0], Some("base"), 3, true),
            "width",
            value(3.0),
            json!(null),
        ),
        rule(
            "d-utility-important",
            "x",
            ast.clone(),
            ([0, 1, 0], Some("utilities"), 4, true),
            "width",
            value(4.0),
            json!(null),
        ),
    ];
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, rules, layers);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 3.0),
        "important layered order must reverse"
    );

    let reset = json!({"cssProperty":"border","important":false,"longhands":[{"cssProperty":"border-top-width","value":{"kind":"length","value":1,"unit":"px"}}],
        "omittedLonghandResets":[
            {"cssProperty":"border-top-style","value":{"kind":"keyword","value":"none"}},
            {"cssProperty":"border-right-style","value":{"kind":"keyword","value":"none"}},
            {"cssProperty":"border-bottom-style","value":{"kind":"keyword","value":"none"}},
            {"cssProperty":"border-left-style","value":{"kind":"keyword","value":"none"}}],
        "from":{"syntax":"stylesheet","text":"border:1px","location":location()}});
    let mut reset_rule = width_rule("reset", json!({"compounds":[class(&["card"])]}), 1, 0.0);
    reset_rule["declarations"] = json!([reset]);
    let target_decl = declaration("borderStyle", "border-style");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![reset_rule], vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(target.style.iter().any(|declaration| {
        declaration.property == sm::StyleProperty::BorderStyle
            && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "none")
    }));
}

#[test]
fn document_root_dark_class_and_colour_scheme_media_participate() {
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut dark_rule = width_rule(
        "r1",
        json!({"compounds":[class(&["dark"]),class(&["card"])],"combinators":["descendant"]}),
        1,
        44.0,
    );
    dark_rule["when"] = json!([{"query":"(prefers-color-scheme: dark)","colorScheme":"dark"}]);
    let mut source = model(root, vec![dark_rule], vec![]);
    source.document_style = serde_json::from_value(json!({
        "root":{"style":[{
            "property":"colorScheme","value":{"kind":"keyword","value":"dark"},
            "from":{"syntax":"stylesheet","text":"color-scheme:dark","location":location()}
        }]}
    }))
    .expect("document style");
    let expanded = expand(&source, Some(800.0));
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 44.0),
        "proven document dark evidence must complete the html ancestor and media condition"
    );
    let selected = expand_with_media(
        &source,
        Some(800.0),
        false,
        MediaEnvironment {
            prefers_color_scheme: Some(sm::ColorScheme::Light),
            ..MediaEnvironment::default()
        },
    );
    assert!(width(&target(&selected.model)).is_none());
    assert_eq!(
        selected
            .model
            .document_style
            .as_ref()
            .and_then(|doc| doc.color_scheme),
        Some(sm::ColorScheme::Dark)
    );
}

#[test]
fn document_scheme_class_resolves_inherited_custom_properties() {
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let custom = |id: &str, ast: Value, layer: Option<&str>, order: u32, color: f64| {
        rule(
            id,
            "test",
            ast,
            ([0, 1, 0], layer, order, false),
            "--x",
            vec![json!({"cssProperty":"--x","value":{"kind":"length","value":color,"unit":"px"}})],
            json!(null),
        )
    };
    let rules = vec![
        custom(
            "r1",
            json!({"compounds":[{"pseudoClasses":[{"name":"root","element":false}]}]}),
            Some("theme"),
            1,
            12.0,
        ),
        custom("r2", json!({"compounds":[class(&["dark"])]}), None, 2, 12.0),
        custom("r3", json!({"compounds":[class(&["light"])]}), None, 3, 6.0),
        var_width_rule("r4", 4, "var(--x)"),
    ];
    let mut source = model(root, rules, vec![json!({"name":"theme","order":0})]);
    source.document_style = serde_json::from_value(json!({
        "root":{"style":[{
            "property":"colorScheme","value":{"kind":"keyword","value":"dark"},
            "from":{"syntax":"stylesheet","text":"color-scheme:dark","location":location()}
        }]}
    }))
    .expect("document style");
    let mut body_node = element("body@0", "body", "", vec![], vec![]);
    body_node["location"] = json!({"file":"src/test.tsx","line":3,"column":1,"start":20,"end":30});
    let mut html_node = element("html@0", "html", "", vec![body_node], vec![]);
    html_node["location"] = json!({"file":"src/test.tsx","line":2,"column":1,"start":10,"end":40});
    let document: sm::Component = serde_json::from_value(json!({
        "id":"document","name":"document","location":location(),
        "root":html_node,
    }))
    .expect("document component");
    source.components.push(document);
    let expanded = expand(&source, Some(800.0));
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 12.0),
        "document scheme evidence must complete the inherited custom-property environment: {:#?}",
        target(&expanded.model)
    );
}

#[test]
fn opaque_background_shorthand_still_resets_background_color() {
    let target_decl = declaration("background", "background-color");
    let target_node = element("target@0", "button", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut background_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 0.0);
    background_rule["declarations"] = json!([{
        "cssProperty":"background","important":false,
        "longhands":[{"cssProperty":"background","value":{"kind":"unresolved","text":"0 0","reason":"Cannot decompose CSS shorthand locally"}}],
        "omittedLonghandResets":[],
        "from":{"syntax":"stylesheet","text":"background:0 0","location":location()}
    }]);
    let expanded = expand(&model(root, vec![background_rule], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(target.style.iter().any(|declaration| {
        declaration.property == sm::StyleProperty::Background
            && matches!(&declaration.value, sm::StyleValue::Unresolved { reason, .. } if reason == "Cannot decompose CSS shorthand locally")
    }));
}

fn class_case(class_expr: Value, ast: Value) -> (dui_expand::ExpandedModel, sm::Element) {
    let target_decl = declaration("width", "width");
    let mut target_node = element("target@0", "div", "", vec![], vec![target_decl]);
    target_node["props"]["className"] = class_expr;
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![width_rule("r1", ast, 1, 42.0)], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    (expanded, target)
}

#[test]
fn finite_conditionals_concatenation_and_join_keep_tri_state_classes() {
    let conditional = json!({
        "kind":"conditional",
        "condition":{"kind":"slot","slot":"root.flag","path":[]},
        "consequent":{"kind":"literal","value":"card active"},
        "alternate":{"kind":"literal","value":"card"},
    });
    let (expanded, target) = class_case(conditional, json!({"compounds":[class(&["other"])]}));
    assert!(
        width(&target).is_none(),
        "a class in neither finite arm is proven absent"
    );
    assert_eq!(expanded.report.built_css_cascade.decided_absent, 1);
    let evidence = target.class_evidence.expect("class evidence");
    assert!(evidence.closed);
    let presence = |name: &str| {
        evidence
            .classes
            .iter()
            .find(|fact| fact.name == name)
            .map(|fact| fact.presence)
    };
    assert_eq!(presence("card"), Some(sm::ElementClassPresence::Present));
    assert_eq!(presence("active"), Some(sm::ElementClassPresence::Maybe));

    let concatenation = json!({
        "kind":"binary","operator":"+",
        "left":{"kind":"literal","value":"card"},
        "right":{"kind":"conditional","condition":{"kind":"literal","value":true},"consequent":{"kind":"literal","value":" active"},"alternate":{"kind":"literal","value":""}},
    });
    let (_, target) = class_case(concatenation, json!({"compounds":[class(&["active"])]}));
    assert!(matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0));

    let join = json!({
        "kind":"opaque","text":"[\"card\", flag && \"active\"].join(\" \")",
        "reads":[{"kind":"slot","slot":"root.flag","path":[]}]
    });
    let (_, target) = class_case(join, json!({"compounds":[class(&["card"])]}));
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "{target:#?}"
    );
}

#[test]
fn opaque_class_strings_keep_the_class_set_open() {
    let opaque = json!({"kind":"opaque","text":"runtimeClassName","reads":[]});
    let (expanded, target) = class_case(opaque, json!({"compounds":[class(&["other"])]}));
    assert!(
        width(&target).is_some(),
        "opaque class evidence must not prove absence"
    );
    assert_eq!(expanded.report.built_css_cascade.decided_absent, 0);
    assert!(!target.class_evidence.expect("class evidence").closed);
}

#[test]
fn cascade_incomplete_declarations_recheck_expanded_class_matches() {
    let target_decl = declaration("width", "width");
    let mut target_node = element("target@0", "div", "", vec![], vec![target_decl]);
    target_node["props"]["className"] = json!({
        "kind":"conditional",
        "condition":{"kind":"literal","value":true},
        "consequent":{"kind":"literal","value":"card"},
        "alternate":{"kind":"literal","value":""},
    });
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        vec![
            width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0),
            width_rule("r2", json!({"compounds":[class(&["other"])]}), 2, 7.0),
        ],
        vec![],
    );
    source
        .built_css_cascade
        .as_mut()
        .expect("cascade")
        .candidate_sets[0]
        .rule_ids = vec!["r2".into()];
    let expanded = expand(&source, Some(800.0));
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "expansion must reconsider rules omitted by the source-local candidate proof: {:#?}",
        target(&expanded.model)
    );
}

#[test]
fn lucide_package_class_array_stays_open_with_static_evidence() {
    let array = json!({
        "kind":"array",
        "items":[
            {"kind":"literal","value":"lucide"},
            {"kind":"opaque","text":"lucide-react package icon classes","reads":[]},
        ],
    });
    let (expanded, target) = class_case(array, json!({"compounds":[class(&["lucide"])]}));
    let evidence = target.class_evidence.expect("lucide class evidence");
    assert!(!evidence.closed, "package-controlled classes stay open");
    assert!(
        evidence.classes.iter().any(|fact| fact.name == "lucide"
            && fact.presence == sm::ElementClassPresence::Present),
        "the documented static lucide class is a proven array item: {evidence:#?}"
    );
    assert_eq!(
        expanded.report.built_css_cascade.decided_absent, 0,
        "an open package class set cannot prove a lucide rule absent"
    );
}

#[test]
fn caller_class_provenance_survives_component_inlining() {
    let child_root = json!({
        "kind":"element","id":"child@0","tag":"div",
        "props":{"className":{"kind":"slot","slot":"child.className","path":[]}},
        "style":[],"children":[],"location":location(),
    });
    let child = json!({"id":"child","name":"child","location":location(),"root":child_root,
        "slots":[{"id":"child.className","name":"className","kind":"prop","optional":true,"type":{"kind":"unknown"},"source":"className","origin":"syntax","location":location()}]});
    let instance = json!({"kind":"instance","id":"root@instance","component":"child",
        "props":{"className":{"kind":"literal","value":"caller-class"}},"location":location()});
    let root = json!({"kind":"element","id":"root@0","tag":"section","props":{},"style":[],"children":[instance],"location":location()});
    let source: sm::SourceModel = serde_json::from_value(json!({
        "schemaVersion":1,"extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "components":[child,{"id":"root","name":"root","location":location(),"root":root}]
    })).expect("model");
    let expanded = expand(&source, None);
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(child) = &root.children[0] else {
        panic!("child")
    };
    let evidence = child
        .class_evidence
        .as_ref()
        .expect("caller class evidence");
    let fact = evidence
        .classes
        .iter()
        .find(|fact| fact.name == "caller-class")
        .expect("caller class");
    assert_eq!(fact.presence, sm::ElementClassPresence::Present);
    assert!(
        fact.sources
            .iter()
            .any(|source| source.instance == "root@instance" && source.prop == "className"),
        "{fact:#?}"
    );
}

fn logical_case(rules: Vec<Value>) -> (dui_expand::ExpandedModel, sm::Element) {
    let target_decl = declaration("paddingStart", "padding-inline-start");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        rules,
        vec![
            json!({"name":"base","order":0}),
            json!({"name":"utilities","order":1}),
        ],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    (expanded, target)
}

fn padding_start(target: &sm::Element) -> Option<&sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::PaddingStart)
        .map(|declaration| &declaration.value)
}

fn logical_length_rule(
    id: &str,
    css_property: &str,
    order: u32,
    important: bool,
    layer: Option<&str>,
    width: f64,
) -> Value {
    rule(
        id,
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], layer, order, important),
        css_property,
        vec![
            json!({"cssProperty":css_property,"value":{"kind":"length","value":width,"unit":"px"}}),
        ],
        json!(null),
    )
}

fn border_width_value(
    target: &sm::Element,
    property: sm::StyleProperty,
) -> Option<&sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == property)
        .map(|declaration| &declaration.value)
}

fn parsed_class_css_rule(
    id: &str,
    order: u32,
    class_name: &str,
    css_property: &str,
    raw: &str,
) -> Value {
    let from = sm::StyleSource {
        syntax: sm::StyleSyntax::Stylesheet,
        text: format!("{css_property}:{raw};"),
        location: serde_json::from_value(location()).expect("location"),
    };
    let declaration = dui_css::expand_declaration(css_property, raw, false, from);
    let declaration = serde_json::to_value(declaration).expect("declaration json");
    json!({
        "id":id,
        "selector":format!(".{class_name}"),
        "selectorAst":{"compounds":[class(&[class_name])]},
        "specificity":[0,1,0],
        "sourceOrder":order,
        "important":false,
        "declarations":[declaration],
    })
}

fn parsed_css_rule(id: &str, order: u32, css_property: &str, raw: &str) -> Value {
    parsed_class_css_rule(id, order, "card", css_property, raw)
}

fn border_computation_case(rules: Vec<Value>, style: Vec<Value>) -> sm::Element {
    let target_node = element("target@0", "div", "card", vec![], style);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    target(&expand(&source, Some(800.0)).model)
}

fn assert_border_width_px(target: &sm::Element, property: sm::StyleProperty, expected: f64) {
    assert!(
        matches!(border_width_value(target, property), Some(sm::StyleValue::Length { value, unit: sm::LengthUnit::Px }) if (*value - expected).abs() <= f64::EPSILON),
        "expected {property:?} to compute to {expected}px: {target:#?}"
    );
}

fn border_reset_rule() -> Value {
    let zero = || json!({"kind":"length","value":0,"unit":"px"});
    rule(
        "r1-reset",
        "*",
        json!({"compounds":[{"universal":true}]}),
        ([0, 0, 0], Some("base"), 1, false),
        "border",
        vec![
            json!({"cssProperty":"border-top-width","value":zero()}),
            json!({"cssProperty":"border-right-width","value":zero()}),
            json!({"cssProperty":"border-bottom-width","value":zero()}),
            json!({"cssProperty":"border-left-width","value":zero()}),
            json!({"cssProperty":"border-top-style","value":{"kind":"keyword","value":"solid"}}),
            json!({"cssProperty":"border-right-style","value":{"kind":"keyword","value":"solid"}}),
            json!({"cssProperty":"border-bottom-style","value":{"kind":"keyword","value":"solid"}}),
            json!({"cssProperty":"border-left-style","value":{"kind":"keyword","value":"solid"}}),
        ],
        json!(null),
    )
}

fn border_logical_case(rules: Vec<Value>) -> (dui_expand::ExpandedModel, sm::Element) {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        rules,
        vec![
            json!({"name":"base","order":0}),
            json!({"name":"utilities","order":1}),
        ],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    (expanded, target)
}

#[test]
fn uniform_border_width_shorthand_sees_logical_longhand_competitors() {
    let logical = logical_length_rule(
        "r2-logical",
        "border-inline-end-width",
        2,
        false,
        Some("utilities"),
        1.0,
    );
    let shorthand_candidate = rule(
        "r0-unused",
        "test",
        json!({"compounds":[class(&["unused"])]}),
        ([0, 1, 0], Some("utilities"), 0, false),
        "border-width",
        vec![],
        json!({"kind":"length","value":1,"unit":"px"}),
    );
    let (_, target) = border_logical_case(vec![shorthand_candidate, border_reset_rule(), logical]);
    assert!(
        matches!(border_width_value(&target, sm::StyleProperty::BorderRightWidth), Some(sm::StyleValue::Length { value, .. }) if *value == 1.0),
        "{target:#?}"
    );
    assert!(
        border_width_value(&target, sm::StyleProperty::BorderWidth).is_none(),
        "a non-uniform shorthand must not mask a logical longhand with the physical reset value: {target:#?}"
    );
}

#[test]
fn custom_property_lexical_zero_feeds_nested_calculation() {
    let mut custom = rule(
        "r2-custom",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], Some("utilities"), 1, false),
        "--x",
        vec![json!({"cssProperty":"--x","value":{"kind":"length","value":0,"unit":"px"}})],
        json!(null),
    );
    custom["declarations"][0]["from"]["text"] = json!("--x:0;");
    let mut start = rule(
        "r3-start",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], Some("utilities"), 2, false),
        "border-inline-start-width",
        vec![
            json!({"cssProperty":"border-inline-start-width","value":{"kind":"unresolved","text":"calc(1px * var(--x))","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    start["declarations"][0]["from"]["text"] =
        json!("border-inline-start-width:calc(1px * var(--x));");
    let mut end = rule(
        "r4-end",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], Some("utilities"), 3, false),
        "border-inline-end-width",
        vec![
            json!({"cssProperty":"border-inline-end-width","value":{"kind":"unresolved","text":"calc(1px * calc(1 - var(--x)))","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    end["declarations"][0]["from"]["text"] =
        json!("border-inline-end-width:calc(1px * calc(1 - var(--x))); ");
    let (_, target) = border_logical_case(vec![border_reset_rule(), custom, start, end]);
    assert!(
        matches!(border_width_value(&target, sm::StyleProperty::BorderLeftWidth), Some(sm::StyleValue::Length { value, .. }) if *value == 0.0),
        "{target:#?}"
    );
    assert!(
        matches!(border_width_value(&target, sm::StyleProperty::BorderRightWidth), Some(sm::StyleValue::Length { value, .. }) if *value == 1.0),
        "{target:#?}"
    );
}

#[test]
fn logical_and_physical_padding_compete_in_one_ltr_cascade() {
    let physical = logical_length_rule("r1", "padding-left", 1, false, None, 4.0);
    let logical = logical_length_rule("r2", "padding-inline-start", 2, false, None, 20.0);
    let (_, target) = logical_case(vec![physical, logical]);
    assert!(
        matches!(padding_start(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 20.0),
        "{target:#?}"
    );
}

#[test]
fn important_logical_layer_wins_in_reverse_layer_order() {
    let important_base = logical_length_rule("r1", "padding-left", 1, true, Some("base"), 10.0);
    let normal_utilities = logical_length_rule(
        "r2",
        "padding-inline-start",
        2,
        false,
        Some("utilities"),
        20.0,
    );
    let (_, target) = logical_case(vec![important_base, normal_utilities]);
    assert!(
        matches!(padding_start(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "{target:#?}"
    );
}

#[test]
fn rtl_maps_logical_rows_and_unproven_direction_keeps_them_residual() {
    let physical = logical_length_rule("r1", "padding-left", 1, false, None, 4.0);
    let logical = logical_length_rule("r2", "padding-inline-start", 2, false, None, 20.0);
    let mut rtl = rule(
        "r3",
        "test",
        json!({"compounds":[class(&["shell"])]}),
        ([0, 1, 0], None, 3, false),
        "direction",
        vec![json!({"cssProperty":"direction","value":{"kind":"keyword","value":"rtl"}})],
        json!(null),
    );
    // CSS Logical 1 §4: in rtl the inline start is the right side, so padding-left
    // competes with padding-inline-end and the logical start wins alone. Chrome 158
    // computes padding-right 20px and padding-left 4px for this cascade.
    let (_, target_rtl) = logical_case(vec![physical.clone(), logical.clone(), rtl.clone()]);
    assert!(
        matches!(padding_start(&target_rtl), Some(sm::StyleValue::Length { value, .. }) if *value == 20.0),
        "{target_rtl:#?}"
    );
    assert!(
        matches!(
            target_rtl
                .style
                .iter()
                .find(|d| d.property == sm::StyleProperty::PaddingEnd)
                .map(|d| &d.value),
            Some(sm::StyleValue::Length { value, .. }) if *value == 4.0
        ),
        "{target_rtl:#?}"
    );

    rtl["declarations"][0]["longhands"] = json!([{
        "cssProperty":"direction",
        "value":{"kind":"unresolved","text":"var(--direction)","reason":"unknown"}
    }]);
    let (expanded_unknown, target_unknown) = logical_case(vec![physical, logical, rtl]);
    assert!(matches!(
        padding_start(&target_unknown),
        Some(sm::StyleValue::Unresolved { .. })
    ));
    assert_eq!(
        expanded_unknown
            .report
            .built_css_cascade
            .rows
            .iter()
            .filter(|row| row.node_id == target_unknown.id
                && row.property == sm::StyleProperty::PaddingStart
                && row.outcome == "unresolved")
            .count(),
        1,
        "{:#?}",
        expanded_unknown.report.built_css_cascade.rows
    );
}

fn custom_value_raw_text(value: &Value) -> String {
    match value.get("kind").and_then(Value::as_str) {
        Some("length") => format!(
            "{}{}",
            value
                .get("value")
                .and_then(Value::as_f64)
                .unwrap_or_default(),
            value.get("unit").and_then(Value::as_str).unwrap_or("px")
        ),
        Some("number") | Some("keyword") | Some("color") => value
            .get("value")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| {
                value
                    .get("value")
                    .and_then(Value::as_f64)
                    .map(|v| v.to_string())
            })
            .unwrap_or_default(),
        Some("unresolved") => value
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        _ => String::new(),
    }
}

fn custom_rule(
    id: &str,
    class_name: &str,
    order: u32,
    important: bool,
    layer: Option<&str>,
    name: &str,
    value: Value,
) -> Value {
    let ast = if class_name == "shell" {
        json!({"compounds":[{"tag":"html"}]})
    } else {
        json!({"compounds":[class(&[class_name])]})
    };
    let mut out = rule(
        id,
        "test",
        ast,
        ([0, 1, 0], layer, order, important),
        name,
        vec![json!({"cssProperty":name,"value":value})],
        json!(null),
    );
    out["declarations"][0]["from"]["text"] =
        json!(format!("{name}:{}", custom_value_raw_text(&value)));
    out
}

fn var_value_rule(id: &str, order: u32, css_property: &str, text: &str) -> Value {
    rule(
        id,
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, order, false),
        css_property,
        vec![
            json!({"cssProperty":css_property,"value":{"kind":"unresolved","text":text,"reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    )
}

fn var_width_rule(id: &str, order: u32, text: &str) -> Value {
    var_value_rule(id, order, "width", text)
}

fn custom_width_case_with_registrations(
    rules: Vec<Value>,
    registrations: Vec<sm::BuiltCssRegisteredProperty>,
) -> (dui_expand::ExpandedModel, sm::Element) {
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        rules,
        vec![
            json!({"name":"base","order":0}),
            json!({"name":"utilities","order":1}),
        ],
    );
    source
        .built_css_cascade
        .as_mut()
        .expect("cascade")
        .registered_properties = registrations;
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    (expanded, target)
}

fn custom_width_case(rules: Vec<Value>) -> (dui_expand::ExpandedModel, sm::Element) {
    custom_width_case_with_registrations(rules, vec![])
}

fn registered_property(
    name: &str,
    syntax: &str,
    inherits: bool,
    initial_value: Option<&str>,
) -> sm::BuiltCssRegisteredProperty {
    sm::BuiltCssRegisteredProperty {
        name: name.into(),
        syntax: syntax.into(),
        inherits,
        initial_value: initial_value.map(str::to_owned),
        location: sm::Location {
            file: "src/test.tsx".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        },
    }
}

fn uncertain_universal_custom_rule(id: &str, order: u32, name: &str, value: Value) -> Value {
    let mut rule = rule(
        id,
        "test",
        json!({"compounds":[{"universal":true}]}),
        ([0, 0, 0], None, order, false),
        name,
        vec![json!({"cssProperty":name,"value":value})],
        json!(null),
    );
    rule["matchLimits"] = json!(["supports"]);
    rule
}

#[test]
fn inherited_custom_property_resolves_var_width() {
    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--x",
        json!({"kind":"length","value":12.0,"unit":"px"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--x)");
    let (_, target) = custom_width_case(vec![custom, width_rule]);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 12.0),
        "{target:#?}"
    );
}

#[test]
fn nested_custom_property_vars_evaluate_at_the_declaring_element() {
    let inherited_reference = rule(
        "r1",
        "test",
        json!({"compounds":[class(&["shell"])]}),
        ([0, 1, 0], None, 1, false),
        "--font-mono",
        vec![
            json!({"cssProperty":"--font-mono","value":{"kind":"unresolved","text":"var(--font-geist-mono)","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    let descendant_only = custom_rule(
        "r2",
        "card",
        2,
        false,
        None,
        "--font-geist-mono",
        json!({"kind":"keyword","value":"Geist Mono"}),
    );
    let width_rule = var_width_rule("r3", 3, "var(--font-mono, 9px)");
    let target_decl = declaration("width", "width");
    let mut target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    target_node["classEvidence"] = json!({
        "closed":true,
        "classes":[{"name":"card","presence":"present","sources":[]}],
    });
    let mut root_node = element("root@0", "section", "shell", vec![target_node], vec![]);
    root_node["classEvidence"] = json!({
        "closed":true,
        "classes":[{"name":"shell","presence":"present","sources":[]}],
    });
    let mut source = model(
        root_node,
        vec![inherited_reference, descendant_only, width_rule],
        vec![],
    );
    let mut body_node = element("body@0", "body", "", vec![], vec![]);
    body_node["classEvidence"] = json!({"closed":true,"classes":[]});
    let mut html_node = element("html@0", "html", "", vec![body_node], vec![]);
    html_node["classEvidence"] = json!({"closed":true,"classes":[]});
    let document: sm::Component = serde_json::from_value(json!({
        "id":"document","name":"document","location":location(),
        "root":html_node,
    }))
    .expect("document component");
    source.components.push(document);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 9.0),
        "descendant-only variables must not resolve a custom property declared on an ancestor: {target:#?}"
    );
}

#[test]
fn omitted_border_color_currentcolor_uses_the_computed_color() {
    let mut border = rule(
        "r1",
        "test",
        json!({"compounds":[{"universal":true}]}),
        ([0, 0, 0], None, 1, false),
        "border",
        vec![
            json!({"cssProperty":"border-top-width","value":{"kind":"length","value":0.0,"unit":"px"}}),
            json!({"cssProperty":"border-top-style","value":{"kind":"keyword","value":"solid"}}),
        ],
        json!(null),
    );
    border["declarations"][0]["omittedLonghandResets"] = json!([
        {"cssProperty":"border-top-color","value":{"kind":"keyword","value":"currentcolor"}}
    ]);
    let mut color = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 42.0);
    color["declarations"][0]["cssProperty"] = json!("color");
    color["declarations"][0]["longhands"] = json!([
        {"cssProperty":"color","value":{"kind":"color","value":"#112233"}}
    ]);
    let target_decl = declaration("borderTopColor", "border-top-color");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![border, color], vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let border_color = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::BorderTopColor)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(border_color, Some(sm::StyleValue::Color { value, .. }) if value == "#112233"),
        "{target:#?}"
    );
}

#[test]
fn background_color_currentcolor_uses_the_computed_color() {
    let mut background = width_rule("r1", json!({"compounds":[{"universal":true}]}), 1, 42.0);
    background["declarations"][0]["cssProperty"] = json!("background-color");
    background["declarations"][0]["longhands"] = json!([
        {"cssProperty":"background-color","value":{"kind":"keyword","value":"currentcolor"}}
    ]);
    let mut color = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 42.0);
    color["declarations"][0]["cssProperty"] = json!("color");
    color["declarations"][0]["longhands"] = json!([
        {"cssProperty":"color","value":{"kind":"color","value":"#112233"}}
    ]);
    let target_decl = declaration("background", "background-color");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![background, color], vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let background_color = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Background)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(background_color, Some(sm::StyleValue::Color { value, .. }) if value == "#112233"),
        "background-color: currentcolor resolves to the computed color: {target:#?}"
    );
}

#[test]
fn color_currentcolor_inherits_the_parent_computed_color() {
    let mut current = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    current["declarations"][0]["cssProperty"] = json!("color");
    current["declarations"][0]["longhands"] = json!([
        {"cssProperty":"color","value":{"kind":"keyword","value":"currentcolor"}}
    ]);
    let mut parent_color = width_rule("r2", json!({"compounds":[class(&["shell"])]}), 2, 42.0);
    parent_color["declarations"][0]["cssProperty"] = json!("color");
    parent_color["declarations"][0]["longhands"] = json!([
        {"cssProperty":"color","value":{"kind":"color","value":"#445566"}}
    ]);
    let target_decl = declaration("color", "color");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![current, parent_color], vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let color_value = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Color)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(color_value, Some(sm::StyleValue::Color { value, .. }) if value == "#445566"),
        "color: currentcolor inherits the parent computed color: {target:#?}"
    );
}

#[test]
fn system_colors_resolve_from_the_measured_chromium_profile() {
    for (keyword, expected_light, expected_dark) in [
        ("canvastext", "#000000", "#ffffff"),
        ("canvas", "#ffffff", "#121212"),
    ] {
        let mut color = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
        color["declarations"][0]["cssProperty"] = json!("color");
        color["declarations"][0]["longhands"] = json!([
            {"cssProperty":"color","value":{"kind":"keyword","value":keyword}}
        ]);
        for (scheme, expected) in [
            (sm::ColorScheme::Light, expected_light),
            (sm::ColorScheme::Dark, expected_dark),
        ] {
            let target_decl = declaration("color", "color");
            let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
            let root = element("root@0", "section", "shell", vec![target_node], vec![]);
            let mut source = model(root, vec![color.clone()], vec![]);
            close_static_document(&mut source);
            let expanded = expand_with_media(
                &source,
                Some(800.0),
                false,
                MediaEnvironment {
                    prefers_color_scheme: Some(scheme),
                    ..MediaEnvironment::default()
                },
            );
            let target = target(&expanded.model);
            let color_value = target
                .style
                .iter()
                .find(|declaration| declaration.property == sm::StyleProperty::Color)
                .map(|declaration| &declaration.value);
            assert!(
                matches!(color_value, Some(sm::StyleValue::Color { value, .. }) if value == expected),
                "{keyword} resolves to measured {expected} in {scheme:?}: {target:#?}"
            );
        }
    }
}

#[test]
fn currentcolor_walk_sees_resolved_system_colors() {
    let mut color = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    color["declarations"][0]["cssProperty"] = json!("color");
    color["declarations"][0]["longhands"] = json!([
        {"cssProperty":"color","value":{"kind":"keyword","value":"canvastext"}}
    ]);
    let mut border = rule(
        "r2",
        "test",
        json!({"compounds":[{"universal":true}]}),
        ([0, 0, 0], None, 2, false),
        "border",
        vec![
            json!({"cssProperty":"border-top-width","value":{"kind":"length","value":1.0,"unit":"px"}}),
            json!({"cssProperty":"border-top-style","value":{"kind":"keyword","value":"solid"}}),
        ],
        json!(null),
    );
    border["declarations"][0]["omittedLonghandResets"] = json!([
        {"cssProperty":"border-top-color","value":{"kind":"keyword","value":"currentcolor"}}
    ]);
    let target_decl = declaration("borderTopColor", "border-top-color");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![color, border], vec![]);
    close_static_document(&mut source);
    let expanded = expand_with_media(
        &source,
        Some(800.0),
        false,
        MediaEnvironment {
            prefers_color_scheme: Some(sm::ColorScheme::Light),
            ..MediaEnvironment::default()
        },
    );
    let target = target(&expanded.model);
    let border_color = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::BorderTopColor)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(border_color, Some(sm::StyleValue::Color { value, .. }) if value == "#000000"),
        "currentcolor resolves through the system color: {target:#?}"
    );
}

#[test]
fn closed_static_html_attributes_eliminate_dark_theme_custom_property() {
    let light = rule(
        "r1",
        "test",
        json!({"compounds":[{"pseudoClasses":[{"name":"root"}]}]}),
        ([0, 1, 0], None, 1, false),
        "--x",
        vec![json!({"cssProperty":"--x","value":{"kind":"length","value":12.0,"unit":"px"}})],
        json!(null),
    );
    let dark = rule(
        "r2",
        "test",
        json!({"compounds":[{"pseudoClasses":[{"name":"root"}],"attributes":[{"name":"data-theme","operator":"equals","value":"dark"}]}]}),
        ([0, 2, 0], None, 2, false),
        "--x",
        vec![json!({"cssProperty":"--x","value":{"kind":"length","value":20.0,"unit":"px"}})],
        json!(null),
    );
    let width_rule = var_width_rule("r3", 3, "var(--x)");
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![light, dark, width_rule], vec![]);
    source.document_style = Some(sm::DocumentStyle {
        mount_ancestors: vec![
            sm::DocumentElementFacts {
                tag: "html".into(),
                closed: true,
                classes: vec![],
                attributes: std::collections::BTreeMap::from([("lang".into(), "en".into())]),
                location: serde_json::from_value(location()).expect("location"),
            },
            sm::DocumentElementFacts {
                tag: "body".into(),
                closed: true,
                classes: vec![],
                attributes: Default::default(),
                location: serde_json::from_value(location()).expect("location"),
            },
        ],
        ..Default::default()
    });
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 12.0),
        "{target:#?}"
    );
}

#[test]
fn open_static_script_class_evidence_degrades_class_dependent_cascade_values() {
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let target_decl = declaration("width", "width");
    let mut target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    target_node["classEvidence"] = json!({
        "closed":false,
        "classes":[{"name":"card","presence":"maybe"}],
    });
    target_node["propSources"] = json!([{
        "kind":"opaque",
        "text":"document client script attribute mutation",
    }]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![width_rule], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Unresolved { .. })),
        "open script evidence must not prove a class-selected value: {target:#?}"
    );
    assert!(
        expanded
            .report
            .built_css_cascade
            .rows
            .iter()
            .any(|row| row.property == sm::StyleProperty::Width && row.outcome == "unresolved"),
        "{:#?}",
        expanded.report.built_css_cascade.rows
    );
}

#[test]
fn closed_static_class_evidence_still_proves_class_dependent_cascade_values() {
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![width_rule], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "{target:#?}"
    );
}

#[test]
fn html_document_evidence_enables_the_user_agent_cascade() {
    let target_node = element("target@0", "button", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let dummy = width_rule("r1", json!({"compounds":[class(&["unused"])]}), 1, 1.0);
    let mut source = model(root, vec![dummy], vec![]);
    source.document_style = serde_json::from_value(json!({
        "mountAncestors":[
            {"tag":"html","closed":true,"classes":[],"attributes":{},"location":location()},
            {"tag":"body","closed":true,"classes":[],"attributes":{},"location":location()}
        ]
    }))
    .expect("document style");
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let text_align = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::TextAlign)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(text_align, Some(sm::StyleValue::Keyword { value }) if value == "center"),
        "HTML document evidence must include the UA cascade independent of extractor naming: {target:#?}"
    );
}

#[test]
fn missing_style_evidence_degrades_user_agent_values() {
    let target_node = element("target@0", "button", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![], vec![]);
    source.built_css_cascade = None;
    source.screens = serde_json::from_value(json!([{
        "id":"route:/","name":"home","route":"/","component":"root","origin":"syntax","location":location()
    }]))
    .expect("screens");
    source.document_style = serde_json::from_value(json!({
        "styleEvidence":[{
            "screen":"route:/",
            "observed":["class-attribute","stylesheet-link"]
        }]
    }))
    .expect("document style");
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let text_align = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::TextAlign)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(text_align, Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "style evidence missing"),
        "a class-bearing model without cascade evidence must not present the UA default as fact: {target:#?}"
    );
    assert!(
        expanded.report.built_css_cascade.style_evidence_missing > 0,
        "{:#?}",
        expanded.report.built_css_cascade
    );
}

fn stylesheet_rule_with_file(id: &str, order: u32, file: &str) -> Value {
    let mut rule = width_rule(id, json!({"compounds":[class(&["card"])]}), order, 42.0);
    rule["declarations"][0]["from"]["location"]["file"] = json!(file);
    rule
}

fn style_evidence_model(root: Value, rules: Vec<Value>, readable: Value) -> sm::SourceModel {
    let mut source = model(root, rules, vec![]);
    source.screens = serde_json::from_value(json!([{
        "id":"route:/","name":"home","route":"/","component":"root","origin":"syntax","location":location()
    }]))
    .expect("screens");
    source.document_style = serde_json::from_value(json!({
        "styleEvidence":[{
            "screen":"route:/",
            "observed":["stylesheet-link"],
            "readableStylesheets":[readable]
        }]
    }))
    .expect("document style");
    for (path, language) in [
        ("browserless-runtime-stylesheet/0001-style.css", "css"),
        ("dist/assets/app.css", "css"),
        ("index.html", "html"),
    ] {
        source.files.push(sm::SourceFile {
            path: path.into(),
            language: match language {
                "css" => sm::Language::Css,
                "html" => sm::Language::Html,
                _ => unreachable!(),
            },
            sha256: "0000000000000000000000000000000000000000000000000000000000000000".into(),
            imports: vec![],
        });
    }
    source
        .files
        .sort_by(|left, right| left.path.cmp(&right.path));
    source
}

#[test]
fn missing_linked_build_sheet_degrades_runtime_sheet_and_user_agent_values() {
    let target_node = element("target@0", "button", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let runtime_rule = stylesheet_rule_with_file(
        "runtime1",
        1,
        "browserless-runtime-stylesheet/0001-style.css",
    );
    let source = style_evidence_model(
        root,
        vec![runtime_rule],
        json!({"href":"/assets/app.css","file":"dist/assets/app.css"}),
    );
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let text_align = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::TextAlign)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(text_align, Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "style evidence missing"),
        "a missing linked build sheet must not leave UA facts decided: {target:#?}"
    );
    assert!(
        target.style.iter().all(|declaration| {
            declaration.when.is_some()
                || matches!(&declaration.value, sm::StyleValue::Unresolved { reason, .. } if reason == "style evidence missing")
        }),
        "the unknown sheet can override runtime author winners too: {target:#?}"
    );
    assert!(
        expanded.report.built_css_cascade.style_evidence_missing > 0,
        "{:#?}",
        expanded.report.built_css_cascade
    );
}

#[test]
fn represented_linked_sheet_leaves_cascade_values_unchanged() {
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let represented = stylesheet_rule_with_file("r1", 1, "dist/assets/app.css");
    let source = style_evidence_model(
        root,
        vec![represented],
        json!({"href":"/assets/app.css","file":"dist/assets/app.css"}),
    );
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "an exactly represented sheet must not degrade its cascade: {target:#?}"
    );
    assert_eq!(expanded.report.built_css_cascade.style_evidence_missing, 0);
}

#[test]
fn runtime_cascade_file_matches_an_inline_sheet_despite_html_offsets() {
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let represented =
        stylesheet_rule_with_file("r1", 1, "browserless-runtime-stylesheet/0001-style.css");
    let source = style_evidence_model(
        root,
        vec![represented],
        json!({
            "file":"index.html",
            "cascadeFile":"browserless-runtime-stylesheet/0001-style.css",
            "sourceStart":500,
            "sourceEnd":620
        }),
    );
    let expanded = expand(&source, Some(800.0));
    assert_eq!(expanded.report.built_css_cascade.style_evidence_missing, 0);
}

#[test]
fn runtime_sheet_without_style_rules_is_represented_by_its_cascade_file() {
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let represented =
        stylesheet_rule_with_file("r1", 1, "browserless-runtime-stylesheet/0001-style.css");
    let mut source = style_evidence_model(
        root,
        vec![represented],
        json!({"href":"/assets/fonts.css","file":"dist/assets/fonts.css","cascadeFile":"browserless-runtime-stylesheet/0002-link.css"}),
    );
    source.files.push(sm::SourceFile {
        path: "browserless-runtime-stylesheet/0002-link.css".into(),
        language: sm::Language::Css,
        sha256: "2222222222222222222222222222222222222222222222222222222222222222".into(),
        imports: vec![],
    });
    source
        .files
        .sort_by(|left, right| left.path.cmp(&right.path));
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "a sheet the cascade was built from contributes nothing when it has no style rules: {target:#?}"
    );
    assert_eq!(expanded.report.built_css_cascade.style_evidence_missing, 0);
}

#[test]
fn readable_sheet_without_a_built_cascade_file_stays_missing_evidence() {
    let target_node = element("target@0", "button", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let runtime_rule = stylesheet_rule_with_file(
        "runtime1",
        1,
        "browserless-runtime-stylesheet/0001-style.css",
    );
    // The cascade file is named, but no model file holds the text it would be built from.
    let source = style_evidence_model(
        root,
        vec![runtime_rule],
        json!({"href":"/assets/app.css","file":"dist/assets/app.css","cascadeFile":"browserless-runtime-stylesheet/0007-link.css"}),
    );
    let expanded = expand(&source, Some(800.0));
    assert!(
        expanded.report.built_css_cascade.style_evidence_missing > 0,
        "{:#?}",
        expanded.report.built_css_cascade
    );
}

#[test]
fn content_identical_project_file_alias_counts_as_represented() {
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let represented = stylesheet_rule_with_file("r1", 1, "dist/assets/app.css");
    let mut source = style_evidence_model(
        root,
        vec![represented],
        json!({"href":"/assets/app.css","file":"assets/app.css"}),
    );
    source.files.push(sm::SourceFile {
        path: "assets/app.css".into(),
        language: sm::Language::Css,
        sha256: "1111111111111111111111111111111111111111111111111111111111111111".into(),
        imports: vec![],
    });
    for file in &mut source.files {
        if file.path == "dist/assets/app.css" {
            file.sha256 = "1111111111111111111111111111111111111111111111111111111111111111".into();
        }
    }
    source
        .files
        .sort_by(|left, right| left.path.cmp(&right.path));
    let expanded = expand(&source, Some(800.0));
    assert_eq!(expanded.report.built_css_cascade.style_evidence_missing, 0);
}

#[test]
fn inline_stylesheet_range_must_overlap_the_cascade_source() {
    let target_node = element("target@0", "button", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let represented_other_inline_sheet = stylesheet_rule_with_file("r1", 1, "index.html");
    let source = style_evidence_model(
        root,
        vec![represented_other_inline_sheet],
        json!({"file":"index.html","sourceStart":500,"sourceEnd":620}),
    );
    let expanded = expand(&source, Some(800.0));
    assert!(
        expanded.report.built_css_cascade.style_evidence_missing > 0,
        "another rule from the HTML file must not prove this inline sheet: {:#?}",
        expanded.report.built_css_cascade
    );
}

#[test]
fn unreadable_document_stylesheet_is_incomplete_not_missing_evidence() {
    let target_node = element("target@0", "button", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![], vec![]);
    source.built_css_cascade = None;
    source.screens = serde_json::from_value(json!([{
        "id":"route:/","name":"home","route":"/","component":"root","origin":"syntax","location":location()
    }]))
    .expect("screens");
    source.document_style = serde_json::from_value(json!({
        "styleEvidence":[{
            "screen":"route:/",
            "observed":["stylesheet-link"],
            "unreadableStylesheets":[{"href":"https://assets.example.test/site.css","reason":"external stylesheet rules are unavailable without fetching"}]
        }]
    }))
    .expect("document style");
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let text_align = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::TextAlign)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(text_align, Some(sm::StyleValue::Keyword { value }) if value == "center"),
        "explicit incomplete evidence must not be treated as silently missing evidence: {target:#?}"
    );
    assert_eq!(expanded.report.built_css_cascade.style_evidence_missing, 0);
}

#[test]
fn unreadable_document_stylesheet_keeps_decided_values_and_screen_marker() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let mut source = model(root, vec![width_rule], vec![]);
    source.screens = serde_json::from_value(json!([{
        "id":"route:/","name":"home","route":"/","component":"root","origin":"syntax","location":location()
    }]))
    .expect("screens");
    source.document_style = serde_json::from_value(json!({
        "styleEvidence":[{
            "screen":"route:/",
            "observed":["stylesheet-link"],
            "unreadableStylesheets":[{"href":"https://fonts.example.test/sheet.css","reason":"external stylesheet rules are unavailable without fetching"}]
        }]
    }))
    .expect("document style");
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "unreadable initial document sheets mark evidence incomplete but do not degrade decided values: {target:#?}"
    );
    let evidence = &expanded
        .model
        .document_style
        .as_ref()
        .expect("document")
        .style_evidence;
    assert_eq!(evidence.len(), 1);
    assert_eq!(evidence[0].screen, "route:/");
    assert_eq!(evidence[0].unreadable_stylesheets.len(), 1);
    assert_eq!(expanded.report.built_css_cascade.style_evidence_missing, 0);
}

#[test]
fn incomplete_document_degrades_user_agent_and_author_values_even_with_cascade_rules() {
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "button", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let represented = stylesheet_rule_with_file("r1", 1, "dist/assets/app.css");
    let mut source = style_evidence_model(
        root,
        vec![represented],
        json!({"href":"/assets/app.css","file":"dist/assets/app.css"}),
    );
    source
        .document_style
        .as_mut()
        .expect("document")
        .style_evidence[0]
        .observed
        .push(sm::StyleEvidenceKind::IncompleteDocument);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        target.style.iter().all(|declaration| {
            declaration.when.is_some()
                || matches!(&declaration.value, sm::StyleValue::Unresolved { reason, .. } if reason == "style evidence missing")
        }),
        "an incompletely parsed HTML document must not leave UA defaults or pre-failure author values decided: {target:#?}"
    );
    assert!(expanded.report.built_css_cascade.style_evidence_missing > 0);
}

#[test]
fn class_attribute_with_only_inline_style_and_no_cascade_marks_style_evidence_missing() {
    let inline_decl = json!({
        "property": "display",
        "value": {"kind": "keyword", "value": "none"},
        "from": {"syntax": "inline", "text": "display: none;", "location": location()}
    });
    let target_node = element("target@0", "button", "card", vec![], vec![inline_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![], vec![]);
    source.built_css_cascade = None;
    source.screens = serde_json::from_value(json!([{
        "id":"route:/","name":"home","route":"/","component":"root","origin":"syntax","location":location()
    }]))
    .expect("screens");
    source.document_style = serde_json::from_value(json!({
        "styleEvidence":[{
            "screen":"route:/",
            "observed":["class-attribute","style-attribute"]
        }]
    }))
    .expect("document style");
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let text_align = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::TextAlign)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(text_align, Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "style evidence missing"),
        "inline style on one element must not hide missing cascade evidence for class attributes: {target:#?}"
    );
    assert!(expanded.report.built_css_cascade.style_evidence_missing > 0);
}

#[test]
fn unproven_script_without_cascade_degrades_user_agent_values_but_keeps_cascade_when_present() {
    let target_node = element("target@0", "button", "", vec![], vec![]);
    let root = element("root@0", "section", "", vec![target_node], vec![]);
    let mut without_cascade = model(root.clone(), vec![], vec![]);
    without_cascade.built_css_cascade = None;
    without_cascade.screens = serde_json::from_value(json!([{
        "id":"route:/","name":"home","route":"/","component":"root","origin":"syntax","location":location()
    }]))
    .expect("screens");
    without_cascade.document_style = serde_json::from_value(json!({
        "styleEvidence":[{
            "screen":"route:/",
            "observed":["unproven-script"]
        }]
    }))
    .expect("document style");
    let expanded = expand(&without_cascade, Some(800.0));
    assert!(expanded.report.built_css_cascade.style_evidence_missing > 0);

    let represented = stylesheet_rule_with_file("r1", 1, "dist/assets/app.css");
    let mut with_cascade = style_evidence_model(
        root,
        vec![represented],
        json!({"href":"/assets/app.css","file":"dist/assets/app.css"}),
    );
    with_cascade
        .document_style
        .as_mut()
        .expect("document")
        .style_evidence[0]
        .observed
        .push(sm::StyleEvidenceKind::UnprovenScript);
    let expanded_with = expand(&with_cascade, Some(800.0));
    assert_eq!(
        expanded_with
            .report
            .built_css_cascade
            .style_evidence_missing,
        0
    );
}

#[test]
fn possible_css_animation_keyframes_degrade_static_and_executed_values() {
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let animation_rule = rule(
        "r2",
        "test",
        json!({"compounds":[class(&["animated"])]}),
        ([0, 1, 0], None, 2, false),
        "animation",
        vec![
            json!({"cssProperty":"animation","value":{"kind":"unresolved","text":"fade 500ms both","reason":"Cannot determine style value locally from built CSS"}}),
        ],
        json!(null),
    );
    let target_decl = declaration("width", "width");
    let target_node = element(
        "target@0",
        "div",
        "card animated",
        vec![],
        vec![target_decl],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model_with_keyframes(
        root,
        vec![width_rule, animation_rule],
        vec![],
        vec![keyframes("fade", &["width"])],
    );
    for settled_execution in [false, true] {
        let expanded = expand_with_execution(&source, Some(800.0), settled_execution);
        let target = target(&expanded.model);
        assert!(
            matches!(width(&target), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"),
            "settled_execution={settled_execution}: {target:#?}"
        );
    }
}

#[test]
fn css_animation_keyframes_invalidate_only_their_animated_properties() {
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let opacity_rule = rule(
        "r2",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "opacity",
        vec![json!({"cssProperty":"opacity","value":{"kind":"number","value":0.8}})],
        json!(null),
    );
    let transform_rule = rule(
        "r3",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 3, false),
        "transform",
        vec![
            json!({"cssProperty":"transform","value":{"kind":"transforms","operations":[{"scale":{"x":2.0,"y":2.0}}]}}),
        ],
        json!(null),
    );
    let animation_rule = rule(
        "r4",
        "test",
        json!({"compounds":[class(&["animated"])]}),
        ([0, 1, 0], None, 4, false),
        "animation",
        vec![
            json!({"cssProperty":"animation","value":{"kind":"unresolved","text":"fade 500ms both","reason":"Cannot determine style value locally from built CSS"}}),
        ],
        json!(null),
    );
    let target_node = element(
        "target@0",
        "div",
        "card animated",
        vec![],
        vec![
            declaration("width", "width"),
            declaration("opacity", "opacity"),
            declaration("transform", "transform"),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model_with_keyframes(
        root,
        vec![width_rule, opacity_rule, transform_rule, animation_rule],
        vec![],
        vec![keyframes("fade", &["opacity", "translate"])],
    );
    let target = target(&expand(&source, Some(800.0)).model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "width is outside the keyframes' animated property set: {target:#?}"
    );
    assert!(
        matches!(opacity(&target), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"),
        "opacity is explicitly animated by the candidate keyframes: {target:#?}"
    );
    assert!(
        matches!(transform(&target), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"),
        "translate keyframes still invalidate the composed transform measurement: {target:#?}"
    );
}

fn keyframe_var_source(css: &str) -> sm::SourceModel {
    let sheet =
        dui_css::StylesheetFile::parse("styles/compiled.css", css.into()).expect("stylesheet");
    let panel = element_with_props(
        "panel@0",
        "div",
        json!({
            "className":{"kind":"literal","value":"panel"},
            "data-state":{"kind":"literal","value":"closed"},
            "hidden":{"kind":"literal","value":""},
        }),
        vec![],
    );
    let root = element_with_props("root@0", "main", json!({}), vec![panel]);
    let mut source = model_components(
        vec![json!({"id":"root","name":"root","location":location(),"root":root})],
        vec![],
        vec![],
    );
    source.extractor.name = "dui-lang-html".into();
    let mut css_file = source.files[0].clone();
    css_file.path = "styles/compiled.css".into();
    source.files.push(css_file);
    source.built_css_cascade = Some(dui_css::parse_file(&sheet).model);
    close_static_document(&mut source);
    source
}

fn keyframe_var_panel(source: &sm::SourceModel) -> sm::Element {
    let expanded = expand(source, Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root");
    };
    let sm::Node::Element(panel) = &root.children[0] else {
        panic!("panel");
    };
    panel.clone()
}

#[test]
fn keyframe_var_longhand_targets_keep_unanimated_properties_proven() {
    // Generated example: `var()` in the keyframe value changes only the value, never
    // the animated property set (CSS Variables 1 §3.2, CSS Animations 1 §4). The
    // static `height` declaration exists so the animated property has a winner that
    // must stay unresolved exactly as before.
    let css = "@keyframes slide-up { from { height: var(--content-height) } to { height: 0 } }\
        .panel[data-state=closed] { animation: .3s ease-out slide-up; height: 120px }\
        [hidden] { display: none }";
    let source = keyframe_var_source(css);
    let cascade = source.built_css_cascade.as_ref().expect("cascade");
    let slide_up = cascade
        .keyframes
        .iter()
        .find(|frames| frames.name == "slide-up")
        .expect("slide-up keyframes");
    assert_eq!(slide_up.properties, ["height"]);
    assert!(!slide_up.properties_unknown);
    let panel = keyframe_var_panel(&source);
    assert_eq!(
        display_of(&panel),
        Some(sm::StyleValue::Keyword {
            value: "none".into()
        }),
        "display is outside the animated property set and stays proven: {panel:#?}"
    );
    assert!(
        matches!(
            style_value(&panel, sm::StyleProperty::Height),
            Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"
        ),
        "height is animated and stays unresolved exactly as before: {panel:#?}"
    );
}

#[test]
fn keyframe_unexpanded_shorthand_var_keeps_every_property_unknown() {
    // `scroll-timeline` has no local longhand expansion, so a pending substitution in its
    // value cannot be attributed to a proven property set.
    let css = "@keyframes ring { to { scroll-timeline: var(--ring) } }\
        .panel[data-state=closed] { animation: .3s ease-out ring; height: 120px }\
        [hidden] { display: none }";
    let source = keyframe_var_source(css);
    let cascade = source.built_css_cascade.as_ref().expect("cascade");
    let ring = cascade
        .keyframes
        .iter()
        .find(|frames| frames.name == "ring")
        .expect("ring keyframes");
    assert!(ring.properties_unknown);
    let panel = keyframe_var_panel(&source);
    assert!(
        matches!(
            display_of(&panel),
            Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"
        ),
        "an unknown keyframe property set still covers display: {panel:#?}"
    );
    assert!(
        matches!(
            style_value(&panel, sm::StyleProperty::Height),
            Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"
        ),
        "an unknown keyframe property set still covers height: {panel:#?}"
    );
}

#[test]
fn animation_name_longhand_is_animation_evidence() {
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let animation_rule = rule(
        "r2",
        "test",
        json!({"compounds":[class(&["animated"])]}),
        ([0, 1, 0], None, 2, false),
        "animation-name",
        vec![json!({"cssProperty":"animation-name","value":{"kind":"keyword","value":"fade"}})],
        json!(null),
    );
    let target_node = element(
        "target@0",
        "div",
        "card animated",
        vec![],
        vec![declaration("width", "width")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model_with_keyframes(
        root,
        vec![width_rule, animation_rule],
        vec![],
        vec![keyframes("fade", &["width"])],
    );
    let target = target(&expand(&source, Some(800.0)).model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"),
        "animation-name must participate in animation evidence: {target:#?}"
    );
}

#[test]
fn proven_animation_name_custom_property_is_substituted_before_scoping() {
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let custom_rule = rule(
        "r2",
        "test",
        json!({"compounds":[class(&["shell"])]}),
        ([0, 1, 0], None, 2, false),
        "--animate-fade",
        vec![
            json!({"cssProperty":"--animate-fade","value":{"kind":"unresolved","text":"fade 500ms both","reason":"custom property token stream"}}),
        ],
        json!(null),
    );
    let animation_rule = rule(
        "r3",
        "test",
        json!({"compounds":[class(&["animated"])]}),
        ([0, 1, 0], None, 3, false),
        "animation",
        vec![
            json!({"cssProperty":"animation","value":{"kind":"unresolved","text":"var(--animate-fade)","reason":"Cannot determine style value locally from built CSS"}}),
        ],
        json!(null),
    );
    let target_node = element(
        "target@0",
        "div",
        "card animated",
        vec![],
        vec![declaration("width", "width")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model_with_keyframes(
        root,
        vec![width_rule, custom_rule, animation_rule],
        vec![],
        vec![keyframes("fade", &["opacity"])],
    );
    let target = target(&expand(&source, Some(800.0)).model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "a proven var() animation name is scoped like a literal name: {target:#?}"
    );
}

#[test]
fn boolean_reduced_motion_media_and_animation_none_do_not_invalidate_width() {
    let boolean_media = json!([{
        "query":"(prefers-reduced-motion)",
        "booleanFeatures":["prefers-reduced-motion"]
    }]);
    let mut fading_rule = rule(
        "r2",
        "test",
        json!({"compounds":[class(&["animated"])]}),
        ([0, 1, 0], None, 2, false),
        "animation",
        vec![
            json!({"cssProperty":"animation","value":{"kind":"unresolved","text":"fade 500ms both","reason":"Cannot determine style value locally from built CSS"}}),
        ],
        json!(null),
    );
    fading_rule["when"] = boolean_media.clone();
    let mut none_rule = rule(
        "r3",
        "test",
        json!({"compounds":[class(&["animated"])]}),
        ([0, 1, 0], None, 3, false),
        "animation",
        vec![
            json!({"cssProperty":"animation","value":{"kind":"unresolved","text":"none","reason":"Cannot determine style value locally from built CSS"}}),
        ],
        json!(null),
    );
    none_rule["when"] = boolean_media;

    for (animation_rule, reduced_motion, label) in [
        (
            fading_rule,
            false,
            "false boolean media feature excludes fade",
        ),
        (
            none_rule,
            true,
            "animation:none is not an animation even when the media matches",
        ),
    ] {
        let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
        let target_node = element(
            "target@0",
            "div",
            "card animated",
            vec![],
            vec![declaration("width", "width")],
        );
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let source = model_with_keyframes(
            root,
            vec![width_rule, animation_rule],
            vec![],
            vec![keyframes("fade", &["width"])],
        );
        let media = MediaEnvironment {
            prefers_reduced_motion: if reduced_motion {
                sm::MediaReducedMotion::Reduce
            } else {
                sm::MediaReducedMotion::NoPreference
            },
            ..MediaEnvironment::default()
        };
        let target = target(&expand_with_media(&source, Some(800.0), false, media).model);
        assert!(
            matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
            "{label}: {target:#?}"
        );
    }
}

#[test]
fn observer_uncertain_animation_only_invalidates_properties_in_candidate_keyframes() {
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let opacity_rule = rule(
        "r2",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "opacity",
        vec![json!({"cssProperty":"opacity","value":{"kind":"number","value":0.8}})],
        json!(null),
    );
    let animation_rule = rule(
        "r3",
        "test",
        json!({"compounds":[{"classes":["animated"],"pseudoClasses":[{"name":"not","selectors":[{"compounds":[{"attributes":[{"name":"no-intersect"}]}]}]}]}]}),
        ([0, 1, 0], None, 3, false),
        "animation",
        vec![
            json!({"cssProperty":"animation","value":{"kind":"unresolved","text":"fade 500ms both","reason":"Cannot determine style value locally from built CSS"}}),
        ],
        json!(null),
    );
    let mut target_node = element(
        "target@0",
        "div",
        "card animated",
        vec![],
        vec![
            declaration("width", "width"),
            declaration("opacity", "opacity"),
        ],
    );
    target_node["props"]["no-intersect"] = json!({"kind":"literal","value":true});
    target_node["props"]["data-dui-measurement"] = json!({"kind":"literal","value":"unresolved"});
    target_node["props"]["data-dui-measurement-reads"] =
        json!({"kind":"literal","value":"IntersectionObserver"});
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model_with_keyframes(
        root,
        vec![width_rule, opacity_rule, animation_rule],
        vec![],
        vec![keyframes("fade", &["opacity"])],
    );
    let target = target(&expand_with_execution(&source, Some(800.0), true).model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "observer uncertainty is scoped to the keyframes' animated properties: {target:#?}"
    );
    assert!(
        matches!(opacity(&target), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"),
        "opacity remains inside the uncertain animation's keyframes: {target:#?}"
    );
}

#[test]
fn unresolved_intersection_observer_measurement_degrades_execution_animation_evidence() {
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let animation_rule = rule(
        "r2",
        "test",
        json!({"compounds":[{"classes":["animated"],"pseudoClasses":[{"name":"not","selectors":[{"compounds":[{"attributes":[{"name":"no-intersect"}]}]}]}]}]}),
        ([0, 1, 0], None, 2, false),
        "animation",
        vec![
            json!({"cssProperty":"animation","value":{"kind":"unresolved","text":"fade 500ms both","reason":"Cannot determine style value locally from built CSS"}}),
        ],
        json!(null),
    );
    let mut target_node = element(
        "target@0",
        "div",
        "card animated",
        vec![],
        vec![declaration("width", "width")],
    );
    target_node["props"]["no-intersect"] = json!({"kind":"literal","value":true});
    target_node["props"]["data-dui-measurement"] = json!({"kind":"literal","value":"unresolved"});
    target_node["props"]["data-dui-measurement-reads"] =
        json!({"kind":"literal","value":"IntersectionObserver"});
    let mut active_node = target_node.clone();
    active_node["props"]
        .as_object_mut()
        .expect("props")
        .remove("no-intersect");
    let active = model_with_keyframes(
        element("root@0", "section", "shell", vec![active_node], vec![]),
        vec![width_rule.clone(), animation_rule.clone()],
        vec![],
        vec![keyframes("fade", &["width"])],
    );
    let before_callback = |source| {
        let options = ExpandOptions {
            component: "root".into(),
            values: InputValues::default(),
            viewport: Some(Viewport {
                width: 800.,
                height: Some(844.),
                initial_font_size: 16.,
                color_scheme: None,
                media: MediaEnvironment::default(),
            }),
            root_font_size: None,
            settled_execution: true,
            proven_container_inline_sizes: Default::default(),
        };
        target(
            &dui_expand::expand_for_layout_feedback(source, &options)
                .expect("feedback")
                .model,
        )
    };
    assert!(matches!(
        width(&before_callback(&active)),
        Some(sm::StyleValue::Unresolved { .. })
    ));
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model_with_keyframes(
        root,
        vec![width_rule, animation_rule],
        vec![],
        vec![keyframes("fade", &["width"])],
    );
    let static_target = target(&expand_with_execution(&source, Some(800.0), false).model);
    assert!(
        matches!(width(&static_target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "static expansion is not affected by execution measurement evidence: {static_target:#?}"
    );
    assert!(
        matches!(width(&before_callback(&source)),Some(sm::StyleValue::Length {value,..}) if *value==42.)
    );
    let executed_target = target(&expand_with_execution(&source, Some(800.0), true).model);
    assert!(
        matches!(width(&executed_target), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"),
        "undelivered IntersectionObserver state makes animation applicability unproven: {executed_target:#?}"
    );
}

#[test]
fn unresolved_intersection_observer_measurement_does_not_reopen_unmatched_animation_rules() {
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let animation_rule = rule(
        "r2",
        "test",
        json!({"compounds":[{"classes":["animated"],"pseudoClasses":[{"name":"not","selectors":[{"compounds":[{"attributes":[{"name":"no-intersect"}]}]}]}]}]}),
        ([0, 1, 0], None, 2, false),
        "animation",
        vec![
            json!({"cssProperty":"animation","value":{"kind":"unresolved","text":"fade 500ms both","reason":"Cannot determine style value locally from built CSS"}}),
        ],
        json!(null),
    );
    let mut target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("width", "width")],
    );
    target_node["props"]["data-dui-measurement"] = json!({"kind":"literal","value":"unresolved"});
    target_node["props"]["data-dui-measurement-reads"] =
        json!({"kind":"literal","value":"IntersectionObserver"});
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![width_rule, animation_rule], vec![]);
    let target = target(&expand_with_execution(&source, Some(800.0), true).model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "uncertain observer delivery must not reopen unrelated class evidence: {target:#?}"
    );
}

#[test]
fn border_none_computes_uniform_and_side_widths_to_zero() {
    let target = border_computation_case(
        vec![parsed_css_rule("r-border", 1, "border", "none")],
        vec![declaration("borderWidth", "border-width")],
    );
    for property in [
        sm::StyleProperty::BorderWidth,
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert_border_width_px(&target, property, 0.0);
    }
}

#[test]
fn border_one_px_solid_keeps_uniform_and_side_widths() {
    let target = border_computation_case(
        vec![parsed_css_rule("r-border", 1, "border", "1px solid")],
        vec![declaration("borderWidth", "border-width")],
    );
    for property in [
        sm::StyleProperty::BorderWidth,
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert_border_width_px(&target, property, 1.0);
    }
}

#[test]
fn custom_property_border_width_keyword_computes_with_the_border_style() {
    let custom = custom_rule(
        "r1-custom",
        "shell",
        1,
        false,
        None,
        "--border-width",
        json!({"kind":"keyword","value":"medium"}),
    );
    let target = border_computation_case(
        vec![
            custom,
            parsed_css_rule("r2-style", 2, "border-style", "solid"),
            parsed_css_rule("r3-width", 3, "border-width", "var(--border-width)"),
        ],
        vec![],
    );
    for property in [
        sm::StyleProperty::BorderWidth,
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert_border_width_px(&target, property, 3.0);
    }
}

#[test]
fn thick_border_width_computes_to_zero_when_border_style_is_none_or_hidden() {
    for border_style in ["none", "hidden"] {
        let target = border_computation_case(
            vec![
                parsed_css_rule("r-style", 1, "border-style", border_style),
                parsed_css_rule("r-width", 2, "border-width", "thick"),
            ],
            vec![declaration("borderWidth", "border-width")],
        );
        for property in [
            sm::StyleProperty::BorderWidth,
            sm::StyleProperty::BorderTopWidth,
            sm::StyleProperty::BorderRightWidth,
            sm::StyleProperty::BorderBottomWidth,
            sm::StyleProperty::BorderLeftWidth,
        ] {
            assert_border_width_px(&target, property, 0.0);
        }
    }
}

#[test]
fn border_medium_solid_computes_the_shorthand_keyword_width() {
    let target = border_computation_case(
        vec![parsed_css_rule("r-border", 1, "border", "medium solid")],
        vec![declaration("borderWidth", "border-width")],
    );
    for property in [
        sm::StyleProperty::BorderWidth,
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert_border_width_px(&target, property, 3.0);
    }
}

#[test]
fn extracted_inline_border_width_keyword_computes_with_the_winning_style() {
    let mut inline_style = Vec::new();
    for property in [
        "borderStyle",
        "borderTopStyle",
        "borderRightStyle",
        "borderBottomStyle",
        "borderLeftStyle",
    ] {
        inline_style.push(json!({
            "property":property,
            "value":{"kind":"keyword","value":"solid"},
            "from":{"syntax":"inline","text":"border-style: solid;","location":location()},
        }));
    }
    for property in [
        "borderWidth",
        "borderTopWidth",
        "borderRightWidth",
        "borderBottomWidth",
        "borderLeftWidth",
    ] {
        inline_style.push(json!({
            "property":property,
            "value":{"kind":"unresolved","text":"medium","reason":"CSS value has no neutral typed representation for this property"},
            "from":{"syntax":"inline","text":"border-width: medium;","location":location()},
        }));
    }
    let target_node = element("target@0", "span", "", vec![], inline_style);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let width = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let expanded = expand(&model(root, vec![width], vec![]), Some(800.0));
    let target = target(&expanded.model);
    for property in [
        sm::StyleProperty::BorderWidth,
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert_border_width_px(&target, property, 3.0);
    }
}

#[test]
fn border_width_keywords_compute_per_side_when_the_style_is_visible() {
    let target = border_computation_case(
        vec![
            parsed_css_rule("r-style", 1, "border-style", "solid"),
            parsed_css_rule("r-width", 2, "border-width", "thin medium thick 1px"),
        ],
        vec![],
    );
    for (property, expected) in [
        (sm::StyleProperty::BorderTopWidth, 1.0),
        (sm::StyleProperty::BorderRightWidth, 3.0),
        (sm::StyleProperty::BorderBottomWidth, 5.0),
        (sm::StyleProperty::BorderLeftWidth, 1.0),
    ] {
        assert_border_width_px(&target, property, expected);
    }
}

#[test]
fn border_width_computation_uses_each_side_style() {
    let target = border_computation_case(
        vec![
            parsed_css_rule("r-style", 2, "border-style", "none solid none solid"),
            parsed_css_rule("r-width", 1, "border-width", "medium"),
        ],
        vec![],
    );
    for (property, expected) in [
        (sm::StyleProperty::BorderTopWidth, 0.0),
        (sm::StyleProperty::BorderRightWidth, 3.0),
        (sm::StyleProperty::BorderBottomWidth, 0.0),
        (sm::StyleProperty::BorderLeftWidth, 3.0),
    ] {
        assert_border_width_px(&target, property, expected);
    }
    assert!(
        matches!(border_width_value(&target, sm::StyleProperty::BorderWidth), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "constituent border widths do not compute to one uniform value"),
        "the uniform shorthand must not invent one width when computed side widths differ: {target:#?}"
    );
}

#[test]
fn unresolved_border_style_keeps_keyword_width_unresolved() {
    let mut style_rule = parsed_css_rule("r-style", 1, "border-style", "solid");
    for longhand in style_rule["declarations"][0]["longhands"]
        .as_array_mut()
        .expect("longhands")
    {
        longhand["value"] = json!({
            "kind":"unresolved",
            "text":"border-style:unsupported",
            "reason":"Cannot determine style value locally from built CSS"
        });
    }
    let target = border_computation_case(
        vec![
            style_rule,
            parsed_css_rule("r-width", 2, "border-width", "medium"),
        ],
        vec![],
    );
    for property in [
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert!(
            matches!(border_width_value(&target, property), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "Cannot prove the border style needed to compute the border width"),
            "expected {property:?} to stay unresolved for an unknown style: {target:#?}"
        );
    }
}

#[test]
fn opaque_border_shorthand_keeps_width_unresolved_when_its_style_is_unknown() {
    let mut target_node = element("target@0", "div", "card maybe", vec![], vec![]);
    target_node["classEvidence"] = json!({
        "closed":true,
        "classes":[
            {"name":"card","presence":"present","sources":[]},
            {"name":"maybe","presence":"maybe","sources":[]}
        ],
    });
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let custom = custom_rule(
        "r0-custom",
        "maybe",
        0,
        false,
        None,
        "--border",
        json!({"kind":"keyword","value":"solid"}),
    );
    let mut source = model(
        root,
        vec![
            parsed_css_rule("r-border", 1, "border", "var(--border)"),
            parsed_css_rule("r-width", 2, "border-width", "medium"),
            custom,
        ],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    for property in [
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert!(
            matches!(border_width_value(&target, property), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "Cannot prove the border style needed to compute the border width"),
            "expected {property:?} to stay unresolved when an opaque border shorthand can control the style: {target:#?}"
        );
    }
}

#[test]
fn border_width_computes_to_zero_when_the_same_side_style_is_none() {
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![
            direct_declaration(
                "borderRightWidth",
                json!({"kind":"length","value":1.0,"unit":"px"}),
                "border-right-width:1px;",
            ),
            direct_declaration(
                "borderRightStyle",
                json!({"kind":"keyword","value":"none"}),
                "border-right-style:none;",
            ),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(
            root,
            vec![width_rule(
                "r-unused",
                json!({"compounds":[class(&["unused"])]}),
                1,
                42.0,
            )],
            vec![],
        ),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let width = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::BorderRightWidth)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(width, Some(sm::StyleValue::Length { value, unit: sm::LengthUnit::Px }) if *value == 0.0),
        "{target:#?}"
    );
}

fn text_align_rule(id: &str, class_name: &str, order: u32, value: &str) -> Value {
    rule(
        id,
        "test",
        json!({"compounds":[class(&[class_name])]}),
        ([0, 1, 0], None, order, false),
        "text-align",
        vec![json!({"cssProperty":"text-align","value":{"kind":"keyword","value":value}})],
        json!(null),
    )
}

fn text_align_match_parent_case(rules: Vec<Value>, root_style: Vec<Value>) -> sm::Element {
    let child = element("child@0", "li", "child", vec![], vec![]);
    let mut root = element("root@0", "section", "shell", vec![child], vec![]);
    root["style"] = json!(root_style);
    let expanded = expand(&model(root, rules, vec![]), Some(800.0));
    nested_target(&expanded.model, &[0])
}

fn text_align_value(element: &sm::Element) -> Option<&sm::StyleValue> {
    element
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::TextAlign)
        .map(|declaration| &declaration.value)
}

#[test]
fn text_align_match_parent_uses_a_centered_parent_computed_value() {
    let child = text_align_match_parent_case(
        vec![
            text_align_rule("r1", "shell", 1, "center"),
            text_align_rule("r2", "child", 2, "match-parent"),
        ],
        vec![],
    );
    assert!(
        matches!(text_align_value(&child), Some(sm::StyleValue::Keyword { value }) if value == "center"),
        "{child:#?}"
    );
}

#[test]
fn text_align_match_parent_maps_start_through_ltr_direction_to_left() {
    let child = text_align_match_parent_case(
        vec![text_align_rule("r1", "child", 1, "match-parent")],
        vec![
            direct_declaration(
                "writingDirection",
                json!({"kind":"keyword","value":"ltr"}),
                "direction:ltr;",
            ),
            direct_declaration(
                "textAlign",
                json!({"kind":"keyword","value":"start"}),
                "text-align:start;",
            ),
        ],
    );
    assert!(
        matches!(text_align_value(&child), Some(sm::StyleValue::Keyword { value }) if value == "left"),
        "{child:#?}"
    );
}

fn ltr_start_root_style() -> Vec<Value> {
    vec![
        direct_declaration(
            "writingDirection",
            json!({"kind":"keyword","value":"ltr"}),
            "direction:ltr;",
        ),
        direct_declaration(
            "textAlign",
            json!({"kind":"keyword","value":"start"}),
            "text-align:start;",
        ),
    ]
}

#[test]
fn prefixed_match_parent_computes_like_match_parent() {
    let child = text_align_match_parent_case(
        vec![text_align_rule("r1", "child", 1, "-webkit-match-parent")],
        ltr_start_root_style(),
    );
    assert!(
        matches!(text_align_value(&child), Some(sm::StyleValue::Keyword { value }) if value == "left"),
        "{child:#?}"
    );
}

#[test]
fn an_unrepresentable_text_align_winner_never_falls_back_to_a_concrete_value() {
    let child = text_align_match_parent_case(
        vec![text_align_rule("r1", "child", 1, "-x-unmodeled-alignment")],
        ltr_start_root_style(),
    );
    let Some(sm::StyleValue::Unresolved { text, reason, .. }) = text_align_value(&child) else {
        panic!("the unrepresentable inherited winner must remain unresolved: {child:#?}")
    };
    assert_eq!(text.as_str(), "text-align:x");
    assert_eq!(
        reason.as_str(),
        "the winning built-CSS text-align keyword `-x-unmodeled-alignment` for `text-align` is outside the union model vocabulary of `textAlign`"
    );
}

#[test]
fn text_align_match_parent_maps_start_through_rtl_direction_to_right() {
    let child = text_align_match_parent_case(
        vec![text_align_rule("r1", "child", 1, "match-parent")],
        vec![
            direct_declaration(
                "writingDirection",
                json!({"kind":"keyword","value":"rtl"}),
                "direction:rtl;",
            ),
            direct_declaration(
                "textAlign",
                json!({"kind":"keyword","value":"start"}),
                "text-align:start;",
            ),
        ],
    );
    assert!(
        matches!(text_align_value(&child), Some(sm::StyleValue::Keyword { value }) if value == "right"),
        "{child:#?}"
    );
}

#[test]
fn text_align_match_parent_uses_static_document_initial_alignment() {
    let child = element("child@0", "li", "child", vec![], vec![]);
    let section = element("section@0", "section", "shell", vec![child], vec![]);
    let fragment =
        json!({"kind":"fragment","id":"fragment@0","children":[section],"location":location()});
    let mut source = model(
        fragment,
        vec![width_rule(
            "r1",
            json!({"compounds":[class(&["unused"])]}),
            1,
            1.0,
        )],
        vec![],
    );
    source.document_style = serde_json::from_value(json!({
        "mountAncestors":[
            {"tag":"html","closed":true,"classes":[],"attributes":{"dir":"ltr"},"location":location()},
            {"tag":"body","closed":true,"classes":[],"attributes":{},"location":location()}
        ]
    }))
    .expect("document style");
    let expanded = expand(&source, Some(800.0));
    let child = nested_target(&expanded.model, &[0]);
    assert!(
        matches!(text_align_value(&child), Some(sm::StyleValue::Keyword { value }) if value == "start"),
        "{child:#?}"
    );
}

#[test]
fn text_align_match_parent_is_unresolved_when_the_parent_direction_is_unproven() {
    let child = text_align_match_parent_case(
        vec![text_align_rule("r1", "child", 1, "match-parent")],
        vec![
            direct_declaration(
                "writingDirection",
                json!({"kind":"unresolved","text":"var(--direction)","reason":"test uncertainty"}),
                "direction:var(--direction);",
            ),
            direct_declaration(
                "textAlign",
                json!({"kind":"keyword","value":"start"}),
                "text-align:start;",
            ),
        ],
    );
    assert!(
        matches!(text_align_value(&child), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "Cannot prove the parent computed value for text-align: match-parent"),
        "{child:#?}"
    );
}

#[test]
fn text_align_match_parent_is_unresolved_when_the_parent_value_is_unproven() {
    let child = text_align_match_parent_case(
        vec![text_align_rule("r1", "child", 1, "match-parent")],
        vec![direct_declaration(
            "textAlign",
            json!({"kind":"unresolved","text":"var(--align)","reason":"test uncertainty"}),
            "text-align:var(--align);",
        )],
    );
    assert!(
        matches!(text_align_value(&child), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "Cannot prove the parent computed value for text-align: match-parent"),
        "{child:#?}"
    );
}

fn table_text_align_case(table_style: Vec<Value>) -> sm::Element {
    let th = element("th@0", "th", "cell", vec![], vec![]);
    let tr = element("tr@0", "tr", "row", vec![th], vec![]);
    let mut table = element("table@0", "table", "table", vec![tr], vec![]);
    table["style"] = json!(table_style);
    let mut source = model(
        table,
        vec![width_rule(
            "r1",
            json!({"compounds":[class(&["unused"])]}),
            1,
            1.0,
        )],
        vec![],
    );
    source.document_style = serde_json::from_value(json!({
        "mountAncestors":[
            {"tag":"html","closed":true,"classes":[],"attributes":{},"location":location()},
            {"tag":"body","closed":true,"classes":[],"attributes":{},"location":location()}
        ]
    }))
    .expect("document style");
    let expanded = expand(&source, Some(800.0));
    nested_target(&expanded.model, &[0, 0])
}

#[test]
fn th_user_agent_center_applies_only_when_the_parent_alignment_is_initial() {
    let th = table_text_align_case(vec![]);
    let values = th
        .style
        .iter()
        .filter(|declaration| declaration.property == sm::StyleProperty::TextAlign)
        .collect::<Vec<_>>();
    assert_eq!(values.len(), 1, "{th:#?}");
    assert!(
        matches!(values[0].value, sm::StyleValue::Keyword { ref value } if value == "center"),
        "{th:#?}"
    );

    let th = table_text_align_case(vec![direct_declaration(
        "textAlign",
        json!({"kind":"keyword","value":"left"}),
        "text-align:left;",
    )]);
    let values = th
        .style
        .iter()
        .filter(|declaration| declaration.property == sm::StyleProperty::TextAlign)
        .collect::<Vec<_>>();
    assert_eq!(values.len(), 1, "{th:#?}");
    assert!(
        matches!(values[0].value, sm::StyleValue::Keyword { ref value } if value == "left"),
        "{th:#?}"
    );
}

#[test]
fn important_custom_property_layer_order_is_reversed() {
    let important = custom_rule(
        "r1",
        "card",
        1,
        true,
        Some("base"),
        "--x",
        json!({"kind":"length","value":6.0,"unit":"px"}),
    );
    let normal = custom_rule(
        "r2",
        "card",
        2,
        false,
        Some("utilities"),
        "--x",
        json!({"kind":"length","value":12.0,"unit":"px"}),
    );
    let width_rule = var_width_rule("r3", 3, "var(--x)");
    let (_, target) = custom_width_case(vec![important, normal, width_rule]);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 6.0),
        "{target:#?}"
    );
}

fn svg_text_case(svg_style: Vec<Value>, rules: Vec<Value>) -> dui_expand::ExpandedModel {
    let tspan = element("tspan@0", "tspan", "", vec![], vec![]);
    let text_path = element("textpath@0", "textpath", "", vec![], vec![]);
    let text = element("text@0", "text", "", vec![tspan, text_path], vec![]);
    let svg = element("svg@0", "svg", "chart", vec![text], svg_style);
    let root = element("root@0", "section", "shell", vec![svg], vec![]);
    let mut all_rules = vec![width_rule(
        "r-unused",
        json!({"compounds":[class(&["unused"])]}),
        1,
        42.0,
    )];
    all_rules.extend(rules);
    let mut source = model(root, all_rules, vec![]);
    source.extractor.name = "dui-test-components".into();
    source
        .built_css_cascade
        .as_mut()
        .expect("test cascade")
        .support_baseline = Some(sm::BuiltCssSupportBaseline {
        engine: sm::BuiltCssSupportEngine::Chromium,
        data_version: "test".into(),
    });
    expand(&source, Some(800.0))
}

fn style_value(element: &sm::Element, property: sm::StyleProperty) -> Option<&sm::StyleValue> {
    element
        .style
        .iter()
        .find(|declaration| declaration.property == property)
        .map(|declaration| &declaration.value)
}

fn assert_keyword(element: &sm::Element, property: sm::StyleProperty, expected: &str) {
    assert!(
        matches!(style_value(element, property), Some(sm::StyleValue::Keyword { value }) if value == expected),
        "{property:?} must be {expected}: {element:#?}"
    );
}

#[test]
fn svg_text_uses_the_user_agent_text_defaults() {
    let expanded = svg_text_case(vec![], vec![]);
    let text = nested_target(&expanded.model, &[0, 0]);
    assert_keyword(&text, sm::StyleProperty::Display, "block");
    assert_keyword(&text, sm::StyleProperty::WhiteSpace, "nowrap");

    let tspan = nested_target(&expanded.model, &[0, 0, 0]);
    assert_keyword(&tspan, sm::StyleProperty::WhiteSpace, "nowrap");
    let text_path = nested_target(&expanded.model, &[0, 0, 1]);
    assert_keyword(&text_path, sm::StyleProperty::WhiteSpace, "nowrap");
}

#[test]
fn author_white_space_on_svg_text_overrides_the_user_agent_default() {
    let author = rule(
        "r1",
        "text",
        json!({"compounds":[{"tag":"text"}]}),
        ([0, 0, 1], None, 1, false),
        "white-space",
        vec![json!({"cssProperty":"white-space","value":{"kind":"keyword","value":"pre-wrap"}})],
        json!(null),
    );
    let expanded = svg_text_case(vec![], vec![author]);
    let text = nested_target(&expanded.model, &[0, 0]);
    assert_keyword(&text, sm::StyleProperty::WhiteSpace, "pre-wrap");
    let tspan = nested_target(&expanded.model, &[0, 0, 0]);
    assert_keyword(&tspan, sm::StyleProperty::WhiteSpace, "pre-wrap");
    let text_path = nested_target(&expanded.model, &[0, 0, 1]);
    assert_keyword(&text_path, sm::StyleProperty::WhiteSpace, "pre-wrap");
}

#[test]
fn inherited_author_white_space_does_not_override_svg_text_user_agent_default() {
    let svg_style = vec![direct_declaration(
        "whiteSpace",
        json!({"kind":"keyword","value":"pre-wrap"}),
        "white-space:pre-wrap;",
    )];
    let expanded = svg_text_case(svg_style, vec![]);
    let text = nested_target(&expanded.model, &[0, 0]);
    assert_keyword(&text, sm::StyleProperty::WhiteSpace, "nowrap");
    let tspan = nested_target(&expanded.model, &[0, 0, 0]);
    assert_keyword(&tspan, sm::StyleProperty::WhiteSpace, "nowrap");
}

#[test]
fn non_root_svg_uses_the_svg_user_agent_overflow() {
    let target_node = element("target@0", "svg", "", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        vec![width_rule(
            "r1",
            json!({"compounds":[class(&["unused"])]}),
            1,
            42.0,
        )],
        vec![],
    );
    source.extractor.name = "dui-lang-typescript".into();
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    for property in [sm::StyleProperty::OverflowX, sm::StyleProperty::OverflowY] {
        let value = target
            .style
            .iter()
            .find(|declaration| declaration.property == property)
            .map(|declaration| &declaration.value);
        assert!(
            matches!(value, Some(sm::StyleValue::Keyword { value }) if value == "hidden"),
            "{property:?} {target:#?}"
        );
    }
}

#[test]
fn substituted_backdrop_filter_blur_uses_its_length_operand() {
    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--blur",
        json!({"kind":"length","value":16.0,"unit":"px"}),
    );
    let filter = rule(
        "r2",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "backdrop-filter",
        vec![
            json!({"cssProperty":"backdrop-filter","value":{"kind":"unresolved","text":"blur(var(--blur))","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    let target_decl = declaration("backdropBlur", "backdrop-filter");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![custom, filter], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let blur = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::BackdropBlur)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(blur, Some(sm::StyleValue::Length { value, unit: sm::LengthUnit::Px }) if *value == 16.0),
        "{target:#?}"
    );
}

#[test]
fn trailing_important_is_not_part_of_a_substituted_declaration_value() {
    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--x",
        json!({"kind":"length","value":12.0,"unit":"px"}),
    );
    let mut width_rule = var_width_rule("r2", 2, "var(--x) !important");
    width_rule["important"] = json!(true);
    width_rule["declarations"][0]["important"] = json!(true);
    let (_, target) = custom_width_case(vec![custom, width_rule]);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 12.0),
        "{target:#?}"
    );
}

#[test]
fn empty_custom_property_substitution_invalidates_height_to_auto() {
    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--empty",
        json!({"kind":"unresolved","text":"/**/","reason":"Cannot determine style value locally from built CSS"}),
    );
    let height_rule = rule(
        "r2",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "height",
        vec![
            json!({"cssProperty":"height","value":{"kind":"unresolved","text":"var(--empty)","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    let target_decl = declaration("height", "height");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![custom, height_rule], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let height = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Height)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(height, Some(sm::StyleValue::Keyword { value }) if value == "auto"),
        "{target:#?}"
    );
}

#[test]
fn var_fallback_chains_and_cycles_are_resolved() {
    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--x",
        json!({"kind":"length","value":12.0,"unit":"px"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--missing, var(--x, 8px))");
    let (_, target) = custom_width_case(vec![custom.clone(), width_rule]);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 12.0),
        "{target:#?}"
    );

    let width_rule = var_width_rule("r2", 2, "var(--missing, var(--missing-too, 8px))");
    let (_, target) = custom_width_case(vec![custom, width_rule]);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 8.0),
        "{target:#?}"
    );

    let a = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--a",
        json!({"kind":"unresolved","text":"var(--b)","reason":"CSS custom property depends on the element cascade environment"}),
    );
    let b = custom_rule(
        "r2",
        "shell",
        2,
        false,
        None,
        "--b",
        json!({"kind":"unresolved","text":"var(--a)","reason":"CSS custom property depends on the element cascade environment"}),
    );
    let width_rule = var_width_rule("r3", 3, "var(--a, 9px)");
    let (_, target) = custom_width_case(vec![a, b, width_rule]);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 9.0),
        "{target:#?}"
    );
}

fn pending_border_rule(id: &str, order: u32, text: &str) -> Value {
    let longhands = ["top", "right", "bottom", "left"]
        .into_iter()
        .flat_map(|side| {
            ["width", "style", "color"].map(move |part| {
                json!({"cssProperty":format!("border-{side}-{part}"),"value":{"kind":"unresolved","text":text,"reason":"CSS custom property substitution is required before shorthand decomposition"}})
            })
        })
        .collect::<Vec<_>>();
    let mut rule = rule(
        id,
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, order, false),
        "border",
        longhands,
        json!(null),
    );
    rule["declarations"][0]["from"]["text"] = json!(format!("border:{text};"));
    rule
}

fn border_target_style() -> Vec<Value> {
    vec![
        declaration("borderTopWidth", "border-top-width"),
        declaration("borderTopStyle", "border-top-style"),
        declaration("borderTopColor", "border-top-color"),
    ]
}

fn border_case(rules: Vec<Value>) -> (dui_expand::ExpandedModel, sm::Element) {
    let target_node = element("target@0", "div", "card", vec![], border_target_style());
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    (expanded, target)
}

fn border_value(target: &sm::Element, property: sm::StyleProperty) -> Option<&sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == property)
        .map(|declaration| &declaration.value)
}

fn pending_shorthand_rule(
    id: &str,
    order: u32,
    css_property: &str,
    text: &str,
    targets: &[&str],
) -> Value {
    let longhands = targets
        .iter()
        .map(|target| {
            json!({"cssProperty":target,"value":{"kind":"unresolved","text":text,"reason":"CSS custom property substitution is required before shorthand decomposition"}})
        })
        .collect::<Vec<_>>();
    let mut rule = rule(
        id,
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, order, false),
        css_property,
        longhands,
        json!(null),
    );
    rule["declarations"][0]["from"]["text"] = json!(format!("{css_property}:{text};"));
    rule
}

fn proven_root_font(source: &mut sm::SourceModel, value: f64) {
    source.document_style = Some(sm::DocumentStyle {
        root: Some(sm::DocumentElementStyle {
            style: vec![sm::StyleDeclaration {
                important: None,
                property: sm::StyleProperty::FontSize,
                value: sm::StyleValue::Length {
                    value,
                    unit: sm::LengthUnit::Px,
                },
                when: None,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from: sm::StyleSource {
                    syntax: sm::StyleSyntax::Stylesheet,
                    text: format!("font-size:{value}px"),
                    location: sm::Location {
                        file: "src/test.tsx".into(),
                        line: 1,
                        column: 1,
                        start: 0,
                        end: 1,
                    },
                },
            }],
        }),
        ..Default::default()
    });
}

fn calc_shorthand_case(rules: Vec<Value>) -> sm::Element {
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![
            declaration("rowGap", "row-gap"),
            declaration("columnGap", "column-gap"),
            declaration("paddingStart", "padding-inline-start"),
            declaration("paddingEnd", "padding-inline-end"),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, rules, vec![]);
    proven_root_font(&mut source, 13.0);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    target(&expanded.model)
}

#[test]
fn calc_var_shorthand_evaluates_lengths_before_decomposition() {
    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--s",
        json!({"kind":"length","value":0.25,"unit":"rem"}),
    );
    let gap = pending_shorthand_rule(
        "r2",
        2,
        "gap",
        "calc(var(--s) * 2)",
        &["row-gap", "column-gap"],
    );
    let padding = pending_shorthand_rule(
        "r3",
        3,
        "padding-inline",
        "calc(var(--s) * 4)",
        &["padding-inline-start", "padding-inline-end"],
    );
    let target = calc_shorthand_case(vec![custom, gap, padding]);
    for property in [sm::StyleProperty::RowGap, sm::StyleProperty::ColumnGap] {
        assert!(
            matches!(border_value(&target, property), Some(sm::StyleValue::Length { value, unit }) if (*value - 6.5).abs() < 0.000001 && *unit == sm::LengthUnit::Px),
            "{property:?}: {target:#?}"
        );
    }
    for property in [
        sm::StyleProperty::PaddingStart,
        sm::StyleProperty::PaddingEnd,
    ] {
        assert!(
            matches!(border_value(&target, property), Some(sm::StyleValue::Length { value, unit }) if (*value - 13.0).abs() < 0.000001 && *unit == sm::LengthUnit::Px),
            "{property:?}: {target:#?}"
        );
    }
}

fn font_shorthand_case(rules: Vec<Value>) -> sm::Element {
    let target_node = element(
        "target@0",
        "strong",
        "card",
        vec![],
        vec![
            declaration("fontWeight", "font-weight"),
            declaration("fontSize", "font-size"),
            declaration("lineHeight", "line-height"),
            declaration("fontFamily", "font-family"),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, rules, vec![]);
    proven_root_font(&mut source, 13.0);
    let expanded = expand(&source, Some(800.0));
    target(&expanded.model)
}

#[test]
fn font_var_shorthand_preserves_size_line_height_pair() {
    let size = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--text-body",
        json!({"kind":"length","value":0.875,"unit":"rem"}),
    );
    let family = custom_rule(
        "r2",
        "shell",
        2,
        false,
        None,
        "--font-mono",
        json!({"kind":"keyword","value":"monospace"}),
    );
    let font = pending_shorthand_rule(
        "r3",
        3,
        "font",
        "600 var(--text-body)/1.4 var(--font-mono)",
        &[
            "font-style",
            "font-weight",
            "font-size",
            "line-height",
            "font-family",
        ],
    );
    let target = font_shorthand_case(vec![size, family, font]);
    assert!(
        matches!(border_value(&target, sm::StyleProperty::LineHeight), Some(sm::StyleValue::Number { value }) if (*value - 1.4).abs() < 0.000001),
        "{target:#?}"
    );
    assert!(
        matches!(border_value(&target, sm::StyleProperty::FontSize), Some(sm::StyleValue::Length { value, unit }) if (*value - 0.875).abs() < 0.000001 && *unit == sm::LengthUnit::Rem),
        "{target:#?}"
    );
}

fn custom_length_substitution_case(
    model_property: &str,
    css_property: &str,
    value_text: &str,
    custom_values: Vec<(&str, &str)>,
) -> sm::Element {
    let target_decl = declaration(model_property, css_property);
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut rules = Vec::new();
    for (index, (name, raw)) in custom_values.iter().enumerate() {
        rules.push(custom_rule(
            &format!("r-custom-{index}"),
            "shell",
            index as u32 + 1,
            false,
            None,
            name,
            json!({"kind":"unresolved","text":raw,"reason":"Cannot determine style value locally from built CSS"}),
        ));
    }
    rules.push(var_value_rule(
        "r-value",
        rules.len() as u32 + 1,
        css_property,
        value_text,
    ));
    let source = model(root, rules, vec![]);
    target(&expand(&source, Some(800.0)).model)
}

fn assert_length_expression(target: &sm::Element, property: sm::StyleProperty) {
    let value = style_value(target, property);
    assert!(
        matches!(value, Some(sm::StyleValue::LengthExpression { .. })),
        "{property:?} must be a typed length expression: {target:#?}"
    );
}

#[test]
fn substituted_custom_property_math_becomes_typed_across_length_properties() {
    // `ch` needs layout font metrics, so the calculation cannot compute at
    // computed-value time and the typed expression is what the audit sees.
    let raw = "calc(1.5ch + .75rem + calc(1px * 2))";
    for (model_property, css_property, property) in [
        ("width", "width", sm::StyleProperty::Width),
        ("height", "height", sm::StyleProperty::Height),
        ("top", "top", sm::StyleProperty::Top),
        ("marginTop", "margin-top", sm::StyleProperty::MarginTop),
        (
            "paddingStart",
            "padding-inline-start",
            sm::StyleProperty::PaddingStart,
        ),
        ("rowGap", "row-gap", sm::StyleProperty::RowGap),
        (
            "borderTopLeftRadius",
            "border-top-left-radius",
            sm::StyleProperty::BorderTopLeftRadius,
        ),
        ("fontSize", "font-size", sm::StyleProperty::FontSize),
        ("lineHeight", "line-height", sm::StyleProperty::LineHeight),
    ] {
        let target = custom_length_substitution_case(
            model_property,
            css_property,
            "var(--h)",
            vec![("--h", raw)],
        );
        assert_length_expression(&target, property);
    }
}

#[test]
fn substituted_custom_property_math_survives_box_shorthand_decomposition() {
    let raw = "calc(1.5ch + .75rem + calc(1px * 2))";
    for (model_property, css_property, property) in [
        ("marginTop", "margin", sm::StyleProperty::MarginTop),
        ("paddingStart", "padding", sm::StyleProperty::PaddingStart),
        (
            "borderTopLeftRadius",
            "border-radius",
            sm::StyleProperty::BorderTopLeftRadius,
        ),
    ] {
        let target = custom_length_substitution_case(
            model_property,
            css_property,
            "var(--h)",
            vec![("--h", raw)],
        );
        assert_length_expression(&target, property);
    }
}

#[test]
fn nested_var_inside_substituted_calc_becomes_typed() {
    let target = custom_length_substitution_case(
        "height",
        "height",
        "calc(var(--x) + 1px)",
        vec![("--x", ".75ch")],
    );
    assert_length_expression(&target, sm::StyleProperty::Height);
}

#[test]
fn var_fallback_math_substitution_becomes_typed() {
    let target = custom_length_substitution_case(
        "height",
        "height",
        "var(--missing, calc(1ch + 2px))",
        vec![],
    );
    assert_length_expression(&target, sm::StyleProperty::Height);
}

#[test]
fn invalid_math_substitution_stays_unresolved_with_the_type_error() {
    let target = custom_length_substitution_case(
        "height",
        "height",
        "var(--bad)",
        vec![("--bad", "calc(1px + 2)")],
    );
    let value = style_value(&target, sm::StyleProperty::Height);
    let Some(sm::StyleValue::Unresolved { reason, .. }) = value else {
        panic!("invalid substitution must stay unresolved: {target:#?}");
    };
    assert!(reason.contains("type mismatch"), "{reason}");
}

fn assert_border_spacing_dimensions(
    target: &sm::Element,
    horizontal: (f64, sm::LengthUnit),
    vertical: (f64, sm::LengthUnit),
) {
    let value = style_value(target, sm::StyleProperty::BorderSpacing);
    let Some(sm::StyleValue::BorderSpacing {
        horizontal: x,
        vertical: y,
    }) = value
    else {
        panic!("borderSpacing must be a typed pair: {target:#?}");
    };
    for (node, (expected, unit), axis) in [(x, horizontal, "horizontal"), (y, vertical, "vertical")]
    {
        assert!(
            matches!(
                node,
                sm::LengthExpressionNode::Dimension { value, unit: actual }
                    if (value - expected).abs() < 0.000001 && *actual == unit
            ),
            "{axis}: {node:?}"
        );
    }
}

fn table_target_with_rules(rules: Vec<Value>) -> sm::Element {
    let target_node = element("target@0", "table", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    target(&expanded.model)
}

#[test]
fn table_layout_and_border_spacing_reach_the_expanded_model() {
    let target = table_target_with_rules(vec![
        grid_rule("r1-table-layout", 1, "table-layout", "fixed"),
        grid_rule(
            "r2-border-spacing",
            2,
            "border-spacing",
            "calc(.25rem * .5) 4px",
        ),
    ]);
    assert!(
        matches!(
            style_value(&target, sm::StyleProperty::TableLayout),
            Some(sm::StyleValue::Keyword { value }) if value == "fixed"
        ),
        "{target:#?}"
    );
    // CSS 2.1 §17.6.1: the computed value is two absolute lengths. The root
    // font-size is the proven initial 16px here, so 0.125rem computes to 2px.
    assert_border_spacing_dimensions(
        &target,
        (2.0, sm::LengthUnit::Px),
        (4.0, sm::LengthUnit::Px),
    );
    assert!(
        !target.unmodeled_style.iter().any(|declaration| matches!(
            declaration.css_property.as_str(),
            "table-layout" | "border-spacing"
        )),
        "modeled table properties must not remain unmodeled: {target:#?}"
    );
}

#[test]
fn word_spacing_resolves_built_css_variables_without_a_raw_style_gap() {
    let element = custom_length_substitution_case(
        "wordSpacing",
        "word-spacing",
        "var(--spacing)",
        vec![("--spacing", "-2px")],
    );
    assert!(matches!(
        style_value(&element, sm::StyleProperty::WordSpacing),
        Some(sm::StyleValue::Length { value, unit: sm::LengthUnit::Px }) if *value == -2.
    ));
    assert!(
        !element
            .unmodeled_style
            .iter()
            .any(|d| d.css_property == "word-spacing")
    );
}

#[test]
fn text_shadow_substitutes_custom_properties_and_preserves_current_ink() {
    let target = custom_length_substitution_case(
        "textShadow",
        "text-shadow",
        "var(--shadow)",
        vec![("--shadow", "0 1px red, -2px 4px")],
    );
    let Some(sm::StyleValue::TextShadows { layers }) =
        style_value(&target, sm::StyleProperty::TextShadow)
    else {
        panic!("shadow {:?}", target.style)
    };
    assert_eq!(layers.len(), 2);
    assert_eq!(layers[0].x.value, -2.);
    assert_eq!(layers[0].color, None);
    assert_eq!(layers[1].color.as_deref(), Some("#ff0000"));
    assert!(
        !target
            .unmodeled_style
            .iter()
            .any(|s| s.css_property == "text-shadow")
    );
}

#[test]
fn inherited_text_shadows_freeze_parent_lengths_and_explicit_none_clears_them() {
    let inner = element("inner@0", "span", "inner", vec![], vec![]);
    let clear = element("clear@0", "span", "clear", vec![], vec![]);
    let outer = element("outer@0", "div", "outer", vec![inner, clear], vec![]);
    let root = element("root@0", "section", "shell", vec![outer], vec![]);
    let mut source = model(
        root,
        vec![
            parsed_class_css_rule("r1-font", 1, "outer", "font-size", "20px"),
            parsed_class_css_rule("r2-text", 2, "outer", "text-shadow", "-0.1em 3px .5em"),
            parsed_class_css_rule("r3-font", 3, "inner", "font-size", "12px"),
            parsed_class_css_rule("r4-reset", 4, "clear", "text-shadow", "none"),
        ],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(outer) = &root.children[0] else {
        panic!("outer")
    };
    let sm::Node::Element(inner) = &outer.children[0] else {
        panic!("inner")
    };
    let sm::Node::Element(clear) = &outer.children[1] else {
        panic!("clear")
    };
    for element in [outer, inner] {
        let Some(sm::StyleValue::TextShadows { layers }) =
            style_value(element, sm::StyleProperty::TextShadow)
        else {
            panic!("typed shadows {:?}", element.style)
        };
        assert_eq!(
            layers[0].x,
            sm::Length {
                value: -2.,
                unit: sm::LengthUnit::Px
            }
        );
        assert_eq!(
            layers[0].blur,
            sm::Length {
                value: 10.,
                unit: sm::LengthUnit::Px
            }
        );
    }
    assert!(
        matches!(style_value(clear, sm::StyleProperty::TextShadow),Some(sm::StyleValue::TextShadows{layers}) if layers.is_empty())
    );
}

#[test]
fn text_shadow_css_wide_keywords_respect_inheritance_and_reset() {
    let inner = ["initial", "unset", "inherit"]
        .map(|name| element(&format!("{name}@0"), "span", name, vec![], vec![]));
    let outer = element("outer@0", "div", "outer", inner.into(), vec![]);
    let root = element("root@0", "section", "shell", vec![outer], vec![]);
    let mut source = model(
        root,
        vec![
            parsed_class_css_rule(
                "r1-outer-shadow",
                1,
                "outer",
                "text-shadow",
                "1px 2px #123456",
            ),
            parsed_class_css_rule("r2-initial-shadow", 2, "initial", "text-shadow", "initial"),
            parsed_class_css_rule("r3-unset-shadow", 3, "unset", "text-shadow", "unset"),
            parsed_class_css_rule(
                "r4-inherited-shadow",
                4,
                "inherit",
                "text-shadow",
                "inherit",
            ),
        ],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(outer) = &root.children[0] else {
        panic!("outer")
    };
    for (i, child) in outer.children.iter().enumerate() {
        let sm::Node::Element(child) = child else {
            panic!("child")
        };
        let value = style_value(child, sm::StyleProperty::TextShadow);
        if i == 0 {
            assert!(
                matches!(value,Some(sm::StyleValue::TextShadows{layers}) if layers.is_empty()),
                "{value:?}"
            );
        } else {
            assert_eq!(value, style_value(outer, sm::StyleProperty::TextShadow));
        }
    }
}

#[test]
fn substituted_multi_component_border_spacing_becomes_typed() {
    let target = custom_length_substitution_case(
        "borderSpacing",
        "border-spacing",
        "var(--s) 4px",
        vec![("--s", "calc(.25rem * .5)")],
    );
    // CSS 2.1 §17.6.1: the computed value is two absolute lengths. The root
    // font-size is the proven initial 16px here, so 0.125rem computes to 2px.
    assert_border_spacing_dimensions(
        &target,
        (2.0, sm::LengthUnit::Px),
        (4.0, sm::LengthUnit::Px),
    );
}

#[test]
fn one_component_border_spacing_calc_supplies_both_axes() {
    let target = custom_length_substitution_case(
        "borderSpacing",
        "border-spacing",
        "var(--missing, calc(1em + 2px))",
        vec![],
    );
    let value = style_value(&target, sm::StyleProperty::BorderSpacing);
    let Some(sm::StyleValue::BorderSpacing {
        horizontal,
        vertical,
    }) = value
    else {
        panic!("borderSpacing must be a typed pair: {target:#?}");
    };
    assert_eq!(horizontal, vertical);
    // CSS 2.1 §17.6.1: the computed value is two absolute lengths. The element
    // font-size is the proven initial 16px here, so calc(1em + 2px) is 18px.
    assert!(
        matches!(
            horizontal,
            sm::LengthExpressionNode::Dimension { value, unit: sm::LengthUnit::Px }
                if (value - 18.0).abs() < 0.000001
        ),
        "{horizontal:?}"
    );
}

#[test]
fn border_spacing_computes_to_absolute_lengths_before_inheritance() {
    let inner = element("inner@0", "table", "inner", vec![], vec![]);
    let outer = element("outer@0", "table", "outer", vec![inner], vec![]);
    let root = element("root@0", "section", "shell", vec![outer], vec![]);
    let mut source = model(
        root,
        vec![
            parsed_class_css_rule("r1-font", 1, "outer", "font-size", "20px"),
            parsed_class_css_rule(
                "r2-spacing",
                2,
                "outer",
                "border-spacing",
                "calc(.5em + 2px) 4px",
            ),
            parsed_class_css_rule("r3-inherit", 3, "inner", "border-spacing", "inherit"),
        ],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(outer) = &root.children[0] else {
        panic!("outer")
    };
    assert_border_spacing_dimensions(outer, (12.0, sm::LengthUnit::Px), (4.0, sm::LengthUnit::Px));
    let sm::Node::Element(inner) = &outer.children[0] else {
        panic!("inner")
    };
    assert_border_spacing_dimensions(inner, (12.0, sm::LengthUnit::Px), (4.0, sm::LengthUnit::Px));
}

#[test]
fn negative_border_spacing_calculation_clamps_to_zero() {
    let target = table_target_with_rules(vec![grid_rule(
        "r1-spacing",
        1,
        "border-spacing",
        "calc(2px - 5px) 4px",
    )]);
    assert_border_spacing_dimensions(
        &target,
        (0.0, sm::LengthUnit::Px),
        (4.0, sm::LengthUnit::Px),
    );
}

#[test]
fn calc_var_shorthand_with_unproven_variable_stays_unresolved() {
    let uncertain = uncertain_universal_custom_rule(
        "r1",
        1,
        "--s",
        json!({"kind":"length","value":0.25,"unit":"rem"}),
    );
    let gap = pending_shorthand_rule(
        "r2",
        2,
        "gap",
        "calc(var(--s) * 2)",
        &["row-gap", "column-gap"],
    );
    let target = calc_shorthand_case(vec![uncertain, gap]);
    for property in [sm::StyleProperty::RowGap, sm::StyleProperty::ColumnGap] {
        assert!(
            matches!(border_value(&target, property), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS custom property substitution is required before shorthand decomposition"),
            "{property:?}: {target:#?}"
        );
    }
}

#[test]
fn var_shorthand_substitutes_in_element_environment_before_decomposition() {
    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--line",
        json!({"kind":"color","value":"#112233"}),
    );
    let border = pending_border_rule("r2", 2, "1px solid var(--line)");
    let (_, target) = border_case(vec![custom, border]);
    assert!(
        matches!(border_value(&target, sm::StyleProperty::BorderTopWidth), Some(sm::StyleValue::Length { value, unit }) if *value == 1.0 && *unit == sm::LengthUnit::Px),
        "{target:#?}"
    );
    assert!(
        matches!(border_value(&target, sm::StyleProperty::BorderTopStyle), Some(sm::StyleValue::Keyword { value }) if value == "solid"),
        "{target:#?}"
    );
    assert!(
        matches!(border_value(&target, sm::StyleProperty::BorderTopColor), Some(sm::StyleValue::Color { value, .. }) if value == "#112233"),
        "{target:#?}"
    );
}

#[test]
fn var_shorthand_applies_omitted_longhand_resets_after_substitution() {
    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--line",
        json!({"kind":"color","value":"#112233"}),
    );
    let border = pending_border_rule("r2", 2, "1px var(--line)");
    let (_, target) = border_case(vec![custom, border]);
    assert!(
        matches!(border_value(&target, sm::StyleProperty::BorderTopStyle), Some(sm::StyleValue::Keyword { value }) if value == "none"),
        "{target:#?}"
    );
    assert!(
        matches!(border_value(&target, sm::StyleProperty::BorderTopColor), Some(sm::StyleValue::Color { value, .. }) if value == "#112233"),
        "{target:#?}"
    );
}

#[test]
fn text_decoration_inherit_uses_the_parent_computed_value() {
    let parent_rule = rule(
        "r1",
        ".shell",
        json!({"compounds":[class(&["shell"])]}),
        ([0, 1, 0], None, 1, false),
        "text-decoration-line",
        vec![
            json!({"cssProperty":"text-decoration-line","value":{"kind":"keyword","value":"underline"}}),
        ],
        json!(null),
    );
    let inherit_rule = rule(
        "r2",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "text-decoration",
        vec![
            json!({"cssProperty":"text-decoration-line","value":{"kind":"keyword","value":"inherit"}}),
        ],
        json!(null),
    );
    let target_node = element(
        "target@0",
        "a",
        "card",
        vec![],
        vec![declaration("textDecorationLine", "text-decoration-line")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![parent_rule, inherit_rule], vec![]),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let line = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::TextDecorationLine);
    assert!(
        matches!(line.map(|declaration| &declaration.value), Some(sm::StyleValue::Keyword { value }) if value == "underline"),
        "{target:#?}"
    );
}

#[test]
fn text_decoration_longhands_expand_to_model_values() {
    let shorthand_rule = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "text-decoration",
        vec![
            json!({"cssProperty":"text-decoration-line","value":{"kind":"keyword","value":"underline overline"}}),
            json!({"cssProperty":"text-decoration-style","value":{"kind":"keyword","value":"wavy"}}),
            json!({"cssProperty":"text-decoration-color","value":{"kind":"color","value":"#ff0000"}}),
            json!({"cssProperty":"text-decoration-thickness","value":{"kind":"length","value":2.0,"unit":"px"}}),
        ],
        json!(null),
    );
    let target_node = element(
        "target@0",
        "span",
        "card",
        vec![],
        vec![
            declaration("textDecorationLine", "text-decoration-line"),
            declaration("textDecorationStyle", "text-decoration-style"),
            declaration("textDecorationColor", "text-decoration-color"),
            declaration("textDecorationThickness", "text-decoration-thickness"),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, vec![shorthand_rule], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert_keyword(
        &target,
        sm::StyleProperty::TextDecorationLine,
        "underline overline",
    );
    assert_keyword(&target, sm::StyleProperty::TextDecorationStyle, "wavy");
    assert!(
        matches!(style_value(&target, sm::StyleProperty::TextDecorationColor), Some(sm::StyleValue::Color { value, .. }) if value == "#ff0000"),
        "decoration color expands: {target:#?}"
    );
    assert!(
        matches!(style_value(&target, sm::StyleProperty::TextDecorationThickness), Some(sm::StyleValue::Length { value, unit }) if *value == 2.0 && *unit == sm::LengthUnit::Px),
        "decoration thickness expands: {target:#?}"
    );
}

#[test]
fn text_decoration_currentcolor_uses_the_element_computed_color() {
    let color_rule = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#112233"}})],
        json!(null),
    );
    let decoration_rule = rule(
        "r2",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "text-decoration",
        vec![
            json!({"cssProperty":"text-decoration-line","value":{"kind":"keyword","value":"underline"}}),
            json!({"cssProperty":"text-decoration-color","value":{"kind":"keyword","value":"currentcolor"}}),
        ],
        json!(null),
    );
    let target_node = element(
        "target@0",
        "span",
        "card",
        vec![],
        vec![
            declaration("color", "color"),
            declaration("textDecorationColor", "text-decoration-color"),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![color_rule, decoration_rule], vec![]),
        Some(800.0),
    );
    let target = target(&expanded.model);
    assert!(
        matches!(style_value(&target, sm::StyleProperty::TextDecorationColor), Some(sm::StyleValue::Color { value, .. }) if value == "#112233"),
        "currentcolor resolves against the element color: {target:#?}"
    );
}

#[test]
fn text_decoration_system_color_uses_the_measured_scheme_color() {
    let decoration_rule = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "text-decoration",
        vec![
            json!({"cssProperty":"text-decoration-color","value":{"kind":"keyword","value":"canvastext"}}),
        ],
        json!(null),
    );
    let target_node = element(
        "target@0",
        "span",
        "card",
        vec![],
        vec![declaration("textDecorationColor", "text-decoration-color")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![decoration_rule], vec![]);
    close_static_document(&mut source);
    let expanded = expand_with_media(
        &source,
        Some(800.0),
        false,
        MediaEnvironment {
            prefers_color_scheme: Some(sm::ColorScheme::Light),
            ..MediaEnvironment::default()
        },
    );
    let target = target(&expanded.model);
    assert!(
        matches!(style_value(&target, sm::StyleProperty::TextDecorationColor), Some(sm::StyleValue::Color { value, .. }) if value == "#000000"),
        "a system color resolves through the measured light profile: {target:#?}"
    );
}

#[test]
fn text_decoration_shorthand_system_color_survives_compiled_css() {
    let elements = expand_stylesheet_with_media(
        ".system{text-decoration:underline CanvasText}",
        &["system"],
        MediaEnvironment {
            prefers_color_scheme: Some(sm::ColorScheme::Light),
            ..MediaEnvironment::default()
        },
    );
    let target = &elements[0];
    assert!(
        matches!(style_of(target, sm::StyleProperty::TextDecorationColor), Some(sm::StyleValue::Color { value, .. }) if value == "#000000"),
        "the shorthand keyword must survive compiled CSS and resolve in the light scheme: {target:#?}"
    );
    assert!(
        matches!(style_of(target, sm::StyleProperty::TextDecorationLine), Some(sm::StyleValue::Keyword { value }) if value == "underline"),
        "the shorthand line longhand must survive with the color: {target:#?}"
    );
}

#[test]
fn inherited_underline_values_materialize_on_children_and_percentages_stay_relative() {
    let parent_rules = [
        rule(
            "r1",
            ".shell",
            json!({"compounds":[class(&["shell"])]}),
            ([0, 1, 0], None, 1, false),
            "font-size",
            vec![
                json!({"cssProperty":"font-size","value":{"kind":"length","value":20.0,"unit":"px"}}),
            ],
            json!(null),
        ),
        rule(
            "r2",
            ".shell",
            json!({"compounds":[class(&["shell"])]}),
            ([0, 1, 0], None, 2, false),
            "text-underline-offset",
            vec![
                json!({"cssProperty":"text-underline-offset","value":{"kind":"length","value":50.0,"unit":"percent"}}),
            ],
            json!(null),
        ),
        rule(
            "r3",
            ".shell",
            json!({"compounds":[class(&["shell"])]}),
            ([0, 1, 0], None, 3, false),
            "text-underline-position",
            vec![
                json!({"cssProperty":"text-underline-position","value":{"kind":"keyword","value":"under right"}}),
            ],
            json!(null),
        ),
        rule(
            "r4",
            ".shell",
            json!({"compounds":[class(&["shell"])]}),
            ([0, 1, 0], None, 4, false),
            "text-decoration-skip-ink",
            vec![
                json!({"cssProperty":"text-decoration-skip-ink","value":{"kind":"keyword","value":"all"}}),
            ],
            json!(null),
        ),
    ];
    let target_node = element("target@0", "span", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, parent_rules.to_vec(), vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(style_value(&target, sm::StyleProperty::TextUnderlineOffset), Some(sm::StyleValue::Length { value, unit }) if *value == 50.0 && *unit == sm::LengthUnit::Percent),
        "an inherited underline-offset percentage stays relative: {target:#?}"
    );
    assert_keyword(
        &target,
        sm::StyleProperty::TextUnderlinePosition,
        "under right",
    );
    assert_keyword(&target, sm::StyleProperty::TextDecorationSkipInk, "all");
}

#[test]
fn font_dependent_initial_thickness_stays_unresolved() {
    let thickness_rule = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "text-decoration-thickness",
        vec![
            json!({"cssProperty":"text-decoration-thickness","value":{"kind":"keyword","value":"initial"}}),
        ],
        json!(null),
    );
    let target_node = element(
        "target@0",
        "span",
        "card",
        vec![],
        vec![declaration(
            "textDecorationThickness",
            "text-decoration-thickness",
        )],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, vec![thickness_rule], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(style_value(&target, sm::StyleProperty::TextDecorationThickness), Some(sm::StyleValue::Unresolved { reason, refinement, .. }) if reason.contains("font metrics") && refinement.is_none()),
        "initial auto thickness must stay unresolved and expansion must not pass its keyword refinement to a renderer: {target:#?}"
    );
    assert_eq!(expanded.report.refinement_values_removed, 1);
}

#[test]
fn explicit_inherited_decoration_thickness_freezes_the_parent_font_relative_length() {
    let child_style = vec![
        direct_declaration(
            "fontSize",
            json!({"kind":"length","value":10.0,"unit":"px"}),
            "font-size:10px;",
        ),
        direct_declaration(
            "textDecorationThickness",
            json!({"kind":"keyword","value":"inherit"}),
            "text-decoration-thickness:inherit;",
        ),
    ];
    let child = element("child@0", "span", "child", vec![], child_style);
    let parent_style = vec![
        direct_declaration(
            "fontSize",
            json!({"kind":"length","value":20.0,"unit":"px"}),
            "font-size:20px;",
        ),
        direct_declaration(
            "textDecorationThickness",
            json!({"kind":"length","value":0.1,"unit":"em"}),
            "text-decoration-thickness:.1em;",
        ),
    ];
    let parent = element("parent@0", "div", "parent", vec![child], parent_style);
    let root = element("root@0", "section", "shell", vec![parent], vec![]);
    let dummy = width_rule("r1", json!({"compounds":[class(&["unused"])]}), 1, 1.0);
    let expanded = expand(&model(root, vec![dummy], vec![]), Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(parent) = &root.children[0] else {
        panic!("parent")
    };
    let sm::Node::Element(child) = &parent.children[0] else {
        panic!("child")
    };
    assert!(
        matches!(style_value(child, sm::StyleProperty::TextDecorationThickness), Some(sm::StyleValue::Length { value, unit }) if *value == 2.0 && *unit == sm::LengthUnit::Px),
        "explicit inherit must use the parent's computed 2px thickness rather than scaling .1em again on the child: {child:#?}"
    );
}

#[test]
fn explicit_inherited_decoration_thickness_percentage_stays_relative() {
    let child_style = vec![direct_declaration(
        "textDecorationThickness",
        json!({"kind":"keyword","value":"inherit"}),
        "text-decoration-thickness:inherit;",
    )];
    let child = element("child@0", "span", "child", vec![], child_style);
    let parent_style = vec![
        direct_declaration(
            "fontSize",
            json!({"kind":"length","value":20.0,"unit":"px"}),
            "font-size:20px;",
        ),
        direct_declaration(
            "textDecorationThickness",
            json!({"kind":"length","value":12.5,"unit":"percent"}),
            "text-decoration-thickness:12.5%;",
        ),
    ];
    let parent = element("parent@0", "div", "parent", vec![child], parent_style);
    let root = element("root@0", "section", "shell", vec![parent], vec![]);
    let dummy = width_rule("r1", json!({"compounds":[class(&["unused"])]}), 1, 1.0);
    let expanded = expand(&model(root, vec![dummy], vec![]), Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(parent) = &root.children[0] else {
        panic!("parent")
    };
    let sm::Node::Element(child) = &parent.children[0] else {
        panic!("child")
    };
    assert!(
        matches!(style_value(child, sm::StyleProperty::TextDecorationThickness), Some(sm::StyleValue::Length { value, unit }) if *value == 12.5 && *unit == sm::LengthUnit::Percent),
        "a percentage thickness inherits as a relative value rather than freezing against the parent font: {child:#?}"
    );
}

#[test]
fn unproven_shorthand_custom_property_keeps_every_longhand_unresolved() {
    let uncertain = uncertain_universal_custom_rule(
        "r1",
        1,
        "--line",
        json!({"kind":"color","value":"#112233"}),
    );
    let border = pending_border_rule("r2", 2, "1px solid var(--line)");
    let (_, target) = border_case(vec![uncertain, border]);
    for property in [
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderTopStyle,
        sm::StyleProperty::BorderTopColor,
    ] {
        assert!(
            matches!(border_value(&target, property), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS custom property substitution is required before shorthand decomposition"),
            "{property:?}: {target:#?}"
        );
    }
}

#[test]
fn registered_custom_property_initial_does_not_inherit() {
    let root_value = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--x",
        json!({"kind":"length","value":12.0,"unit":"px"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--x)");
    let (_, target) = custom_width_case_with_registrations(
        vec![root_value, width_rule],
        vec![registered_property("--x", "*", false, Some("6px"))],
    );
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 6.0),
        "{target:#?}"
    );

    let root_value = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--x",
        json!({"kind":"length","value":12.0,"unit":"px"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--x)");
    let (_, target) = custom_width_case_with_registrations(
        vec![root_value, width_rule],
        vec![registered_property("--x", "*", true, Some("6px"))],
    );
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 12.0),
        "{target:#?}"
    );
}

#[test]
fn uncertain_reset_equal_to_registration_initial_collapses() {
    let reset = uncertain_universal_custom_rule(
        "r1",
        1,
        "--x",
        json!({"kind":"keyword","value":"initial"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--x)");
    let (_, target) = custom_width_case_with_registrations(
        vec![reset, width_rule],
        vec![registered_property("--x", "*", false, Some("6px"))],
    );
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 6.0),
        "{target:#?}"
    );
}

#[test]
fn uncertain_universal_reset_without_initial_uses_the_fallback() {
    let reset = uncertain_universal_custom_rule(
        "r1",
        1,
        "--x",
        json!({"kind":"keyword","value":"initial"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--x, 8px)");
    let (_, target) = custom_width_case_with_registrations(
        vec![reset, width_rule],
        vec![registered_property("--x", "*", false, None)],
    );
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 8.0),
        "{target:#?}"
    );
}

#[test]
fn registered_shadow_parts_canonicalize_a_simple_box_shadow_list() {
    let target_decl = declaration("boxShadow", "box-shadow");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let shadow_rule = rule(
        "r-shadow",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "box-shadow",
        vec![
            json!({"cssProperty":"box-shadow","value":{"kind":"unresolved","text":"var(--shadow-a), var(--shadow-b)","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    let mut source = model(root, vec![shadow_rule], vec![]);
    source
        .built_css_cascade
        .as_mut()
        .expect("cascade")
        .registered_properties = vec![
        registered_property("--shadow-a", "*", false, Some("0 0 #0000")),
        registered_property("--shadow-b", "*", false, Some("1px 2px 3px 4px #336699")),
    ];
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let shadow = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::BoxShadow);
    assert!(
        matches!(shadow.map(|declaration| &declaration.value), Some(sm::StyleValue::Keyword { value }) if value == "0px 0px #00000000, 1px 2px 3px 4px #336699"),
        "{target:#?}"
    );
}

#[test]
fn compiled_box_shadow_rule_computes_the_canonical_box_shadow_winner() {
    // `.card` from a compiled Astro stylesheet: two outer layers with 8-digit hex colors.
    let raw = "0px 10px 15px -3px #0f172a1f,0px 4px 6px -4px #0f172a1a";
    let typed = serde_json::to_value(dui_css::cascade::typed_value("box-shadow", raw))
        .expect("typed box-shadow serializes");
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("boxShadow", "box-shadow")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let shadow_rule = rule(
        "r-shadow",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "box-shadow",
        vec![json!({"cssProperty":"box-shadow","value":typed})],
        json!(null),
    );
    let expanded = expand(&model(root, vec![shadow_rule], vec![]), Some(1440.0));
    let target = target(&expanded.model);
    let shadow = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::BoxShadow);
    assert!(
        matches!(
            shadow.map(|declaration| &declaration.value),
            Some(sm::StyleValue::Keyword { value })
                if value == "0px 10px 15px -3px #0f172a1f, 0px 4px 6px -4px #0f172a1a"
        ),
        "{target:#?}"
    );
    assert!(
        !target
            .unresolved_style
            .iter()
            .any(|entry| entry.text.contains("box-shadow")),
        "{target:#?}"
    );
}

#[test]
fn decomposed_background_shorthand_resets_color_and_tile_scalars() {
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![
            declaration("background", "background-color"),
            declaration("tileWidth", "background-size"),
            declaration("tileHeight", "background-size"),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut background_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 0.0);
    background_rule["declarations"] = json!([{
        "cssProperty":"background","important":false,
        "longhands":[{"cssProperty":"background-position","value":{"kind":"unresolved","text":"0 0","reason":"Cannot determine style value locally from built CSS"}}],
        "omittedLonghandResets":[
            {"cssProperty":"background-color","value":{"kind":"color","value":"#00000000"}},
            {"cssProperty":"background-image","value":{"kind":"fillLayers","layers":[]}},
            {"cssProperty":"background-size","value":{"kind":"keyword","value":"auto"}}
        ],
        "from":{"syntax":"stylesheet","text":"background:0 0","location":location()}
    }]);
    let expanded = expand(&model(root, vec![background_rule], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(target.style.iter().any(|declaration| {
        declaration.property == sm::StyleProperty::Background
            && matches!(&declaration.value, sm::StyleValue::Color { value, .. } if value == "#00000000")
    }), "{target:#?}");
    assert!(
        !target.style.iter().any(|declaration| matches!(
            declaration.property,
            sm::StyleProperty::TileWidth | sm::StyleProperty::TileHeight
        )),
        "background-size:auto has no explicit tile scalar: {target:#?}"
    );
}

#[test]
fn substituted_single_shadow_projects_legacy_scalar_parts() {
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![
            declaration("boxShadow", "box-shadow"),
            declaration("shadowX", "box-shadow"),
            declaration("shadowY", "box-shadow"),
            declaration("shadowBlur", "box-shadow"),
            declaration("shadowSpread", "box-shadow"),
            declaration("shadowColor", "box-shadow"),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let shadow_rule = rule(
        "r-shadow",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "box-shadow",
        vec![
            json!({"cssProperty":"box-shadow","value":{"kind":"unresolved","text":"var(--shadow)","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    let mut source = model(root, vec![shadow_rule], vec![]);
    source
        .built_css_cascade
        .as_mut()
        .expect("cascade")
        .registered_properties = vec![registered_property(
        "--shadow",
        "*",
        false,
        Some("0 18px 48px rgba(0, 0, 0, 0.45)"),
    )];
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let value_of = |property| {
        target
            .style
            .iter()
            .find(|declaration| declaration.property == property)
            .map(|declaration| &declaration.value)
    };
    for (property, expected) in [
        (sm::StyleProperty::ShadowX, 0.0),
        (sm::StyleProperty::ShadowY, 18.0),
        (sm::StyleProperty::ShadowBlur, 48.0),
        (sm::StyleProperty::ShadowSpread, 0.0),
    ] {
        assert!(
            matches!(value_of(property), Some(sm::StyleValue::Length { value, .. }) if (*value - expected).abs() < 0.001),
            "{property:?} did not project: {target:#?}"
        );
    }
    assert!(
        matches!(
            value_of(sm::StyleProperty::ShadowColor),
            Some(sm::StyleValue::Color { value, .. }) if value == "#00000073"
        ),
        "shadow color did not project: {target:#?}"
    );
}

#[test]
fn independent_translate_property_is_completed_as_a_transform() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let translate_rule = rule(
        "r-translate",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "translate",
        vec![
            json!({"cssProperty":"translate","value":{"kind":"unresolved","text":"var(--x) var(--y)","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    let mut source = model(root, vec![translate_rule], vec![]);
    source
        .built_css_cascade
        .as_mut()
        .expect("cascade")
        .registered_properties = vec![
        registered_property("--x", "*", false, Some("0")),
        registered_property("--y", "*", false, Some("-50%")),
    ];
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let transform = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Transform);
    assert!(
        matches!(transform.map(|declaration| &declaration.value), Some(sm::StyleValue::Transforms { operations }) if operations.len() == 1),
        "{target:#?}"
    );
}

fn scale_rule(id: &str, order: u32, x: f64, y: f64) -> Value {
    rule(
        id,
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, order, false),
        "scale",
        vec![
            json!({"cssProperty":"scale","value":{"kind":"transforms","operations":[{"scale":{"x":x,"y":y}}]}}),
        ],
        json!(null),
    )
}

#[test]
fn independent_scale_property_is_completed_as_a_transform() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![scale_rule("r-scale", 1, 2.0, 3.0)], vec![]),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let Some(sm::StyleValue::Transforms { operations }) = transform(&target) else {
        panic!("scale must complete as a transform: {target:#?}")
    };
    let [sm::TransformOperation::Scale(scale)] = operations.as_slice() else {
        panic!("expected one scale operation: {operations:?}")
    };
    assert_eq!(scale.scale.x, 2.0);
    assert_eq!(scale.scale.y, 3.0);
}

#[test]
fn scale_and_translate_compose_in_specified_order() {
    // CSS Transforms 2 §4: the independent properties compose as the written order
    // `translate rotate scale <transform list>`, so the translation is outermost and the
    // point is scaled before it is shifted. The model's paint-time order is the reverse.
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let translate_rule = rule(
        "r-translate",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "translate",
        vec![
            json!({"cssProperty":"translate","value":{"kind":"transforms","operations":[{"translate":{"x":{"value":10.0,"unit":"px"},"y":{"value":0.0,"unit":"px"}}}]}}),
        ],
        json!(null),
    );
    let expanded = expand(
        &model(
            root,
            vec![scale_rule("r-scale", 1, 2.0, 2.0), translate_rule],
            vec![],
        ),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let Some(sm::StyleValue::Transforms { operations }) = transform(&target) else {
        panic!("scale and translate must compose: {target:#?}")
    };
    let [
        sm::TransformOperation::Scale(_),
        sm::TransformOperation::Translate(translate),
    ] = operations.as_slice()
    else {
        panic!("paint order must scale first and translate last: {operations:?}")
    };
    assert_eq!(translate.translate.x.value, 10.0);
}

#[test]
fn transform_list_composes_before_independent_scale() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let transform_rule = rule(
        "r-transform",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "transform",
        vec![
            json!({"cssProperty":"transform","value":{"kind":"transforms","operations":[{"translate":{"x":{"value":5.0,"unit":"px"},"y":{"value":0.0,"unit":"px"}}}]}}),
        ],
        json!(null),
    );
    let expanded = expand(
        &model(
            root,
            vec![scale_rule("r-scale", 1, 2.0, 2.0), transform_rule],
            vec![],
        ),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let Some(sm::StyleValue::Transforms { operations }) = transform(&target) else {
        panic!("transform list and scale must compose: {target:#?}")
    };
    let [
        sm::TransformOperation::Translate(_),
        sm::TransformOperation::Scale(_),
    ] = operations.as_slice()
    else {
        panic!("the transform list paints before the independent scale: {operations:?}")
    };
}

#[test]
fn unrepresentable_3d_rotate_keeps_the_composed_transform_unresolved() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let rotate_rule = rule(
        "r-rotate",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "rotate",
        vec![json!({
            "cssProperty":"rotate",
            "value":{"kind":"unresolved","text":"x 45deg","reason":"Cannot determine style value locally from built CSS"}
        })],
        json!(null),
    );
    let expanded = expand(
        &model(
            root,
            vec![rotate_rule, scale_rule("r-scale", 1, 2.0, 2.0)],
            vec![],
        ),
        Some(800.0),
    );
    let target = target(&expanded.model);
    assert!(
        matches!(transform(&target), Some(sm::StyleValue::Unresolved { text, .. }) if text == "x 45deg"),
        "an unrepresentable 3D rotate cannot be dropped from the composition: {target:#?}"
    );
}

#[test]
fn translate_percent_composes_with_scale_and_rotate_in_spec_order() {
    // CSS Transforms 2 §2: written order is translate rotate scale <transform-list>;
    // model paint-time order is the reverse: transform-list, scale, rotate, translate.
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let translate_rule = rule(
        "r-translate",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "translate",
        vec![json!({
            "cssProperty":"translate",
            "value":{"kind":"transforms","operations":[
                {"translate":{"x":{"value":-50.0,"unit":"percent"},"y":{"value":-50.0,"unit":"percent"}}}
            ]}
        })],
        json!(null),
    );
    let rotate_rule = rule(
        "r-rotate",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 3, false),
        "rotate",
        vec![json!({
            "cssProperty":"rotate",
            "value":{"kind":"transforms","operations":[{"rotate":{"degrees":0.0}}]}
        })],
        json!(null),
    );
    let expanded = expand(
        &model(
            root,
            vec![
                rotate_rule,
                scale_rule("r-scale", 2, 1.0, 1.0),
                translate_rule,
            ],
            vec![],
        ),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let Some(sm::StyleValue::Transforms { operations }) = transform(&target) else {
        panic!(
            "translate, scale, and 2D rotate must compose without dropping translate: {target:#?}"
        )
    };
    let [
        sm::TransformOperation::Scale(scale),
        sm::TransformOperation::Rotate(rotate),
        sm::TransformOperation::Translate(translate),
    ] = operations.as_slice()
    else {
        panic!("expected paint-time order [scale, rotate, translate]: {operations:?}")
    };
    assert_eq!((scale.scale.x, scale.scale.y), (1.0, 1.0));
    assert_eq!(rotate.rotate.degrees, 0.0);
    assert_eq!(translate.translate.x.value, -50.0);
    assert_eq!(translate.translate.x.unit, sm::LengthUnit::Percent);
    assert_eq!(translate.translate.y.value, -50.0);
    assert_eq!(translate.translate.y.unit, sm::LengthUnit::Percent);
}

#[test]
fn inert_rotate_none_does_not_block_scale_composition() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let rotate_rule = rule(
        "r-rotate",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "rotate",
        vec![json!({"cssProperty":"rotate","value":{"kind":"keyword","value":"none"}})],
        json!(null),
    );
    let expanded = expand(
        &model(
            root,
            vec![rotate_rule.clone(), scale_rule("r-scale", 1, 2.0, 2.0)],
            vec![],
        ),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let Some(sm::StyleValue::Transforms { operations }) = transform(&target) else {
        panic!("rotate:none is no rotation, so scale must compose: {target:#?}")
    };
    assert_eq!(operations.len(), 1, "{operations:?}");
}

#[test]
fn winning_scale_none_computes_the_initial_absent_transform() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let none_scale = rule(
        "r-scale",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "scale",
        vec![json!({"cssProperty":"scale","value":{"kind":"keyword","value":"none"}})],
        json!(null),
    );
    let expanded = expand(&model(root, vec![none_scale], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        !target
            .style
            .iter()
            .any(|declaration| declaration.property == sm::StyleProperty::Transform),
        "scale:none is no transform at all: {target:#?}"
    );
}

#[test]
fn substituted_translate_components_evaluate_math_functions() {
    let calc = "calc(calc(1 / 2 * 100%) * -1)";
    let custom_x = custom_rule(
        "r000001",
        "card",
        1,
        false,
        None,
        "--tw-translate-x",
        json!({"kind":"unresolved","text":calc,"reason":"test raw custom property"}),
    );
    let custom_y = custom_rule(
        "r000002",
        "card",
        2,
        false,
        None,
        "--tw-translate-y",
        json!({"kind":"unresolved","text":calc,"reason":"test raw custom property"}),
    );
    let translate_rule = rule(
        "r000003",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 3, false),
        "translate",
        vec![
            json!({"cssProperty":"translate","value":{"kind":"unresolved","text":"var(--tw-translate-x) var(--tw-translate-y)","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    let target_node = element("target@0", "svg", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![custom_x, custom_y, translate_rule], vec![]),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let Some(sm::StyleValue::Transforms { operations }) = transform(&target) else {
        panic!("expected a proven transform: {target:#?}")
    };
    let [sm::TransformOperation::Translate(translate)] = operations.as_slice() else {
        panic!("expected one translate operation: {operations:?}")
    };
    for axis in [&translate.translate.x, &translate.translate.y] {
        assert_eq!(axis.value, -50.0, "{target:#?}");
        assert_eq!(axis.unit, sm::LengthUnit::Percent, "{target:#?}");
    }
}

#[test]
fn winning_transform_none_computes_the_initial_absent_transform() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let lower = rule(
        "r000001",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "transform",
        vec![
            json!({"cssProperty":"transform","value":{"kind":"transforms","operations":[{"scale":{"x":2.0,"y":2.0}}]}}),
        ],
        json!(null),
    );
    let none = rule(
        "r000002",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "transform",
        vec![
            json!({"cssProperty":"transform","value":{"kind":"unresolved","text":"none","reason":"Unsupported CSS value"}}),
        ],
        json!(null),
    );
    let expanded = expand(&model(root, vec![lower, none], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        !target
            .style
            .iter()
            .any(|declaration| declaration.property == sm::StyleProperty::Transform),
        "{target:#?}"
    );
}

#[test]
fn invalid_at_computed_value_time_removes_the_declaration() {
    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--x",
        json!({"kind":"color","value":"#ff0000ff"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--x)");
    let (expanded, target) = custom_width_case(vec![custom, width_rule]);
    assert!(width(&target).is_none(), "{target:#?}");
    assert_eq!(expanded.report.built_css_cascade.decided_absent, 1);
}

fn direct_declaration(property: &str, value: Value, text: &str) -> Value {
    json!({
        "property":property,
        "value":value,
        "from":{"syntax":"stylesheet","text":text,"location":location()},
    })
}

#[test]
fn inferred_rows_resolve_root_colour_variables_and_utility_colour() {
    let border_custom = custom_rule(
        "r-border",
        "shell",
        1,
        false,
        None,
        "--border",
        json!({"kind":"color","value":"#ffffff17"}),
    );
    let foreground_custom = custom_rule(
        "r-foreground",
        "shell",
        2,
        false,
        None,
        "--foreground",
        json!({"kind":"color","value":"#eeeef0"}),
    );
    let mut base_button = rule(
        "r-base",
        "test",
        json!({"compounds":[{"tag":"button"}]}),
        ([0, 0, 1], Some("base"), 3, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"keyword","value":"inherit"}})],
        json!(null),
    );
    base_button["selector"] = json!("button");
    let mut utility_color = rule(
        "r-color",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], Some("utilities"), 4, false),
        "color",
        vec![
            json!({"cssProperty":"color","value":{"kind":"unresolved","text":"var(--foreground)","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    utility_color["selector"] = json!(".card");
    let mut utility_border = rule(
        "r-border-use",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], Some("utilities"), 5, false),
        "border-color",
        vec![
            json!({"cssProperty":"border-color","value":{"kind":"unresolved","text":"var(--border)","reason":"CSS custom property depends on the element cascade environment"}}),
            json!({"cssProperty":"border-top-color","value":{"kind":"unresolved","text":"var(--border)","reason":"CSS custom property depends on the element cascade environment"}}),
            json!({"cssProperty":"border-right-color","value":{"kind":"unresolved","text":"var(--border)","reason":"CSS custom property depends on the element cascade environment"}}),
            json!({"cssProperty":"border-bottom-color","value":{"kind":"unresolved","text":"var(--border)","reason":"CSS custom property depends on the element cascade environment"}}),
            json!({"cssProperty":"border-left-color","value":{"kind":"unresolved","text":"var(--border)","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    utility_border["selector"] = json!(".card");
    let style = vec![
        direct_declaration(
            "color",
            json!({"kind":"keyword","value":"inherit"}),
            "color:inherit;",
        ),
        direct_declaration(
            "borderTopColor",
            json!({"kind":"unresolved","text":"var(--border)","reason":"Cannot determine style value from built CSS"}),
            "border-color:var(--border);",
        ),
    ];
    let target_node = element("target@0", "button", "card", vec![], style);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        vec![
            base_button,
            border_custom,
            utility_border,
            utility_color,
            foreground_custom,
        ],
        vec![
            json!({"name":"base","order":0}),
            json!({"name":"utilities","order":1}),
        ],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let color = target
        .style
        .iter()
        .find(|d| d.property == sm::StyleProperty::Color);
    let border = target
        .style
        .iter()
        .find(|d| d.property == sm::StyleProperty::BorderTopColor);
    assert!(
        matches!(color.map(|d| &d.value), Some(sm::StyleValue::Color { value, .. }) if value == "#eeeef0"),
        "{target:#?}"
    );
    assert!(
        matches!(border.map(|d| &d.value), Some(sm::StyleValue::Color { value, .. }) if value == "#ffffff17"),
        "{target:#?}"
    );
}

#[test]
fn place_items_shorthand_participates_in_the_alignment_cascade() {
    let place_items = rule(
        "r-place-items",
        ".place-items-center",
        json!({"compounds":[class(&["place-items-center"])]}),
        ([0, 1, 0], None, 1, false),
        "place-items",
        vec![
            json!({"cssProperty":"align-items","value":{"kind":"keyword","value":"center"}}),
            json!({"cssProperty":"justify-items","value":{"kind":"keyword","value":"center"}}),
        ],
        json!(null),
    );
    let style = vec![
        direct_declaration(
            "display",
            json!({"kind":"keyword","value":"grid"}),
            "display:grid",
        ),
        direct_declaration(
            "alignItems",
            json!({"kind":"unresolved","text":"place-items:center","reason":"Cannot determine style value from built CSS"}),
            "place-items:center",
        ),
    ];
    let target_node = element("target@0", "main", "place-items-center", vec![], style);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, vec![place_items], vec![]), Some(800.0));
    let target = target(&expanded.model);
    let align_items = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::AlignItems)
        .expect("place-items must not be proved absent when it matches");
    assert!(
        matches!(&align_items.value, sm::StyleValue::Keyword { value } if value == "center"),
        "{target:#?}"
    );
    let justify_items = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::JustifyItems)
        .expect("place-items completes justify-items when it matches");
    assert!(
        matches!(&justify_items.value, sm::StyleValue::Keyword { value } if value == "center"),
        "{target:#?}"
    );
    assert_eq!(expanded.report.built_css_cascade.decided_winner, 2);
    assert_eq!(expanded.report.built_css_cascade.decided_absent, 0);
}

#[test]
fn explicit_inherit_uses_the_proven_parent_value_for_a_non_inherited_property() {
    let parent_style = vec![direct_declaration(
        "borderRadius",
        json!({"kind":"length","value":0.0,"unit":"px"}),
        "border-radius:0;",
    )];
    let child_style = vec![direct_declaration(
        "borderRadius",
        json!({"kind":"keyword","value":"inherit"}),
        "border-radius:inherit;",
    )];
    let child = element("child@0", "canvas", "child", vec![], child_style);
    let parent = element("parent@0", "div", "parent", vec![child], parent_style);
    let root = element("root@0", "section", "shell", vec![parent], vec![]);
    let dummy = width_rule("r1", json!({"compounds":[class(&["unused"])]}), 1, 1.0);
    let expanded = expand(&model(root, vec![dummy], vec![]), Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(parent) = &root.children[0] else {
        panic!("parent")
    };
    let sm::Node::Element(child) = &parent.children[0] else {
        panic!("child")
    };
    let radius = child
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::BorderRadius)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(radius, Some(sm::StyleValue::Length { value, .. }) if *value == 0.0),
        "border-radius is not inherited by default, but explicit inherit copies the parent computed value: {child:#?}"
    );
}

#[test]
fn explicit_inherit_uses_the_parent_computed_border_width() {
    let parent_style = vec![
        direct_declaration(
            "borderTopWidth",
            json!({"kind":"length","value":1.0,"unit":"px"}),
            "border-top-width:1px;",
        ),
        direct_declaration(
            "borderTopStyle",
            json!({"kind":"keyword","value":"none"}),
            "border-top-style:none;",
        ),
    ];
    let child_style = vec![direct_declaration(
        "borderTopWidth",
        json!({"kind":"keyword","value":"inherit"}),
        "border-top-width:inherit;",
    )];
    let child = element("child@0", "canvas", "child", vec![], child_style);
    let parent = element("parent@0", "div", "parent", vec![child], parent_style);
    let root = element("root@0", "section", "shell", vec![parent], vec![]);
    let dummy = width_rule("r1", json!({"compounds":[class(&["unused"])]}), 1, 1.0);
    let expanded = expand(&model(root, vec![dummy], vec![]), Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(parent) = &root.children[0] else {
        panic!("parent")
    };
    let sm::Node::Element(child) = &parent.children[0] else {
        panic!("child")
    };
    assert_border_width_px(child, sm::StyleProperty::BorderTopWidth, 0.0);
}

#[test]
fn explicit_inherit_uses_the_parent_computed_border_width_keyword() {
    let child = element("child@0", "canvas", "child", vec![], vec![]);
    let parent = element("parent@0", "div", "parent", vec![child], vec![]);
    let root = element("root@0", "section", "shell", vec![parent], vec![]);
    let mut source = model(
        root,
        vec![
            parsed_class_css_rule("r-child-style", 3, "child", "border-style", "solid"),
            parsed_class_css_rule("r-child-width", 4, "child", "border-width", "inherit"),
            parsed_class_css_rule("r-parent-style", 2, "parent", "border-style", "solid"),
            parsed_class_css_rule("r-parent-width", 1, "parent", "border-width", "medium"),
        ],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(parent) = &root.children[0] else {
        panic!("parent")
    };
    let sm::Node::Element(child) = &parent.children[0] else {
        panic!("child")
    };
    for property in [
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert_border_width_px(parent, property, 3.0);
        assert_border_width_px(child, property, 3.0);
    }
}

#[test]
fn viewport_lengths_resolve_only_with_a_viewport_and_are_deterministic() {
    let style = vec![
        direct_declaration(
            "minHeight",
            json!({"kind":"unresolved","text":"min-height:100dvh","reason":"Viewport or clamp length is only available as a typed refinement","refinement":{"kind":"length","value":100.0,"unit":"dvh"}}),
            "min-height:100dvh",
        ),
        direct_declaration(
            "height",
            json!({"kind":"unresolved","text":"height:min(60dvh,520px)","reason":"Cannot determine style value from built CSS"}),
            "height:min(60dvh,520px)",
        ),
    ];
    let make = || {
        let target_node = element("target@0", "div", "card", vec![], style.clone());
        element("root@0", "section", "shell", vec![target_node], vec![])
    };
    let source = model(
        make(),
        vec![width_rule(
            "r-unused",
            json!({"compounds":[class(&["other"])]}),
            1,
            1.0,
        )],
        vec![],
    );
    let expanded = expand(&source, Some(800.0));
    let expanded_target = target(&expanded.model);
    for (property, expected) in [
        (sm::StyleProperty::MinHeight, 844.0),
        (sm::StyleProperty::Height, 506.4),
    ] {
        let declaration = expanded_target
            .style
            .iter()
            .find(|d| d.property == property)
            .expect("declaration");
        assert!(
            matches!(&declaration.value, sm::StyleValue::Length { value, unit } if (*value - expected).abs() < 0.001 && *unit == sm::LengthUnit::Px),
            "{declaration:#?}"
        );
        assert_eq!(
            declaration.provenance,
            Some(sm::StyleDeclarationProvenance::Viewport)
        );
    }
    let repeat = expand(&source, Some(800.0));
    assert_eq!(
        serde_json::to_value(&expanded.model).expect("model json"),
        serde_json::to_value(&repeat.model).expect("model json")
    );

    let without_viewport = expand(&source, None);
    let unexpanded_target = target(&without_viewport.model);
    assert!(
        unexpanded_target
            .style
            .iter()
            .filter(|d| matches!(
                d.property,
                sm::StyleProperty::MinHeight | sm::StyleProperty::Height
            ))
            .all(|d| matches!(d.value, sm::StyleValue::Unresolved { .. })),
        "{unexpanded_target:#?}"
    );
}

#[test]
fn same_valued_uncertain_challenger_does_not_change_the_proven_value() {
    let mut uncertain = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 10.0);
    uncertain["matchLimits"] = json!(["@supports"]);
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(
        root,
        vec![
            width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0),
            uncertain,
        ],
        vec![],
    );
    let expanded = expand(&source, Some(800.0));
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0)
    );
}

#[test]
fn host_selectors_do_not_match_the_original_document_tree() {
    let root_custom = rule(
        "r1",
        ":root",
        json!({"compounds":[{"pseudoClasses":[{"name":"root"}]}]}),
        ([0, 0, 1], None, 1, false),
        "--x",
        vec![json!({"cssProperty":"--x","value":{"kind":"length","value":12.0,"unit":"px"}})],
        json!(null),
    );
    let host_custom = rule(
        "r2",
        ":host",
        json!({"compounds":[{"pseudoClasses":[{"name":"host"}]}]}),
        ([0, 0, 1], None, 2, false),
        "--x",
        vec![json!({"cssProperty":"--x","value":{"kind":"length","value":20.0,"unit":"px"}})],
        json!(null),
    );
    let width_rule = var_width_rule("r3", 3, "var(--x)");
    let (_, target) = custom_width_case(vec![root_custom, host_custom, width_rule]);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 12.0),
        "{target:#?}"
    );
}

#[test]
fn unfocused_initial_state_rejects_a_focus_challenger() {
    let base_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0);
    let focus_rule = rule(
        "r2",
        ".card:focus",
        json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"focus"}]}]}),
        ([0, 2, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "input", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![base_rule, focus_rule], vec![]),
        Some(800.0),
    );
    let target = target(&expanded.model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "the initial unfocused state keeps the normal winner: {target:#?}"
    );
}

#[test]
fn autofocus_proves_a_unique_rendered_focus_target() {
    let focus_rule = rule(
        "r1",
        ".card:focus",
        json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"focus"}]}]}),
        ([0, 2, 0], None, 1, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    let make = |autofocus: bool| {
        let target_decl = declaration("width", "width");
        let mut target_node = element("target@0", "input", "card", vec![], vec![target_decl]);
        if autofocus {
            target_node["props"]["autoFocus"] = json!({"kind":"literal","value":true});
        }
        element("root@0", "section", "shell", vec![target_node], vec![])
    };
    let without = expand(
        &model(make(false), vec![focus_rule.clone()], vec![]),
        Some(800.0),
    );
    assert!(
        !matches!(
            width(&target(&without.model)),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "without autofocus, focus remains an unproven runtime state"
    );
    let mut source = model(make(true), vec![focus_rule], vec![]);
    let mut body_node = element("body@0", "body", "", vec![], vec![]);
    body_node["location"] = json!({"file":"src/test.tsx","line":3,"column":1,"start":20,"end":30});
    let mut html_node = element("html@0", "html", "", vec![body_node], vec![]);
    html_node["location"] = json!({"file":"src/test.tsx","line":2,"column":1,"start":10,"end":40});
    let document: sm::Component = serde_json::from_value(json!({
        "id":"document","name":"document","location":location(),
        "root":html_node,
    }))
    .expect("document component");
    source.components.push(document);
    let with = expand(&source, Some(800.0));
    let with_target = target(&with.model);
    assert!(
        matches!(
            width(&with_target),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "{with_target:#?}"
    );
}

#[test]
fn boolean_and_nullish_react_props_follow_dom_attribute_presence() {
    let base = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0);
    let disabled_rule = rule(
        "r2",
        ".card[disabled]",
        json!({"compounds":[{"classes":["card"],"attributes":[{"name":"disabled"}]}]}),
        ([0, 2, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    let target_decl = declaration("width", "width");
    let mut target_node = element("target@0", "button", "card", vec![], vec![target_decl]);
    target_node["props"]["disabled"] = json!({"kind":"literal","value":false});
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, vec![base, disabled_rule], vec![]), Some(800.0));
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "false is absence for the HTML boolean disabled attribute"
    );

    let base = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0);
    let aria_presence_rule = rule(
        "r2",
        ".card[aria-disabled]",
        json!({"compounds":[{"classes":["card"],"attributes":[{"name":"aria-disabled"}]}]}),
        ([0, 2, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    let target_decl = declaration("width", "width");
    let mut target_node = element("target@0", "button", "card", vec![], vec![target_decl]);
    target_node["props"]["aria-disabled"] = json!({"kind":"literal","value":false});
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![base, aria_presence_rule], vec![]),
        Some(800.0),
    );
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "aria false is the rendered string false, not an absent attribute"
    );
}

#[test]
fn unproven_boolean_props_keep_disabled_pseudo_uncertain() {
    let base = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0);
    let disabled_rule = rule(
        "r2",
        ".card:disabled",
        json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"disabled"}]}]}),
        ([0, 2, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    let target_decl = declaration("width", "width");
    let mut target_node = element("target@0", "button", "card", vec![], vec![target_decl]);
    target_node["props"]["disabled"] = json!({"kind":"opaque","text":"unproven runtime value"});
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, vec![base, disabled_rule], vec![]), Some(800.0));
    assert!(
        matches!(
            width(&target(&expanded.model)),
            Some(sm::StyleValue::Unresolved { .. })
        ),
        "an unproven disabled state must not prove either pseudo-class outcome: {:#?}",
        width(&target(&expanded.model))
    );
}

#[test]
fn initial_user_interaction_pseudo_classes_are_false() {
    let base = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0);
    for pseudo in [
        "user-invalid",
        "user-valid",
        "-moz-ui-invalid",
        "-moz-ui-valid",
    ] {
        let challenger = rule(
            "r2",
            "interaction",
            json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":pseudo}]}]}),
            ([0, 2, 0], None, 2, false),
            "width",
            vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
            json!(null),
        );
        let target_decl = declaration("width", "width");
        let target_node = element("target@0", "input", "card", vec![], vec![target_decl]);
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let expanded = expand(
            &model(root, vec![base.clone(), challenger], vec![]),
            Some(800.0),
        );
        assert!(
            matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
            "{pseudo} needs user interaction and is false on the initial static render"
        );
    }
}

#[test]
fn has_evaluates_closed_descendant_evidence_in_both_directions() {
    let base = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0);
    let make_has_rule = |present: bool| {
        let ast = json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"has","selectors":[{"compounds":[class(&[if present { "inside" } else { "missing" }])]}]}]}]});
        let mut challenger = rule(
            "r2",
            "has",
            ast,
            ([0, 3, 0], None, 2, false),
            "width",
            vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
            json!(null),
        );
        challenger["matchLimits"] = json!([":has()"]);
        challenger
    };
    let make_model = |child_class: &str, present: bool| {
        let target_decl = declaration("width", "width");
        let child = element("target@1", "span", child_class, vec![], vec![]);
        let target_node = element("target@0", "div", "card", vec![child], vec![target_decl]);
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        model(root, vec![base.clone(), make_has_rule(present)], vec![])
    };
    let absent = expand(&make_model("inside", false), Some(800.0));
    assert!(
        matches!(width(&target(&absent.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "a closed tree without the requested descendant proves :has false"
    );
    let present = expand(&make_model("inside", true), Some(800.0));
    assert!(
        matches!(width(&target(&present.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "a matching descendant in a closed tree proves :has true"
    );
}

#[test]
fn display_none_blocks_the_autofocus_focus_proof() {
    let focus_rule = rule(
        "r1",
        ".card:focus",
        json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"focus"}]}]}),
        ([0, 2, 0], None, 1, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    let mut display_rule = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 0.0);
    display_rule["declarations"] = json!([{
        "cssProperty":"display","important":false,
        "longhands":[{"cssProperty":"display","value":{"kind":"keyword","value":"none"}}],
        "from":{"syntax":"stylesheet","text":"display:none","location":location()}
    }]);
    let target_decl = declaration("width", "width");
    let mut target_node = element("target@0", "input", "card", vec![], vec![target_decl]);
    target_node["props"]["autoFocus"] = json!({"kind":"literal","value":true});
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![focus_rule, display_rule], vec![]),
        Some(800.0),
    );
    assert!(
        width(&target(&expanded.model)).is_none(),
        "a display:none element is not rendered and cannot receive autofocus"
    );
}

#[test]
fn css_wide_inherit_uses_the_proven_inherited_parent_value() {
    let body_rule = rule(
        "r1",
        "body",
        json!({"compounds":[{"tag":"body"}]}),
        ([0, 0, 1], None, 1, false),
        "font-weight",
        vec![json!({"cssProperty":"font-weight","value":{"kind":"number","value":400.0}})],
        json!(null),
    );
    let input_rule = rule(
        "r2",
        "input",
        json!({"compounds":[{"tag":"input"}]}),
        ([0, 0, 1], None, 2, false),
        "font",
        vec![json!({"cssProperty":"font-weight","value":{"kind":"keyword","value":"inherit"}})],
        json!(null),
    );
    let target_decl = declaration("fontWeight", "font-weight");
    let target_node = element("target@0", "input", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![body_rule, input_rule], vec![]),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let weight = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FontWeight)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(weight, Some(sm::StyleValue::Number { value }) if *value == 400.0),
        "font:inherit copies inherit to font-weight, which then uses the body's proven value: {target:#?}"
    );
}

#[test]
fn inherited_keyword_stops_at_an_unproven_intermediate_value() {
    let body_rule = rule(
        "r1",
        "body",
        json!({"compounds":[{"tag":"body"}]}),
        ([0, 0, 1], None, 1, false),
        "font-weight",
        vec![json!({"cssProperty":"font-weight","value":{"kind":"number","value":400.0}})],
        json!(null),
    );
    let middle_style = vec![direct_declaration(
        "fontWeight",
        json!({"kind":"unresolved","text":"var(--weight)","reason":"test uncertainty"}),
        "font-weight:var(--weight);",
    )];
    let child_style = vec![direct_declaration(
        "fontWeight",
        json!({"kind":"keyword","value":"inherit"}),
        "font-weight:inherit;",
    )];
    let child = element("child@0", "span", "child", vec![], child_style);
    let middle = element("middle@0", "div", "middle", vec![child], middle_style);
    let root = element("root@0", "section", "shell", vec![middle], vec![]);
    let expanded = expand(&model(root, vec![body_rule], vec![]), Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(middle) = &root.children[0] else {
        panic!("middle")
    };
    let sm::Node::Element(child) = &middle.children[0] else {
        panic!("child")
    };
    let weight = child
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FontWeight)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(weight, Some(sm::StyleValue::Unresolved { .. })),
        "the unproven intermediate font weight makes the inherited value unresolved: {child:#?}"
    );
}

#[test]
fn inherited_keyword_uses_a_proven_intermediate_value() {
    let middle_style = vec![direct_declaration(
        "fontWeight",
        json!({"kind":"number","value":500.0}),
        "font-weight:500;",
    )];
    let child_style = vec![direct_declaration(
        "fontWeight",
        json!({"kind":"keyword","value":"inherit"}),
        "font-weight:inherit;",
    )];
    let child = element("child@0", "span", "child", vec![], child_style);
    let middle = element("middle@0", "div", "middle", vec![child], middle_style);
    let root = element("root@0", "section", "shell", vec![middle], vec![]);
    let dummy = width_rule("r1", json!({"compounds":[class(&["unused"])]}), 1, 1.0);
    let expanded = expand(&model(root, vec![dummy], vec![]), Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(middle) = &root.children[0] else {
        panic!("middle")
    };
    let sm::Node::Element(child) = &middle.children[0] else {
        panic!("child")
    };
    let weight = child
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FontWeight)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(weight, Some(sm::StyleValue::Number { value }) if *value == 500.0),
        "the child inherits the intermediate element's proven weight: {child:#?}"
    );
}

#[test]
fn inherited_keyword_walks_absent_intermediate_values_to_the_initial_value() {
    let child_style = vec![
        direct_declaration(
            "fontWeight",
            json!({"kind":"keyword","value":"inherit"}),
            "font-weight:inherit;",
        ),
        direct_declaration(
            "letterSpacing",
            json!({"kind":"keyword","value":"inherit"}),
            "letter-spacing:inherit;",
        ),
    ];
    let child = element("child@0", "span", "child", vec![], child_style);
    let middle = element("middle@0", "div", "middle", vec![child], vec![]);
    let root = element("root@0", "section", "shell", vec![middle], vec![]);
    let dummy = width_rule("r1", json!({"compounds":[class(&["unused"])]}), 1, 1.0);
    let expanded = expand(&model(root, vec![dummy], vec![]), Some(800.0));
    let child = nested_target(&expanded.model, &[0, 0]);
    for (property, expected) in [
        (sm::StyleProperty::FontWeight, "400"),
        (sm::StyleProperty::LetterSpacing, "normal"),
    ] {
        let value = child
            .style
            .iter()
            .find(|declaration| declaration.property == property)
            .map(|declaration| &declaration.value);
        let proven = match (value, expected) {
            (Some(sm::StyleValue::Number { value }), "400") => *value == 400.0,
            (Some(sm::StyleValue::Keyword { value }), "normal") => value == "normal",
            _ => false,
        };
        assert!(
            proven,
            "{property:?} must inherit through absent intermediate declarations up to the root initial value: {child:#?}"
        );
    }
}

#[test]
fn sibling_combinators_use_closed_tree_order() {
    for combinator in ["adjacent-sibling", "general-sibling"] {
        let mut sibling_rule = rule(
            "r1",
            "sibling",
            json!({"compounds":[class(&["before"]),class(&["card"])],"combinators":[combinator]}),
            ([0, 2, 0], None, 1, false),
            "width",
            vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
            json!(null),
        );
        sibling_rule["matchLimits"] = json!([format!("{combinator}-combinator")]);
        let target_decl = declaration("width", "width");
        let before = element("before@0", "span", "before", vec![], vec![]);
        let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
        let root = element(
            "root@0",
            "section",
            "shell",
            vec![before, target_node],
            vec![],
        );
        let expanded = expand(&model(root, vec![sibling_rule], vec![]), Some(800.0));
        let sm::Node::Element(root) = &expanded.model.components[0].root else {
            panic!("root")
        };
        let sm::Node::Element(target) = &root.children[1] else {
            panic!("target")
        };
        assert!(
            matches!(width(target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
            "{combinator} must match the closed preceding sibling order: {target:#?}"
        );
    }
}

#[test]
fn uncertain_child_order_keeps_sibling_combinators_unresolved() {
    let base = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0);
    let mut sibling_rule = rule(
        "r2",
        "sibling",
        json!({"compounds":[class(&["before"]),class(&["card"])],"combinators":["adjacent-sibling"]}),
        ([0, 2, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    sibling_rule["matchLimits"] = json!(["adjacent-sibling-combinator"]);
    let before = element("before@0", "span", "before", vec![], vec![]);
    let placeholder = json!({
        "kind":"placeholder","id":"placeholder@0","reason":"runtime child",
        "location":location(),
    });
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element(
        "root@0",
        "section",
        "shell",
        vec![before, placeholder, target_node],
        vec![],
    );
    let expanded = expand(&model(root, vec![base, sibling_rule], vec![]), Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(target) = &root.children[2] else {
        panic!("target")
    };
    assert!(
        matches!(width(target), Some(sm::StyleValue::Unresolved { .. })),
        "an uncertain child position must not prove or disprove the adjacent sibling: {target:#?}"
    );
}

#[test]
fn autofocus_focusability_uses_contenteditable_and_inert_evidence() {
    let make_focus_rule = || {
        rule(
            "r1",
            ".card:focus",
            json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"focus"}]}]}),
            ([0, 2, 0], None, 1, false),
            "width",
            vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
            json!(null),
        )
    };
    let make = |editable: Value, inert: Option<Value>| {
        let target_decl = declaration("width", "width");
        let mut target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
        target_node["props"]["autoFocus"] = json!({"kind":"literal","value":true});
        target_node["props"]["contentEditable"] = json!({"kind":"literal","value":editable});
        if let Some(inert) = inert {
            target_node["props"]["inert"] = json!({"kind":"literal","value":inert});
        }
        element("root@0", "section", "shell", vec![target_node], vec![])
    };
    let with_document = |root: Value, focus_rule: Value| {
        let mut source = model(root, vec![focus_rule], vec![]);
        let mut body_node = element("body@0", "body", "", vec![], vec![]);
        body_node["location"] =
            json!({"file":"src/test.tsx","line":3,"column":1,"start":20,"end":30});
        let mut html_node = element("html@0", "html", "", vec![body_node], vec![]);
        html_node["location"] =
            json!({"file":"src/test.tsx","line":2,"column":1,"start":10,"end":40});
        let document: sm::Component = serde_json::from_value(json!({
            "id":"document","name":"document","location":location(),
            "root":html_node,
        }))
        .expect("document component");
        source.components.push(document);
        source
    };
    let editable = expand(
        &with_document(make(Value::Bool(true), None), make_focus_rule()),
        Some(800.0),
    );
    assert!(
        matches!(width(&target(&editable.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "a rendered contenteditable autofocus target is focusable"
    );
    for (editable, inert) in [
        (Value::Bool(false), None),
        (Value::Bool(true), Some(Value::Bool(true))),
    ] {
        let expanded = expand(
            &with_document(make(editable, inert), make_focus_rule()),
            Some(800.0),
        );
        assert!(
            width(&target(&expanded.model)).is_none(),
            "contenteditable=false or an inert target cannot be the autofocus target"
        );
    }
}

#[test]
fn closed_finite_class_evidence_preserves_maybe_alternatives() {
    fn slot(component: &str, name: &str) -> Value {
        json!({
            "id":format!("{component}.{name}"),"name":name,"kind":"prop",
            "type":{"kind":"unknown"},"source":name,"origin":"syntax","location":location(),
        })
    }
    let mut child_root = element(
        "child@0",
        "div",
        "",
        vec![],
        vec![declaration("width", "width")],
    );
    child_root["props"]["className"] = json!({
        "kind":"conditional",
        "condition":{"kind":"slot","slot":"child.capture","path":[]},
        "consequent":{"kind":"literal","value":"capture-frame"},
        "alternate":{"kind":"literal","value":"model-frame-shell"},
    });
    let child = json!({
        "id":"child","name":"child","location":location(),
        "slots":[slot("child","capture")],"root":child_root,
    });
    let instance = json!({
        "kind":"instance","id":"instance@0","component":"child","props":{},"location":location(),
    });
    let root = element("root@0", "section", "shell", vec![instance], vec![]);
    let root_component = json!({"id":"root","name":"root","location":location(),"root":root});
    let source = model_components(
        vec![child, root_component],
        vec![width_rule(
            "r1",
            json!({"compounds":[class(&["capture-frame"])]}),
            1,
            42.0,
        )],
        vec![],
    );
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(child) = &root.children[0] else {
        panic!("expanded child")
    };
    assert!(
        matches!(width(child), Some(sm::StyleValue::Unresolved { .. })),
        "a closed finite maybe class is uncertain, not proven absent: {child:#?}"
    );
}

#[test]
fn pseudo_element_subject_rules_never_style_the_originating_element() {
    let pseudo_ast = json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"before","element":true}]}]});
    let mut pseudo_rule = width_rule("r2", pseudo_ast, 2, 42.0);
    pseudo_rule["matchLimits"] = json!(["pseudo-element:before"]);
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(
        root,
        vec![
            width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0),
            pseudo_rule,
        ],
        vec![],
    );
    let expanded = expand(&source, Some(800.0));
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "the pseudo-element rule must be excluded even when it is later in source order"
    );
}

#[test]
fn exact_instance_class_closure_proves_unpassed_caller_classes_absent() {
    fn slot(component: &str, name: &str) -> Value {
        json!({
            "id":format!("{component}.{name}"),"name":name,"kind":"prop",
            "type":{"kind":"unknown"},"source":name,"origin":"syntax","location":location(),
        })
    }
    let mut child_root = element(
        "child@0",
        "div",
        "base",
        vec![],
        vec![declaration("width", "width")],
    );
    child_root["props"]["className"] = json!({"kind":"array","items":[
        {"kind":"literal","value":"base"},
        {"kind":"slot","slot":"child.className"},
    ]});
    let child = json!({
        "id":"child","name":"child","location":location(),
        "slots":[slot("child","className")],"root":child_root,
    });
    let instance = json!({
        "kind":"instance","id":"instance@0","component":"child","props":{},"location":location(),
    });
    let root = element("root@0", "section", "shell", vec![instance], vec![]);
    let root_component = json!({"id":"root","name":"root","location":location(),"root":root});
    let source = model_components(
        vec![child, root_component],
        vec![
            width_rule("r1", json!({"compounds":[class(&["base"])]}), 1, 10.0),
            width_rule("r2", json!({"compounds":[class(&["caller"])]}), 2, 42.0),
        ],
        vec![],
    );
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(child) = &root.children[0] else {
        panic!("expanded child")
    };
    assert!(
        matches!(width(child), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "an omitted className prop closes the exact-instance class list: {child:#?}"
    );
}

#[test]
fn a_definite_mismatch_disproves_a_partially_opaque_selector() {
    let base = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0);
    let mut opaque_challenger = rule(
        "r2",
        ".card.missing:broken(",
        json!({"compounds":[{"classes":["card","missing"]}],"parseError":true}),
        ([0, 2, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    opaque_challenger["matchLimits"] = json!(["selector-parse-error"]);
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![base, opaque_challenger], vec![]),
        Some(800.0),
    );
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "the parsed required class is absent, so the partially opaque challenger cannot match"
    );
}

fn has_relative_width(before: Vec<Value>, after: Vec<Value>, nested: Value) -> sm::StyleValue {
    has_relative_width_with_anchor_children(vec![], before, after, nested)
}

fn has_relative_width_with_anchor_children(
    anchor_extra_children: Vec<Value>,
    before: Vec<Value>,
    after: Vec<Value>,
    nested: Value,
) -> sm::StyleValue {
    let target_decl = declaration("width", "width");
    let probe = element("probe@0", "span", "probe", vec![], vec![target_decl]);
    let mut anchor_children = vec![probe];
    anchor_children.extend(anchor_extra_children);
    let anchor = element("anchor@0", "div", "anchor", anchor_children, vec![]);
    let anchor_index = before.len();
    let mut children = before;
    children.push(anchor);
    children.extend(after);
    let root = element("root@0", "section", "shell", children, vec![]);
    let mut challenger = rule(
        "r2",
        ".anchor:has(rel) .probe",
        json!({"compounds":[
            {"classes":["anchor"],"pseudoClasses":[{"name":"has","selectors":[nested]}]},
            class(&["probe"]),
        ],"combinators":["descendant"]}),
        ([0, 3, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":17.0,"unit":"px"}})],
        json!(null),
    );
    challenger["matchLimits"] = json!([":has()"]);
    let base = width_rule("r1", json!({"compounds":[class(&["probe"])]}), 1, 10.0);
    let expanded = expand(&model(root, vec![base, challenger], vec![]), Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(anchor) = &root.children[anchor_index] else {
        panic!("anchor")
    };
    let sm::Node::Element(probe) = &anchor.children[0] else {
        panic!("probe")
    };
    width(probe).cloned().expect("probe width")
}

fn sibling_element(id: &str, class_name: &str, children: Vec<Value>) -> Value {
    element(id, "div", class_name, children, vec![])
}

fn proven_width(value: &sm::StyleValue, expected: f64, label: &str) {
    assert!(
        matches!(value, sm::StyleValue::Length { value, .. } if *value == expected),
        "{label}: expected width {expected}, got {value:?}"
    );
}

#[test]
fn has_relative_sibling_combinators_use_following_closed_tree_order() {
    let x = || sibling_element("x@0", "x", vec![]);
    let other = || sibling_element("other@0", "other", vec![]);
    let adjacent = json!({
        "compounds":[class(&["x"])],
        "relativeCombinator":"adjacent-sibling",
    });
    let general = json!({
        "compounds":[class(&["x"])],
        "relativeCombinator":"general-sibling",
    });

    proven_width(
        &has_relative_width(vec![], vec![x()], adjacent.clone()),
        17.0,
        "adjacent hit",
    );
    proven_width(
        &has_relative_width(vec![], vec![other(), x()], adjacent),
        10.0,
        "adjacent sibling skips a later non-adjacent match",
    );
    proven_width(
        &has_relative_width(vec![], vec![other(), x()], general.clone()),
        17.0,
        "general sibling hit",
    );
    proven_width(
        &has_relative_width(vec![x()], vec![other()], general),
        10.0,
        "general sibling ignores preceding siblings",
    );
}

#[test]
fn has_relative_sibling_combinators_continue_mixed_chains() {
    let a_with_b = || sibling_element("a@0", "a", vec![sibling_element("b@0", "b", vec![])]);
    let a_with_c = || sibling_element("a@0", "a", vec![sibling_element("c@0", "c", vec![])]);
    let other = || sibling_element("other@0", "other", vec![]);
    let adjacent_child = json!({
        "compounds":[class(&["a"]),class(&["b"])],
        "combinators":["child"],
        "relativeCombinator":"adjacent-sibling",
    });
    let general_descendant = json!({
        "compounds":[class(&["a"]),class(&["b"])],
        "combinators":["descendant"],
        "relativeCombinator":"general-sibling",
    });

    proven_width(
        &has_relative_width(vec![], vec![a_with_b()], adjacent_child.clone()),
        17.0,
        "adjacent mixed-chain hit",
    );
    proven_width(
        &has_relative_width(vec![], vec![a_with_c()], adjacent_child),
        10.0,
        "adjacent mixed-chain child miss",
    );
    proven_width(
        &has_relative_width(
            vec![],
            vec![other(), a_with_b()],
            general_descendant.clone(),
        ),
        17.0,
        "general mixed-chain hit",
    );
    proven_width(
        &has_relative_width(vec![], vec![other(), a_with_c()], general_descendant),
        10.0,
        "general mixed-chain descendant miss",
    );

    let child_descendant = json!({
        "compounds":[class(&["a"]),class(&["b"])],
        "combinators":["descendant"],
        "relativeCombinator":"child",
    });
    proven_width(
        &has_relative_width_with_anchor_children(
            vec![a_with_b()],
            vec![],
            vec![],
            child_descendant,
        ),
        17.0,
        "child relative mixed-chain hit",
    );
}

#[test]
fn has_relative_sibling_popover_state_is_proven_open_or_closed() {
    let popover = |open: Option<bool>| {
        let mut node = sibling_element("pop@0", "pop", vec![]);
        node["props"]["popover"] = json!({"kind":"literal","value":""});
        if let Some(open) = open {
            node["props"]["data-dui-popover-open"] =
                json!({"kind":"literal","value":if open { "true" } else { "false" }});
        }
        node
    };
    let nested = json!({
        "compounds":[{"classes":["pop"],"pseudoClasses":[{"name":"popover-open"}]}],
        "relativeCombinator":"adjacent-sibling",
    });

    proven_width(
        &has_relative_width(vec![], vec![popover(None)], nested.clone()),
        10.0,
        "a statically closed popover does not match :popover-open",
    );
    proven_width(
        &has_relative_width(vec![], vec![popover(Some(true))], nested),
        17.0,
        "an observed open popover matches :popover-open",
    );
}

#[test]
fn opaque_component_sibling_keeps_has_relative_sibling_unresolved() {
    let opaque = json!({
        "kind":"element","id":"opaque@0","tag":"RuntimeIcon","module":"runtime-icon-package",
        "props":{},"style":[],"children":[],"location":location(),
    });
    let nested = json!({
        "compounds":[{"tag":"svg"}],
        "relativeCombinator":"adjacent-sibling",
    });
    let value = has_relative_width(vec![], vec![opaque], nested);
    assert!(
        matches!(value, sm::StyleValue::Unresolved { .. }),
        "an opaque sibling must not prove or disprove the relative selector: {value:?}"
    );
}

#[test]
fn uncertain_child_order_keeps_has_relative_sibling_unresolved() {
    let placeholder = json!({
        "kind":"placeholder","id":"placeholder@0","reason":"runtime child",
        "location":location(),
    });
    let x = sibling_element("x@0", "x", vec![]);
    let nested = json!({
        "compounds":[class(&["x"])],
        "relativeCombinator":"adjacent-sibling",
    });
    let value = has_relative_width(vec![], vec![placeholder, x], nested);
    assert!(
        matches!(value, sm::StyleValue::Unresolved { .. }),
        "an uncertain following sibling position must keep the cascade unresolved: {value:?}"
    );
}

#[test]
fn has_uses_the_concrete_expanded_render_tree_for_placeholders() {
    let mut has_rule = rule(
        "r2",
        ".card:has(.inside)",
        json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"has","selectors":[{"compounds":[class(&["inside"])]}]}]}]}),
        ([0, 3, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    has_rule["matchLimits"] = json!([":has()"]);
    let placeholder = json!({
        "kind":"placeholder","id":"placeholder@0","reason":"runtime child","location":location(),
    });
    let target_decl = declaration("width", "width");
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![placeholder],
        vec![target_decl],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(
        root,
        vec![
            width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0),
            has_rule,
        ],
        vec![],
    );
    let expanded = expand(&source, Some(800.0));
    assert!(
        matches!(
            width(&target(&expanded.model)),
            Some(sm::StyleValue::Length { value, .. }) if *value == 10.0
        ),
        "the placeholder is concrete replacement UI in the expanded render tree rather than proof of a matching descendant"
    );
}

#[test]
fn is_certain_branch_survives_a_cross_component_has_branch() {
    let declaration = json!({
        "property":"direction",
        "value":{"kind":"keyword","value":"row"},
        "when":{"maxWidth":{"value":768,"unit":"px"}},
        "from":{"syntax":"stylesheet","text":"flex-direction:row","location":location()},
    });
    let instance = json!({
        "kind":"instance","id":"child@0","component":"child","props":{},"children":[],"location":location(),
    });
    let root = element("root@0", "main", "a", vec![instance], vec![declaration]);
    let child_root = element("child-root@0", "span", "b", vec![], vec![]);
    let ast = json!({"compounds":[{"pseudoClasses":[{"name":"is","selectors":[
        {"compounds":[class(&["a"])]},
        {"compounds":[{"classes":["a"],"pseudoClasses":[{"name":"has","selectors":[{"compounds":[class(&["b"])]}]}]}]},
    ]}]}]});
    let mut media_rule = rule(
        "r1",
        ":is(.a,.a:has(.b))",
        ast,
        ([0, 2, 0], None, 1, false),
        "flex-direction",
        vec![json!({"cssProperty":"flex-direction","value":{"kind":"keyword","value":"column"}})],
        json!(null),
    );
    media_rule["when"] = json!([{"query":"(width<=768px)","maxWidth":{"value":768,"unit":"px"}}]);
    let source = model_components(
        vec![
            json!({"id":"root","name":"root","location":location(),"root":root}),
            json!({"id":"child","name":"child","location":location(),"root":child_root}),
        ],
        vec![media_rule],
        vec![],
    );

    let narrow = expand(&source, Some(390.0));
    let sm::Node::Element(narrow_root) = &narrow.model.components[0].root else {
        panic!("root")
    };
    let direction = narrow_root
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Direction)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(direction, Some(sm::StyleValue::Keyword { value }) if value == "column"),
        "{narrow_root:#?}"
    );
}

fn style_object_custom(target: &mut Value, name: &str, value: &str) {
    target["props"]["style"] = json!({"kind":"literal","value":{name:value}});
}

fn inline_custom_width_case(
    rules: Vec<Value>,
    inline_value: &str,
) -> (dui_expand::ExpandedModel, sm::Element) {
    let target_decl = declaration("width", "width");
    let mut target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    style_object_custom(&mut target_node, "--x", inline_value);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, rules, vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    (expanded, target)
}

#[test]
fn inline_object_custom_property_participates_without_a_stylesheet_rule() {
    let width_rule = var_width_rule("r1", 1, "var(--x, 8px)");
    let (_, target) = inline_custom_width_case(vec![width_rule], "12px");
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 12.0),
        "{target:#?}"
    );
}

#[test]
fn inline_object_custom_property_follows_normal_and_important_cascade_order() {
    let normal_custom = custom_rule(
        "r1",
        "card",
        1,
        false,
        None,
        "--x",
        json!({"kind":"length","value":6.0,"unit":"px"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--x)");
    let (_, target) = inline_custom_width_case(vec![normal_custom, width_rule], "12px");
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 12.0),
        "{target:#?}"
    );

    let important_custom = custom_rule(
        "r1",
        "card",
        1,
        true,
        None,
        "--x",
        json!({"kind":"length","value":6.0,"unit":"px"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--x)");
    let (_, target) = inline_custom_width_case(vec![important_custom, width_rule], "12px");
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 6.0),
        "{target:#?}"
    );
}

fn raw_background_rule(id: &str, css_property: &str, order: u32, text: &str) -> Value {
    rule(
        id,
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, order, false),
        css_property,
        vec![
            json!({"cssProperty":css_property,"value":{"kind":"unresolved","text":text,"reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    )
}

fn fill_layers(target: &sm::Element) -> Option<&sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FillLayers)
        .map(|declaration| &declaration.value)
}

#[test]
fn built_background_clip_completes_the_background_model_property() {
    let mut clip_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 0.0);
    clip_rule["declarations"] = json!([{
        "cssProperty":"background-clip","important":false,
        "longhands":[{"cssProperty":"background-clip","value":{"kind":"keyword","value":"padding-box"}}],
        "omittedLonghandResets":[],
        "from":{"syntax":"stylesheet","text":"background-clip:padding-box","location":location()}
    }]);
    let target_decl = declaration("backgroundClip", "background-clip");
    let target_node = element("target@0", "button", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, vec![clip_rule], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        target.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::BackgroundClip
                && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "padding-box")
        }),
        "background-clip must be representable independently of image fill layers: {target:#?}"
    );
}

#[test]
fn substituted_background_image_parses_as_fill_layers() {
    let dot = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--dot",
        json!({"kind":"color","value":"#ffffff14"}),
    );
    let image = raw_background_rule(
        "r2",
        "background-image",
        2,
        "radial-gradient(var(--dot) 1px, transparent 1px)",
    );
    let target_decl = declaration("fillLayers", "background-image");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![dot, image], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let Some(sm::StyleValue::FillLayers { layers }) = fill_layers(&target) else {
        panic!("fill layers did not resolve: {target:#?}")
    };
    assert_eq!(layers.len(), 1);
    assert!(
        matches!(&layers[0].paint, sm::FillPaint::RadialGradient { stops, .. } if stops.len() == 2),
        "{layers:#?}"
    );
}

#[test]
fn independent_background_size_composes_with_the_winning_image_layers() {
    let color = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--c",
        json!({"kind":"color","value":"#ff0000ff"}),
    );
    let size = custom_rule(
        "r2",
        "shell",
        2,
        false,
        None,
        "--s",
        json!({"kind":"length","value":20.0,"unit":"px"}),
    );
    let image = raw_background_rule(
        "r3",
        "background-image",
        3,
        "linear-gradient(var(--c) 1px, transparent 1px)",
    );
    let size_rule = raw_background_rule("r4", "background-size", 4, "var(--s) var(--s)");
    let target_decl = declaration("fillLayers", "background-image");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![color, size, image, size_rule], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let Some(sm::StyleValue::FillLayers { layers }) = fill_layers(&target) else {
        panic!("fill layers did not resolve: {target:#?}")
    };
    assert_eq!(layers.len(), 1);
    assert!(
        matches!(
            &layers[0].size,
            Some(sm::FillSize::Explicit {
                width: Some(sm::Length {
                    value: 20.0,
                    unit: sm::LengthUnit::Px
                }),
                height: Some(sm::Length {
                    value: 20.0,
                    unit: sm::LengthUnit::Px
                }),
            })
        ),
        "{layers:#?}"
    );
}

/// One built rule whose declaration is expanded exactly as extraction expands it.
fn built_css_rule(id: &str, order: u32, css_property: &str, text: &str) -> Value {
    let from = sm::StyleSource {
        syntax: sm::StyleSyntax::Stylesheet,
        text: format!("{css_property}:{text}"),
        location: serde_json::from_value(location()).expect("location"),
    };
    let declaration = dui_css::expand_declaration(css_property, text, false, from);
    let mut rule = width_rule(id, json!({"compounds":[class(&["card"])]}), order, 0.0);
    rule["declarations"] = json!([serde_json::to_value(declaration).expect("declaration")]);
    rule
}

fn composed_mask(rules: Vec<Value>) -> sm::StyleValue {
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("maskLayers", "mask-image")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, rules, vec![]), Some(800.0));
    target(&expanded.model)
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::MaskLayers)
        .map(|declaration| declaration.value.clone())
        .expect("maskLayers")
}

#[test]
fn mask_geometry_survives_custom_property_substitution() {
    let once = sm::FillRepeat {
        x: sm::FillRepeatMode::NoRepeat,
        y: sm::FillRepeatMode::NoRepeat,
    };
    let twenty = sm::FillSize::Explicit {
        width: Some(sm::Length {
            value: 20.0,
            unit: sm::LengthUnit::Px,
        }),
        height: None,
    };
    // A substituted shorthand keeps its repeat, position and size.
    let value = composed_mask(vec![
        built_css_rule("r1", 1, "--icon", "url(a.svg)"),
        built_css_rule("r2", 2, "mask", "var(--icon) no-repeat center / 20px"),
    ]);
    let sm::StyleValue::FillLayers { layers } = &value else {
        panic!("{value:#?}")
    };
    assert_eq!(layers[0].repeat, Some(once), "{layers:#?}");
    assert_eq!(layers[0].size, Some(twenty.clone()), "{layers:#?}");
    // A substituted longhand applies like a declared one.
    let value = composed_mask(vec![
        built_css_rule("r1", 1, "--s", "20px"),
        built_css_rule("r2", 2, "mask-image", "url(a.svg)"),
        built_css_rule("r3", 3, "mask-size", "var(--s)"),
    ]);
    let sm::StyleValue::FillLayers { layers } = &value else {
        panic!("{value:#?}")
    };
    assert_eq!(layers[0].size, Some(twenty), "{layers:#?}");
}

#[test]
fn inline_mask_longhands_combine_with_the_stylesheet_mask() {
    let inline = |text: &str| {
        let mut input = dui_css::mask::MaskInput::default();
        for piece in text.split(';') {
            if let Some((name, value)) = piece.split_once(':') {
                input.push(name.trim(), value.trim());
            }
        }
        let (value, _) = input.inline_value();
        json!({
            "property":"maskLayers",
            "value":serde_json::to_value(value).expect("value"),
            "from":{"syntax":"inline","text":text,"location":location()},
        })
    };
    let layer = |rules: Vec<Value>, inline_text: &str| {
        let target_node = element(
            "target@0",
            "div",
            "card",
            vec![],
            vec![declaration("maskLayers", "mask-image"), inline(inline_text)],
        );
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let expanded = expand(&model(root, rules, vec![]), Some(800.0));
        let values: Vec<_> = target(&expanded.model)
            .style
            .iter()
            .filter(|declaration| declaration.property == sm::StyleProperty::MaskLayers)
            .map(|declaration| declaration.value.clone())
            .collect();
        let Some(sm::StyleValue::FillLayers { layers }) = values.last() else {
            panic!("{values:#?}")
        };
        layers.clone()
    };
    // The inline size applies to the stylesheet image instead of removing the mask.
    let layers = layer(
        vec![built_css_rule("r1", 1, "mask-image", "url(a.svg)")],
        "mask-size: 20px",
    );
    assert_eq!(layers.len(), 1, "{layers:#?}");
    assert!(matches!(
        layers[0].size,
        Some(sm::FillSize::Explicit { .. })
    ));
    // The inline image takes the stylesheet geometry.
    let layers = layer(
        vec![
            built_css_rule("r1", 1, "mask-size", "contain"),
            built_css_rule("r2", 2, "mask-repeat", "no-repeat"),
        ],
        "mask-image: url(x.svg)",
    );
    assert_eq!(layers[0].size, Some(sm::FillSize::Contain), "{layers:#?}");
    assert_eq!(
        layers[0].repeat.as_ref().map(|repeat| repeat.x),
        Some(sm::FillRepeatMode::NoRepeat)
    );
}

#[test]
fn inline_mask_longhands_lose_only_to_important_stylesheet_longhands() {
    // css-4: importance is compared per longhand, in both directions.
    let important = |id: &str, order: u32, css_property: &str, text: &str| {
        let mut rule = built_css_rule(id, order, css_property, text);
        rule["important"] = json!(true);
        rule["declarations"][0]["important"] = json!(true);
        rule
    };
    let inline = |text: &str| {
        let mut input = dui_css::mask::MaskInput::default();
        for piece in text.split(';') {
            if let Some((name, value)) = piece.split_once(':') {
                input.push(name.trim(), value.trim());
            }
        }
        let (value, _) = input.inline_value();
        json!({
            "property":"maskLayers",
            "value":serde_json::to_value(value).expect("value"),
            "from":{"syntax":"inline","text":text,"location":location()},
        })
    };
    let size = |rules: Vec<Value>, inline_text: &str| {
        let target_node = element(
            "target@0",
            "div",
            "card",
            vec![],
            vec![declaration("maskLayers", "mask-image"), inline(inline_text)],
        );
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let expanded = expand(&model(root, rules, vec![]), Some(800.0));
        let values: Vec<_> = target(&expanded.model)
            .style
            .iter()
            .filter(|declaration| declaration.property == sm::StyleProperty::MaskLayers)
            .map(|declaration| declaration.value.clone())
            .collect();
        let Some(sm::StyleValue::FillLayers { layers }) = values.last() else {
            panic!("{values:#?}")
        };
        layers[0].size.clone()
    };
    let px = |value: f64| {
        Some(sm::FillSize::Explicit {
            width: Some(sm::Length {
                value,
                unit: sm::LengthUnit::Px,
            }),
            height: None,
        })
    };
    // An important stylesheet size beats the normal inline size.
    let won = size(
        vec![
            built_css_rule("r1", 1, "mask-image", "linear-gradient(red, blue)"),
            important("r2", 2, "mask-size", "10px"),
        ],
        "mask-size: 20px",
    );
    assert_eq!(won, px(10.0), "{won:#?}");
    // An important stylesheet image does not take the inline size away.
    let kept = size(
        vec![important(
            "r1",
            1,
            "mask-image",
            "linear-gradient(red, blue)",
        )],
        "mask-size: 20px",
    );
    assert_eq!(kept, px(20.0), "{kept:#?}");
    // A fully declared inline mask loses the important longhand too.
    let full = size(
        vec![important("r2", 2, "mask-size", "10px")],
        "mask: linear-gradient(red, blue) 0 0 / 20px",
    );
    assert_eq!(full, px(10.0), "{full:#?}");
}

#[test]
fn inline_background_longhands_compose_with_the_stylesheet_layers() {
    // css-3: an inline blend mode over stylesheet images, and inline images under a
    // stylesheet blend mode, both blend.
    let inline = |text: &str| {
        let mut input = dui_css::cascade::BackgroundInput::default();
        for piece in text.split(';') {
            if let Some((name, value)) = piece.split_once(':') {
                input.push(name.trim(), value.trim());
            }
        }
        let values = dui_css::cascade::compose_background(&input);
        let value = values
            .into_iter()
            .find(|(property, _)| *property == sm::StyleProperty::FillLayers)
            .map(|(_, value)| value)
            .expect("fill layers");
        json!({
            "property":"fillLayers",
            "value":serde_json::to_value(value).expect("value"),
            "from":{"syntax":"inline","text":text,"location":location()},
        })
    };
    let layers = |rules: Vec<Value>, inline_text: &str| {
        let target_node = element(
            "target@0",
            "div",
            "card",
            vec![],
            vec![
                declaration("fillLayers", "background-image"),
                inline(inline_text),
            ],
        );
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let expanded = expand(&model(root, rules, vec![]), Some(800.0));
        let values: Vec<_> = target(&expanded.model)
            .style
            .iter()
            .filter(|declaration| declaration.property == sm::StyleProperty::FillLayers)
            .map(|declaration| declaration.value.clone())
            .collect();
        let Some(sm::StyleValue::FillLayers { layers }) = values.last() else {
            panic!("{values:#?}")
        };
        layers.clone()
    };
    let images = "linear-gradient(red, red), linear-gradient(blue, blue)";
    let blended = layers(
        vec![built_css_rule("r1", 1, "background-image", images)],
        "background-blend-mode: screen",
    );
    assert_eq!(blended.len(), 2, "{blended:#?}");
    assert!(
        blended
            .iter()
            .all(|layer| layer.blend_mode == Some(sm::FillBlendMode::Screen)),
        "{blended:#?}"
    );
    let kept = layers(
        vec![built_css_rule("r1", 1, "background-blend-mode", "screen")],
        &format!("background-image: {images}"),
    );
    assert!(
        kept.iter()
            .all(|layer| layer.blend_mode == Some(sm::FillBlendMode::Screen)),
        "{kept:#?}"
    );
    // The shorthand does not reset the blend mode either; an explicit one wins.
    let shorthand = layers(
        vec![built_css_rule("r1", 1, "background-blend-mode", "screen")],
        "background: linear-gradient(red, red)",
    );
    assert_eq!(shorthand[0].blend_mode, Some(sm::FillBlendMode::Screen));
    let explicit = layers(
        vec![built_css_rule("r1", 1, "background-blend-mode", "screen")],
        "background: linear-gradient(red, red); background-blend-mode: normal",
    );
    assert_eq!(explicit[0].blend_mode, Some(sm::FillBlendMode::Normal));
}

#[test]
fn background_blend_mode_reaches_each_fill_layer_and_survives_the_shorthand() {
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("fillLayers", "background-image")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let rules = vec![
        built_css_rule("r1", 1, "background-blend-mode", "multiply, screen"),
        // The background shorthand does not reset background-blend-mode.
        built_css_rule(
            "r2",
            2,
            "background",
            "linear-gradient(red, blue), url(b.png) #808080",
        ),
    ];
    let expanded = expand(&model(root, rules, vec![]), Some(800.0));
    let value = target(&expanded.model)
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FillLayers)
        .map(|declaration| declaration.value.clone());
    let Some(sm::StyleValue::FillLayers { layers }) = &value else {
        panic!("{value:#?}")
    };
    // Painter order: the url() layer is the bottom one; the first listed mode is the top.
    assert_eq!(
        layers[1].blend_mode,
        Some(sm::FillBlendMode::Multiply),
        "{layers:#?}"
    );
    assert_eq!(
        layers[0].blend_mode,
        Some(sm::FillBlendMode::Screen),
        "{layers:#?}"
    );
    // The value is modeled, so it is neither unmodeled nor unresolved (css-2).
    let node = target(&expanded.model);
    assert!(
        !node
            .unmodeled_style
            .iter()
            .any(|entry| entry.css_property == "background-blend-mode"),
        "{:#?}",
        node.unmodeled_style
    );
    assert!(
        !node
            .unresolved_style
            .iter()
            .any(|entry| entry.css_property.as_deref() == Some("background-blend-mode")),
        "{:#?}",
        node.unresolved_style
    );
}

#[test]
fn one_substituted_keyword_reaches_the_layer_aligned_longhands() {
    // css-1: `background-blend-mode: var(--b)` with one keyword, and the same for
    // `background-repeat`.
    let layers = |rules: Vec<Value>| {
        let target_node = element(
            "target@0",
            "div",
            "card",
            vec![],
            vec![declaration("fillLayers", "background-image")],
        );
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let expanded = expand(&model(root, rules, vec![]), Some(800.0));
        match target(&expanded.model)
            .style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::FillLayers)
            .map(|declaration| declaration.value.clone())
        {
            Some(sm::StyleValue::FillLayers { layers }) => layers,
            other => panic!("{other:#?}"),
        }
    };
    let image = || {
        built_css_rule(
            "r0",
            0,
            "background-image",
            "linear-gradient(red, red), linear-gradient(blue, blue)",
        )
    };
    let blended = layers(vec![
        image(),
        built_css_rule("r1", 1, "--b", "screen"),
        built_css_rule("r2", 2, "background-blend-mode", "var(--b)"),
    ]);
    assert!(
        blended
            .iter()
            .all(|layer| layer.blend_mode == Some(sm::FillBlendMode::Screen)),
        "{blended:#?}"
    );
    let repeated = layers(vec![
        image(),
        built_css_rule("r1", 1, "--r", "no-repeat"),
        built_css_rule("r2", 2, "background-repeat", "var(--r)"),
    ]);
    let plain = layers(vec![
        image(),
        built_css_rule("r2", 2, "background-repeat", "no-repeat"),
    ]);
    assert_eq!(repeated, plain);
}

#[test]
fn animated_mask_geometry_leaves_the_composed_mask_unproven() {
    let animation = rule(
        "r3",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 3, false),
        "animation",
        vec![
            json!({"cssProperty":"animation","value":{"kind":"unresolved","text":"s 2s infinite","reason":"Cannot determine style value locally from built CSS"}}),
        ],
        json!(null),
    );
    for animated in ["mask-position", "mask"] {
        let target_node = element(
            "target@0",
            "div",
            "card",
            vec![],
            vec![declaration("maskLayers", "mask-image")],
        );
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let source = model_with_keyframes(
            root,
            vec![
                built_css_rule(
                    "r1",
                    1,
                    "mask-image",
                    "linear-gradient(90deg,#000,transparent)",
                ),
                built_css_rule("r2", 2, "mask-size", "300% 100%"),
                animation.clone(),
            ],
            vec![],
            vec![keyframes("s", &[animated])],
        );
        let expanded = expand(&source, Some(800.0));
        let value = target(&expanded.model)
            .style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::MaskLayers)
            .map(|declaration| declaration.value.clone());
        assert!(
            matches!(&value, Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"),
            "{animated}: {value:#?}"
        );
    }
}

#[test]
fn mask_longhands_compose_with_the_shorthand_in_one_cascade() {
    let shorthand = built_css_rule("r1", 1, "mask", "url(icon.svg) center / contain no-repeat");
    // A prefixed longhand declared later wins over the shorthand's own reset.
    let size = built_css_rule("r2", 2, "-webkit-mask-size", "50% 50%");
    let composite = built_css_rule("r3", 3, "mask-composite", "exclude");
    let filter = built_css_rule("r4", 4, "filter", "grayscale(1) blur(2px)");
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![
            declaration("maskLayers", "mask-image"),
            declaration("filter", "filter"),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![shorthand, size, composite, filter], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let value = |property| {
        target
            .style
            .iter()
            .find(|declaration| declaration.property == property)
            .map(|declaration| declaration.value.clone())
    };
    let Some(sm::StyleValue::FillLayers { layers }) = value(sm::StyleProperty::MaskLayers) else {
        panic!("mask layers did not resolve: {target:#?}")
    };
    let [layer] = layers.as_slice() else {
        panic!("{layers:#?}")
    };
    let half = sm::Length {
        value: 50.0,
        unit: sm::LengthUnit::Percent,
    };
    assert_eq!(
        layer.size,
        Some(sm::FillSize::Explicit {
            width: Some(half.clone()),
            height: Some(half)
        })
    );
    assert_eq!(layer.composite, Some(sm::MaskComposite::Exclude));
    assert_eq!(layer.mode, Some(sm::MaskMode::MatchSource));
    assert_eq!(layer.origin, Some(sm::FillBox::BorderBox));
    assert_eq!(
        layer.repeat,
        Some(sm::FillRepeat {
            x: sm::FillRepeatMode::NoRepeat,
            y: sm::FillRepeatMode::NoRepeat
        })
    );
    assert_eq!(
        value(sm::StyleProperty::Filter),
        Some(sm::StyleValue::Filters {
            operations: vec![
                sm::FilterOperation::Grayscale { amount: 1.0 },
                sm::FilterOperation::Blur {
                    radius: sm::Length {
                        value: 2.0,
                        unit: sm::LengthUnit::Px
                    }
                },
            ]
        })
    );
}

#[test]
fn background_size_keywords_compose_into_layer_sizes_without_axis_scalars() {
    for (raw, expected) in [("contain", "contain"), ("cover", "cover")] {
        let color = custom_rule(
            "r0",
            "shell",
            1,
            false,
            None,
            "--c",
            json!({"kind":"color","value":"#ff0000ff"}),
        );
        let image = raw_background_rule(
            "r1",
            "background-image",
            2,
            "linear-gradient(var(--c) 1px, transparent 1px)",
        );
        // Production built CSS types `background-size: contain` into a bare keyword
        // declaration, so the rule carries the typed form rather than unresolved text.
        let mut size_rule = raw_background_rule("r2", "background-size", 3, raw);
        size_rule["declarations"][0]["longhands"] = json!([
            {"cssProperty":"background-size","value":{"kind":"keyword","value":raw}}
        ]);
        let target_node = element(
            "target@0",
            "div",
            "card",
            vec![],
            vec![
                declaration("fillLayers", "background-image"),
                declaration("tileWidth", "background-size"),
                declaration("tileHeight", "background-size"),
            ],
        );
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let source = model(root, vec![color, image, size_rule], vec![]);
        let expanded = expand(&source, Some(800.0));
        let target = target(&expanded.model);
        let Some(sm::StyleValue::FillLayers { layers }) = fill_layers(&target) else {
            panic!("fill layers did not resolve: {target:#?}")
        };
        assert_eq!(layers.len(), 1);
        let kind = match &layers[0].size {
            Some(sm::FillSize::Contain) => "contain",
            Some(sm::FillSize::Cover) => "cover",
            other => panic!("expected {expected} layer size, got {other:#?}"),
        };
        assert_eq!(kind, expected);
        // CSS Backgrounds 3 §3.9 scales both axes jointly for the keywords, so no
        // per-axis tile scalar may survive as an unmodeled keyword.
        for scalar in [sm::StyleProperty::TileWidth, sm::StyleProperty::TileHeight] {
            assert!(
                !target.style.iter().any(|declaration| {
                    declaration.property == scalar
                        && matches!(&declaration.value, sm::StyleValue::Keyword { .. })
                }),
                "{raw} must not leave a keyword tile scalar: {target:#?}"
            );
        }
        for unresolved in &target.unresolved_style {
            assert!(
                !unresolved.text.contains("background-size"),
                "{raw} must not stay unresolved: {unresolved:#?}"
            );
        }
        for unmodeled in &target.unmodeled_style {
            assert!(
                !unmodeled.text.contains("background-size"),
                "{raw} must not stay unmodeled: {unmodeled:#?}"
            );
        }
    }
}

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
fn uncertain_important_custom_property_keeps_the_inline_override_unknown() {
    let mut important_custom = custom_rule(
        "r1",
        "card",
        1,
        true,
        None,
        "--x",
        json!({"kind":"length","value":6.0,"unit":"px"}),
    );
    important_custom["matchLimits"] = json!(["@supports"]);
    let width_rule = var_width_rule("r2", 2, "var(--x)");
    let (_, target) = inline_custom_width_case(vec![important_custom, width_rule], "12px");
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Unresolved { .. })),
        "{target:#?}"
    );
}

#[test]
fn shared_jsx_branch_location_still_finds_the_source_element_for_dynamic_classes() {
    let class_name = json!({
        "kind":"conditional",
        "condition":{"kind":"slot","slot":"root.flag","path":[]},
        "consequent":{"kind":"literal","value":"card tone-alert"},
        "alternate":{"kind":"literal","value":"card tone-alert"},
    });
    let shared_location = json!({"file":"src/test.tsx","line":2,"column":1,"start":2,"end":3});
    let mut target_node = element(
        "target@0",
        "div",
        "",
        vec![],
        vec![json!({
            "property":"color",
            "value":{"kind":"color","value":"#ff0000"},
            "from":{"syntax":"stylesheet","text":"color:#ff0000","location":shared_location},
        })],
    );
    target_node["props"]["className"] = class_name;
    target_node["location"] = shared_location.clone();
    let branch = json!({
        "kind":"branch","id":"branch@0",
        "on":{"kind":"literal","value":false},
        "arms":[
            {"when":{"truthy":true},"children":[{"kind":"placeholder","id":"placeholder@0","reason":"branch not taken","location":shared_location}]},
            {"when":"otherwise","children":[target_node]},
        ],
        "location":shared_location,
    });
    let root = element("root@0", "section", "shell", vec![branch], vec![]);
    let base = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#ff0000"}})],
        json!(null),
    );
    let selected = rule(
        "r2",
        ".tone-alert",
        json!({"compounds":[class(&["tone-alert"])]}),
        ([0, 1, 0], None, 2, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#123456"}})],
        json!(null),
    );
    let expanded = expand(&model(root, vec![base, selected], vec![]), Some(800.0));
    let target = target(&expanded.model);
    let color = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Color)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(color, Some(sm::StyleValue::Color { value, .. }) if value == "#123456"),
        "the source element must be found even when its JSX branch shares the location: {target:#?}"
    );
}

#[test]
fn undescribed_component_children_do_not_disprove_has_svg() {
    let icon = json!({
        "kind":"element","id":"icon@0","tag":"SearchIcon","module":"icon-package",
        "props":{"className":{"kind":"literal","value":"icon"}},
        "children":[],"location":location(),
    });
    let target_node = element("target@0", "button", "card later", vec![icon], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let plain = rule(
        "r1",
        ".later",
        json!({"compounds":[class(&["later"])]}),
        ([0, 1, 0], None, 1, false),
        "padding-inline-end",
        vec![
            json!({"cssProperty":"padding-inline-end","value":{"kind":"length","value":48,"unit":"px"}}),
        ],
        json!(null),
    );
    let has_svg = rule(
        "r2",
        ".card:has(>svg)",
        json!({"compounds":[{"classes":["card"],"pseudoClasses":[{"name":"has","argument":">svg","selectors":[{"compounds":[{"tag":"svg"}],"relativeCombinator":"child"}]}]}]}),
        ([0, 1, 1], None, 2, false),
        "padding-inline-end",
        vec![
            json!({"cssProperty":"padding-inline-end","value":{"kind":"length","value":12,"unit":"px"}}),
        ],
        json!(null),
    );
    let expanded = expand(&model(root, vec![plain, has_svg], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        !target.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::PaddingEnd
                && matches!(&declaration.value, sm::StyleValue::Length { value, .. } if *value == 48.0)
        }),
        "an opaque component child must not prove that :has(>svg) is false: {target:#?}"
    );
}

fn dynamic_class_template_model(instance_props: Value) -> sm::SourceModel {
    fn prop_slot(component: &str, name: &str) -> Value {
        json!({
            "id":format!("{component}.{name}"),"name":name,"kind":"prop","optional":true,
            "type":{"kind":"unknown"},"source":name,"origin":"syntax","location":location(),
        })
    }
    let child_location = json!({"file":"src/test.tsx","line":10,"column":1,"start":100,"end":200});
    let mut child_root = element(
        "child@0",
        "div",
        "",
        vec![],
        vec![json!({
            "property":"width",
            "value":{"kind":"length","value":42,"unit":"px"},
            "from":{"syntax":"stylesheet","text":"width:42px","location":child_location},
        })],
    );
    child_root["location"] = child_location;
    child_root["props"]["className"] = json!({
        "kind":"binary","operator":"+",
        "left":{"kind":"literal","value":"base"},
        "right":{"kind":"conditional",
            "condition":{"kind":"slot","slot":"child.className","path":[]},
            "consequent":{"kind":"binary","operator":"+",
                "left":{"kind":"literal","value":" "},
                "right":{"kind":"slot","slot":"child.className","path":[]}},
            "alternate":{"kind":"literal","value":""}},
    });
    let child = json!({
        "id":"child","name":"child","location":location(),
        "slots":[prop_slot("child","className")],"root":child_root,
    });
    let instance = json!({
        "kind":"instance","id":"instance@0","component":"child","props":instance_props,
        "location":{"file":"src/test.tsx","line":20,"column":1,"start":300,"end":400},
    });
    let root = element("root@0", "section", "shell", vec![instance], vec![]);
    let root_component = json!({"id":"root","name":"root","location":location(),"root":root});
    model_components(
        vec![child, root_component],
        vec![
            width_rule("r1", json!({"compounds":[class(&["base"])]}), 1, 10.0),
            width_rule("r2", json!({"compounds":[class(&["caller"])]}), 2, 42.0),
        ],
        vec![],
    )
}

fn expanded_instance_child(expanded: &dui_expand::ExpandedModel) -> sm::Element {
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(child) = &root.children[0] else {
        panic!("expanded child")
    };
    child.clone()
}

#[test]
fn absent_optional_class_prop_reproves_a_dynamic_template_to_the_concrete_winner() {
    let expanded = expand(&dynamic_class_template_model(json!({})), Some(800.0));
    let child = expanded_instance_child(&expanded);
    assert!(
        child
            .class_evidence
            .as_ref()
            .is_some_and(|evidence| evidence.closed),
        "the omitted optional class prop closes this instance's class evidence: {child:#?}"
    );
    assert!(
        matches!(width(&child), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "the proven instance class list must disprove the caller-only challenger: {child:#?}"
    );
}

#[test]
fn unknown_optional_class_prop_still_degrades_a_dynamic_template_to_unresolved() {
    let expanded = expand(
        &dynamic_class_template_model(json!({
            "className":{"kind":"opaque","text":"runtimeClassName","reads":[]}
        })),
        Some(800.0),
    );
    let child = expanded_instance_child(&expanded);
    assert!(
        child
            .class_evidence
            .as_ref()
            .is_some_and(|evidence| !evidence.closed),
        "an opaque caller class must keep the instance class set open: {child:#?}"
    );
    assert!(
        matches!(width(&child), Some(sm::StyleValue::Unresolved { .. })),
        "the unproven caller class keeps an equally or higher ranked candidate uncertain: {child:#?}"
    );
}

#[test]
fn evaluated_absent_source_props_prove_attributes_absent_for_the_instance() {
    fn prop_slot(component: &str, name: &str) -> Value {
        json!({
            "id":format!("{component}.{name}"),"name":name,"kind":"prop","optional":true,
            "type":{"kind":"unknown"},"source":name,"origin":"syntax","location":location(),
        })
    }
    let child_location = json!({"file":"src/test.tsx","line":30,"column":1,"start":500,"end":600});
    let mut child_root = element(
        "child@0",
        "button",
        "base",
        vec![],
        vec![declaration("width", "width")],
    );
    child_root["location"] = child_location;
    child_root["props"]["aria-pressed"] = json!({"kind":"slot","slot":"child.pressed","path":[]});
    let child = json!({
        "id":"child","name":"child","location":location(),
        "slots":[prop_slot("child","pressed")],"root":child_root,
    });
    let instance = json!({
        "kind":"instance","id":"instance@0","component":"child","props":{},
        "location":{"file":"src/test.tsx","line":40,"column":1,"start":700,"end":800},
    });
    let root = element("root@0", "section", "shell", vec![instance], vec![]);
    let root_component = json!({"id":"root","name":"root","location":location(),"root":root});
    let base = width_rule("r1", json!({"compounds":[class(&["base"])]}), 1, 10.0);
    let pressed = rule(
        "r2",
        ".base[aria-pressed=true]",
        json!({"compounds":[{"classes":["base"],"attributes":[{"name":"aria-pressed","operator":"equals","value":"true"}]}]}),
        ([0, 2, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    let expanded = expand(
        &model_components(vec![child, root_component], vec![base, pressed], vec![]),
        Some(800.0),
    );
    let child = expanded_instance_child(&expanded);
    assert!(
        matches!(width(&child), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "the omitted prop evaluates to no rendered aria attribute, so the pressed challenger is absent: {child:#?}"
    );
}

#[test]
fn open_dynamic_class_evidence_does_not_keep_guessed_stylesheet_values() {
    let shared_location = json!({"file":"src/test.tsx","line":2,"column":1,"start":2,"end":3});
    let mut target_node = element(
        "target@0",
        "div",
        "",
        vec![],
        vec![json!({
            "property":"color",
            "value":{"kind":"color","value":"#ff0000"},
            "from":{"syntax":"stylesheet","text":"color:#ff0000","location":shared_location},
        })],
    );
    target_node["propSources"] = json!([
        {"kind":"object","properties":{"className":{"kind":"opaque","text":"runtimeClassName","reads":[]}}},
    ]);
    target_node["location"] = shared_location.clone();
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let red = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#ff0000"}})],
        json!(null),
    );
    let expanded = expand(&model(root, vec![red], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        !target.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Color
                && matches!(&declaration.value, sm::StyleValue::Color { value, .. } if value == "#ff0000")
        }),
        "a dynamic class that cannot be proven closed must not preserve a guessed concrete cascade value: {target:#?}"
    );
}

#[test]
fn legacy_axis_gap_scalar_is_canonicalized_to_the_axis_longhand() {
    let shared_location = json!({"file":"src/test.tsx","line":2,"column":1,"start":2,"end":3});
    let row_gap = json!({
        "kind":"length","value":8,"unit":"px"
    });
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![
            json!({"property":"gap","value":row_gap,"from":{"syntax":"stylesheet","text":"row-gap:8px","location":shared_location}}),
            json!({"property":"rowGap","value":row_gap,"from":{"syntax":"stylesheet","text":"row-gap:8px","location":shared_location}}),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let width = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let expanded = expand(&model(root, vec![width], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        !target
            .style
            .iter()
            .any(|declaration| declaration.property == sm::StyleProperty::Gap),
        "row-gap must not claim the uniform gap scalar: {target:#?}"
    );
    assert!(
        target
            .style
            .iter()
            .any(|declaration| declaration.property == sm::StyleProperty::RowGap),
        "the axis longhand remains represented: {target:#?}"
    );
}

#[test]
fn runtime_border_width_keyword_computes_with_the_runtime_border_style() {
    let mut target_node = element("target@0", "span", "", vec![], vec![]);
    target_node["props"]["style"] = json!({
        "kind":"object","properties":{
            "borderWidth":{"kind":"literal","value":"thick"},
            "borderStyle":{"kind":"literal","value":"solid"}
        }
    });
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let width = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let expanded = expand(&model(root, vec![width], vec![]), Some(800.0));
    let target = target(&expanded.model);
    for property in [
        sm::StyleProperty::BorderWidth,
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert_border_width_px(&target, property, 5.0);
    }
}

#[test]
fn runtime_inline_border_shorthand_applies_omitted_style_resets() {
    let mut target_node = element(
        "target@0",
        "span",
        "",
        vec![],
        vec![json!({
            "property":"borderStyle",
            "value":{"kind":"keyword","value":"solid"},
            "from":{"syntax":"stylesheet","text":"border:0 solid;","location":location()},
        })],
    );
    target_node["props"]["style"] = json!({
        "kind":"object","properties":{"border":{"kind":"literal","value":"medium"}}
    });
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let width = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let expanded = expand(&model(root, vec![width], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        target.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::BorderStyle
                && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "none")
                && declaration.from.syntax == sm::StyleSyntax::Inline
        }),
        "border: medium resets the omitted border-style longhand to none: {target:#?}"
    );
    for property in [
        sm::StyleProperty::BorderWidth,
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert_border_width_px(&target, property, 0.0);
    }
}

#[test]
fn inline_grid_object_does_not_create_an_auto_fit_minimum_for_explicit_tracks() {
    use sm::StyleProperty as P;
    for (raw, typed) in [
        ("2rem repeat(3, minmax(0px,1fr))", true),
        ("2rem repeat(3, minmax(0px,1fr)) !important", false),
        ("var(--missing)", false),
    ] {
        let mut node = element("target@0", "div", "", vec![], vec![]);
        node["props"]["style"] = json!({
            "kind":"object","properties":{"gridTemplateColumns":{"kind":"literal","value":raw}}
        });
        let root = element("root@0", "section", "shell", vec![node], vec![]);
        let width = width_rule("r1", json!({"compounds":[class(&["shell"])]}), 1, 300.0);
        let expanded = expand(&model(root, vec![width], vec![]), Some(800.0));
        let el = target(&expanded.model);
        let tracks = grid_style_value(&el, P::GridTemplateColumns);
        if typed {
            assert!(
                matches!(tracks, Some(sm::StyleValue::Tracks{tracks}) if tracks.len()==4),
                "{tracks:?}"
            );
            assert!(grid_style_value(&el, P::GridColumnMinimum).is_none());
        } else {
            assert!(
                matches!(tracks, Some(sm::StyleValue::Unresolved { .. })),
                "{raw} {tracks:?}"
            );
            assert!(matches!(
                grid_style_value(&el, P::GridColumnMinimum),
                Some(sm::StyleValue::Unresolved { .. })
            ));
        }
    }
}

#[test]
fn runtime_inline_camel_case_string_keeps_css_declaration_source() {
    let mut target_node = element("target@0", "span", "", vec![], vec![]);
    target_node["props"]["style"] = json!({
        "kind":"object","properties":{"marginTop":{"kind":"literal","value":"10px"}}
    });
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let width = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let expanded = expand(&model(root, vec![width], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        target.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::MarginTop
                && matches!(&declaration.value, sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if *value == 10.0)
                && declaration.from.text == "margin-top: 10px;"
        }),
        "runtime marginTop keeps a CSS declaration as its inline provenance: {target:#?}"
    );
}

#[test]
fn repeated_component_instances_each_keep_closed_dom_attribute_proof() {
    let base_color = rule(
        "r1",
        ".ctrl",
        json!({"compounds":[class(&["ctrl"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#191919"}})],
        json!(null),
    );
    let pressed_color = rule(
        "r2",
        ".ctrl[aria-pressed=true]",
        json!({"compounds":[{"classes":["ctrl"],"attributes":[{"name":"aria-pressed","operator":"equals","value":"true"}]}]}),
        ([0, 2, 0], None, 2, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#ffffff"}})],
        json!(null),
    );
    let icon_border = rule(
        "r3",
        "svg",
        json!({"compounds":[{"tag":"svg"}]}),
        ([0, 0, 1], None, 3, false),
        "border-top-color",
        vec![
            json!({"cssProperty":"border-top-color","value":{"kind":"keyword","value":"currentcolor"}}),
        ],
        json!(null),
    );
    let btn_loc = json!({"file":"src/test.tsx","line":10,"column":1,"start":100,"end":120});
    let svg_loc = json!({"file":"src/test.tsx","line":11,"column":1,"start":121,"end":140});
    let button_component = json!({
        "id": "src/test.tsx#Ctrl",
        "name": "Ctrl",
        "location": btn_loc,
        "slots": [{
            "id": "src/test.tsx#Ctrl.pressed",
            "name": "pressed",
            "kind": "prop",
            "type": {"kind": "boolean"},
            "optional": true,
            "origin": "syntax",
            "location": btn_loc,
        }],
        "root": {
            "kind": "element",
            "id": "src/test.tsx#Ctrl@0",
            "tag": "button",
            "props": {
                "className": {"kind": "literal", "value": "ctrl"},
                "aria-pressed": {"kind": "slot", "slot": "src/test.tsx#Ctrl.pressed"},
            },
            "style": [],
            "children": [{
                "kind": "element",
                "id": "src/test.tsx#Ctrl@0.0",
                "tag": "svg",
                "props": {},
                "style": [],
                "children": [],
                "location": svg_loc,
            }],
            "location": btn_loc,
        },
    });
    let root_component = json!({
        "id": "root",
        "name": "root",
        "location": location(),
        "root": {
            "kind": "element",
            "id": "root@0",
            "tag": "div",
            "props": {},
            "style": [],
            "children": [
                {"kind": "instance", "id": "inst@0", "component": "src/test.tsx#Ctrl", "props": {}, "children": [], "location": location()},
                {"kind": "instance", "id": "inst@1", "component": "src/test.tsx#Ctrl", "props": {}, "children": [], "location": location()},
                {"kind": "instance", "id": "inst@2", "component": "src/test.tsx#Ctrl", "props": {"pressed": {"kind": "literal", "value": true}}, "children": [], "location": location()},
            ],
            "location": location(),
        },
    });
    let mut source = model_components(
        vec![root_component, button_component],
        vec![base_color, pressed_color, icon_border],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(root) = &expanded
        .model
        .components
        .iter()
        .find(|component| component.id == "root")
        .expect("root component")
        .root
    else {
        panic!("expected root element");
    };
    let expected = ["#191919", "#191919", "#ffffff"];
    assert_eq!(root.children.len(), expected.len());
    for (index, expected_color) in expected.iter().enumerate() {
        let sm::Node::Element(button) = &root.children[index] else {
            panic!("expected button at index {index}");
        };
        assert!(
            button.style.iter().any(|declaration| {
                declaration.property == sm::StyleProperty::Color
                    && matches!(&declaration.value, sm::StyleValue::Color { value, .. } if value == expected_color)
            }),
            "button {index} should resolve color {expected_color}: {button:#?}"
        );
        let sm::Node::Element(svg) = &button.children[0] else {
            panic!("expected svg child at index {index}");
        };
        assert!(
            svg.style.iter().any(|declaration| {
                declaration.property == sm::StyleProperty::BorderTopColor
                    && matches!(&declaration.value, sm::StyleValue::Color { value, .. } if value == expected_color)
            }),
            "svg {index} should resolve currentcolor border-top-color {expected_color}: {svg:#?}"
        );
    }
}

#[test]
fn repeated_component_instances_do_not_clobber_open_spread_across_siblings() {
    let base_color = rule(
        "r1",
        ".ctrl",
        json!({"compounds":[class(&["ctrl"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#191919"}})],
        json!(null),
    );
    let pressed_color = rule(
        "r2",
        ".ctrl[aria-pressed=true]",
        json!({"compounds":[{"classes":["ctrl"],"attributes":[{"name":"aria-pressed","operator":"equals","value":"true"}]}]}),
        ([0, 2, 0], None, 2, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#ffffff"}})],
        json!(null),
    );
    let btn_loc = json!({"file":"src/test.tsx","line":10,"column":1,"start":100,"end":120});
    let button_component = json!({
        "id": "src/test.tsx#Ctrl",
        "name": "Ctrl",
        "location": btn_loc,
        "slots": [{
            "id": "src/test.tsx#Ctrl....rest",
            "name": "...rest",
            "kind": "prop",
            "type": {"kind": "unknown"},
            "origin": "syntax",
            "location": btn_loc,
        }],
        "root": {
            "kind": "element",
            "id": "src/test.tsx#Ctrl@0",
            "tag": "button",
            "propSources": [{"kind": "slot", "slot": "src/test.tsx#Ctrl....rest"}],
            "props": {
                "className": {"kind": "literal", "value": "ctrl"},
            },
            "style": [],
            "children": [],
            "location": btn_loc,
        },
    });
    let root_component = json!({
        "id": "root",
        "name": "root",
        "location": location(),
        "root": {
            "kind": "element",
            "id": "root@0",
            "tag": "div",
            "props": {},
            "style": [],
            "children": [
                {
                    "kind": "instance",
                    "id": "inst@0",
                    "component": "src/test.tsx#Ctrl",
                    "propSources": [{"kind": "opaque", "text": "dynamicProps"}],
                    "props": {},
                    "children": [],
                    "location": location(),
                },
                {
                    "kind": "instance",
                    "id": "inst@1",
                    "component": "src/test.tsx#Ctrl",
                    "props": {},
                    "children": [],
                    "location": location(),
                },
            ],
            "location": location(),
        },
    });
    let source = model_components(
        vec![root_component, button_component],
        vec![base_color, pressed_color],
        vec![],
    );
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(root) = &expanded
        .model
        .components
        .iter()
        .find(|component| component.id == "root")
        .expect("root component")
        .root
    else {
        panic!("expected root element");
    };
    let sm::Node::Element(open_button) = &root.children[0] else {
        panic!("expected first button");
    };
    assert!(
        open_button.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Color
                && matches!(declaration.value, sm::StyleValue::Unresolved { .. })
        }),
        "an instance with an unproven spread must stay unresolved even when a sibling is closed: {open_button:#?}"
    );
    let sm::Node::Element(closed_button) = &root.children[1] else {
        panic!("expected second button");
    };
    assert!(
        closed_button.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Color
                && matches!(&declaration.value, sm::StyleValue::Color { value, .. } if value == "#191919")
        }),
        "a closed sibling instance still proves color #191919: {closed_button:#?}"
    );
}

#[test]
fn unproven_prop_with_undefined_placeholder_is_not_treated_as_absent() {
    let base_color = rule(
        "r1",
        ".ctrl",
        json!({"compounds":[class(&["ctrl"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#191919"}})],
        json!(null),
    );
    let pressed_color = rule(
        "r2",
        ".ctrl[aria-pressed=true]",
        json!({"compounds":[{"classes":["ctrl"],"attributes":[{"name":"aria-pressed","operator":"equals","value":"true"}]}]}),
        ([0, 2, 0], None, 2, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#ffffff"}})],
        json!(null),
    );
    let root_component = json!({
        "id": "root",
        "name": "root",
        "location": location(),
        "slots": [{
            "id": "root.pressed",
            "name": "pressed",
            "kind": "prop",
            "type": {"kind": "boolean"},
            "optional": true,
            "origin": "syntax",
            "location": location(),
        }],
        "root": {
            "kind": "element",
            "id": "root@0",
            "tag": "button",
            "props": {
                "className": {"kind": "literal", "value": "ctrl"},
                "aria-pressed": {"kind": "slot", "slot": "root.pressed"},
            },
            "style": [],
            "children": [],
            "location": location(),
        },
    });
    let source = model_components(
        vec![root_component],
        vec![base_color, pressed_color],
        vec![],
    );
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(button) = &expanded
        .model
        .components
        .iter()
        .find(|component| component.id == "root")
        .expect("root component")
        .root
    else {
        panic!("expected root button");
    };
    assert!(
        button.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Color
                && matches!(declaration.value, sm::StyleValue::Unresolved { .. })
        }),
        "an unproven root prop must keep [aria-pressed=true] uncertain: {button:#?}"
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
fn time_dependent_execution_state_is_unresolved_not_settled() {
    let card_width = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let mut target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("width", "width")],
    );
    target_node["props"]["data-dui-time-dependent"] = json!({"kind":"literal","value":"timer"});
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![card_width], vec![]);
    let static_target = target(&expand_with_execution(&source, Some(800.0), false).model);
    assert!(
        matches!(width(&static_target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "static expansion has no execution clock: {static_target:#?}"
    );
    let executed = expand_with_execution(&source, Some(800.0), true);
    let executed_target = target(&executed.model);
    assert!(
        matches!(width(&executed_target), Some(sm::StyleValue::Unresolved { reason, .. }) if reason.starts_with("time-dependent:")),
        "a value a timer changed after time advanced is not a settled fact: {executed_target:#?}"
    );
    let unchanged = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("width", "width")],
    );
    let root = element("root@0", "section", "shell", vec![unchanged], vec![]);
    let source = model(
        root,
        vec![width_rule(
            "r1",
            json!({"compounds":[class(&["card"])]}),
            1,
            42.0,
        )],
        vec![],
    );
    let untouched = target(&expand_with_execution(&source, Some(800.0), true).model);
    assert!(
        matches!(width(&untouched), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "elements no timer touched keep their settled values: {untouched:#?}"
    );
}

fn text_align_of(element: &sm::Element) -> Option<&sm::StyleValue> {
    element
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::TextAlign)
        .map(|declaration| &declaration.value)
}

fn align_hint_case(tag: &str, align: Value) -> sm::Element {
    let label = element("label@0", "span", "label", vec![], vec![]);
    let mut hinted = element("hinted@0", tag, "hinted", vec![label], vec![]);
    hinted["props"]["align"] = align;
    let root = element("root@0", "section", "shell", vec![hinted], vec![]);
    let rules = vec![width_rule(
        "r-unused",
        json!({"compounds":[class(&["unused"])]}),
        1,
        42.0,
    )];
    let expanded = expand(&model(root, rules, vec![]), Some(800.0));
    nested_target(&expanded.model, &[0])
}

#[test]
fn html_align_presentational_hint_maps_to_text_align_per_element_kind() {
    for (tag, raw, expected) in [
        ("x-pager", "center", "center"),
        ("x-pager", "End", "end"),
        ("h2", "middle", "center"),
        ("th", "justify", "justify"),
    ] {
        let hinted = align_hint_case(tag, json!({"kind":"literal","value":raw}));
        assert!(
            matches!(text_align_of(&hinted), Some(sm::StyleValue::Keyword { value }) if value == expected),
            "{tag} align={raw} must be text-align {expected}: {hinted:#?}"
        );
    }
    for (tag, raw, expected) in [
        ("div", "middle", "-webkit-center"),
        ("td", "left", "-webkit-left"),
        ("p", "right", "-webkit-right"),
    ] {
        let block = align_hint_case(tag, json!({"kind":"literal","value":raw}));
        assert!(
            matches!(text_align_of(&block), Some(sm::StyleValue::Keyword { value }) if value == expected),
            "{tag} align={raw} must be a concrete {expected}: {block:#?}"
        );
        let child = match block.children.first() {
            Some(sm::Node::Element(child)) => child,
            _ => panic!("hinted element keeps its child: {block:#?}"),
        };
        assert!(
            matches!(text_align_of(child), Some(sm::StyleValue::Keyword { value }) if value == expected),
            "{tag} align={raw} inherits as {expected}: {child:#?}"
        );
    }
    let button = align_hint_case("button", json!({"kind":"literal","value":"left"}));
    assert!(
        !matches!(text_align_of(&button), Some(sm::StyleValue::Keyword { value }) if value == "left"),
        "form controls ignore align: {button:#?}"
    );
    let unknown = align_hint_case("x-pager", json!({"kind":"opaque","text":"position"}));
    let child = match unknown.children.first() {
        Some(sm::Node::Element(child)) => child.clone(),
        _ => panic!("hinted element keeps its child: {unknown:#?}"),
    };
    for element in [&unknown, &child] {
        assert!(
            !matches!(text_align_of(element), Some(sm::StyleValue::Keyword { .. })),
            "an unknown align value never yields a concrete alignment, own or inherited: {element:#?}"
        );
    }
}

#[test]
fn visibility_is_inherited_and_child_visible_overrides_hidden_ancestor() {
    let sheet = dui_css::StylesheetFile::parse(
        "styles/app.css",
        ".panel { visibility: hidden; } .panel .badge { visibility: visible; } main { container-type: inline-size; } @container (min-width: 100px) { .uncertain { visibility: hidden; } } .code { tab-size: 4; }".into(),
    )
    .expect("parse stylesheet");
    let cascade = dui_css::parse_file(&sheet).model;
    let leaf_hidden = element("leaf-hidden@0", "span", "note", vec![], vec![]);
    let badge_visible = element("badge@0", "span", "badge", vec![], vec![]);
    let panel = element(
        "panel@0",
        "div",
        "panel",
        vec![leaf_hidden, badge_visible],
        vec![],
    );
    let uncertain_child = element("uncertain-child@0", "span", "", vec![], vec![]);
    let uncertain = element(
        "uncertain@0",
        "div",
        "uncertain",
        vec![uncertain_child],
        vec![],
    );
    let code_inner = element("code-inner@0", "code", "", vec![], vec![]);
    let code_pre = element("code-pre@0", "pre", "code", vec![code_inner], vec![]);
    let root = element(
        "root@0",
        "main",
        "",
        vec![panel, uncertain, code_pre],
        vec![],
    );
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
    let sm::Node::Element(exp_panel) = &exp_root.children[0] else {
        panic!("panel");
    };
    let sm::Node::Element(exp_leaf) = &exp_panel.children[0] else {
        panic!("leaf");
    };
    let sm::Node::Element(exp_badge) = &exp_panel.children[1] else {
        panic!("badge");
    };
    let sm::Node::Element(exp_uncertain) = &exp_root.children[1] else {
        panic!("uncertain");
    };
    let sm::Node::Element(exp_uncertain_child) = &exp_uncertain.children[0] else {
        panic!("uncertain child");
    };
    let sm::Node::Element(exp_pre) = &exp_root.children[2] else {
        panic!("pre");
    };
    let sm::Node::Element(exp_code) = &exp_pre.children[0] else {
        panic!("code");
    };

    let vis = |el: &sm::Element| {
        el.style
            .iter()
            .find(|d| d.property == sm::StyleProperty::Visibility)
            .map(|d| d.value.clone())
    };
    assert_eq!(
        vis(exp_panel),
        Some(sm::StyleValue::Keyword {
            value: "hidden".into()
        })
    );
    assert_eq!(
        vis(exp_leaf),
        Some(sm::StyleValue::Keyword {
            value: "hidden".into()
        }),
        "child without visibility must inherit hidden from ancestor"
    );
    assert_eq!(
        vis(exp_badge),
        Some(sm::StyleValue::Keyword {
            value: "visible".into()
        }),
        "child with explicit visibility: visible must override hidden ancestor"
    );
    assert!(
        matches!(vis(exp_uncertain), Some(sm::StyleValue::Unresolved { .. })),
        "unresolvable visibility must remain unresolved: {exp_uncertain:#?}"
    );
    assert!(
        matches!(
            vis(exp_uncertain_child),
            Some(sm::StyleValue::Unresolved { .. })
        ),
        "child of unresolved visibility must remain unresolved rather than defaulting to visible: {exp_uncertain_child:#?}"
    );
    let tab_size = |el: &sm::Element| {
        el.style
            .iter()
            .find(|d| d.property == sm::StyleProperty::TabSize)
            .map(|d| d.value.clone())
    };
    assert_eq!(
        tab_size(exp_pre),
        Some(sm::StyleValue::Number { value: 4.0 })
    );
    assert_eq!(
        tab_size(exp_code),
        Some(sm::StyleValue::Number { value: 4.0 }),
        "tab-size must inherit into code child"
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

fn outline_target(css: &str) -> sm::Element {
    let sheet =
        dui_css::StylesheetFile::parse("styles/app.css", css.into()).expect("parse stylesheet");
    let cascade = dui_css::parse_file(&sheet).model;
    let ring = element("ring@0", "div", "ring", vec![], vec![]);
    let root = element("root@0", "main", "", vec![ring], vec![]);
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
    let sm::Node::Element(exp_ring) = &exp_root.children[0] else {
        panic!("ring");
    };
    exp_ring.clone()
}

fn outline_value(target: &sm::Element, property: sm::StyleProperty) -> Option<sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == property)
        .map(|declaration| declaration.value.clone())
}

fn px(value: Option<sm::StyleValue>) -> Option<f64> {
    match value {
        Some(sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        }) => Some(value),
        _ => None,
    }
}

#[test]
fn stylesheet_outline_longhands_are_modeled_not_unmodeled() {
    let ring = outline_target(
        ".ring { outline-width: 2px; outline-style: dashed; outline-color: #112233; outline-offset: -2px; }",
    );
    assert_eq!(
        px(outline_value(&ring, sm::StyleProperty::OutlineWidth)),
        Some(2.0),
        "{ring:#?}"
    );
    assert!(
        matches!(
            outline_value(&ring, sm::StyleProperty::OutlineStyle),
            Some(sm::StyleValue::Keyword { value }) if value == "dashed"
        ),
        "{ring:#?}"
    );
    assert!(
        matches!(
            outline_value(&ring, sm::StyleProperty::OutlineColor),
            Some(sm::StyleValue::Color { ref value, .. }) if value == "#112233"
        ),
        "{ring:#?}"
    );
    assert_eq!(
        px(outline_value(&ring, sm::StyleProperty::OutlineOffset)),
        Some(-2.0),
        "negative offsets are signed lengths: {ring:#?}"
    );
    assert!(
        ring.unmodeled_style
            .iter()
            .all(|entry| !entry.css_property.starts_with("outline")),
        "modeled outline properties must not be recorded as unmodeled: {ring:#?}"
    );
}

#[test]
fn outline_shorthand_decomposes_and_resolves_auto_color_to_currentcolor() {
    let ring = outline_target(".ring { outline: 1px solid red; outline-offset: 2px; }");
    assert_eq!(
        px(outline_value(&ring, sm::StyleProperty::OutlineWidth)),
        Some(1.0),
        "{ring:#?}"
    );
    assert!(
        matches!(
            outline_value(&ring, sm::StyleProperty::OutlineColor),
            Some(sm::StyleValue::Color { ref value, .. }) if value == "#ff0000"
        ),
        "{ring:#?}"
    );
    assert_eq!(
        px(outline_value(&ring, sm::StyleProperty::OutlineOffset)),
        Some(2.0),
        "{ring:#?}"
    );

    // CSS Basic User Interface 4 §4.4: with a concrete non-auto style, the omitted
    // color's initial `auto` computes to currentColor.
    let current = outline_target(".ring { outline: 2px solid; color: #336699; }");
    assert!(
        matches!(
            outline_value(&current, sm::StyleProperty::OutlineColor),
            Some(sm::StyleValue::Color { ref value, .. }) if value == "#336699"
        ),
        "auto must resolve to the element color: {current:#?}"
    );
    assert_eq!(
        px(outline_value(&current, sm::StyleProperty::OutlineWidth)),
        Some(2.0),
        "{current:#?}"
    );
}

#[test]
fn outline_width_keywords_compute_to_reference_lengths() {
    for (keyword, expected) in [("thin", 1.0), ("medium", 3.0), ("thick", 5.0)] {
        let ring = outline_target(&format!(".ring {{ outline: {keyword} solid red; }}"));
        assert_eq!(
            px(outline_value(&ring, sm::StyleProperty::OutlineWidth)),
            Some(expected),
            "{keyword}: {ring:#?}"
        );
    }
    // The shorthand reset of an omitted width is the initial medium, which computes
    // to the same reference length.
    let ring = outline_target(".ring { outline: dashed red; }");
    assert_eq!(
        px(outline_value(&ring, sm::StyleProperty::OutlineWidth)),
        Some(3.0),
        "{ring:#?}"
    );
}

#[test]
fn outline_auto_is_the_focus_ring_in_the_color_of_the_text() {
    let ring = outline_target(".ring { outline-style: auto; outline-width: 1px; }");
    assert!(
        matches!(
            outline_value(&ring, sm::StyleProperty::OutlineStyle),
            Some(sm::StyleValue::Keyword { ref value }) if value == "auto"
        ),
        "{ring:#?}"
    );
    // Measured in Chrome: the omitted color is that of the text.
    let shorthand = outline_target(".ring { outline: 2px auto; color: #336699; }");
    assert!(
        matches!(
            outline_value(&shorthand, sm::StyleProperty::OutlineColor),
            Some(sm::StyleValue::Color { ref value, .. }) if value == "#336699"
        ),
        "{shorthand:#?}"
    );
    assert_eq!(
        px(outline_value(&shorthand, sm::StyleProperty::OutlineWidth)),
        Some(2.0),
        "{shorthand:#?}"
    );
}

#[test]
fn an_element_that_may_get_attributes_later_has_no_focus_ring() {
    // HTML §6.6.7: only `autofocus` gives a loaded page a focus. A script that may add
    // attributes is no reason to doubt the outline of every element.
    let ring = element("ring@0", "button", "ring", vec![], vec![]);
    let root = element("root@0", "main", "", vec![ring], vec![]);
    let space = json!({"kind":"length","unit":"px","value":12.0});
    let rule = custom_rule("r1", "parent", 1, false, None, "--gap", space);
    let mut source = model(root, vec![rule], vec![]);
    let sm::Node::Element(root) = &mut source.components[0].root else {
        panic!("root");
    };
    root.prop_sources =
        vec![serde_json::from_value(json!({"kind":"opaque","text":"rest"})).expect("spread")];
    let ring = target(&expand(&source, Some(800.0)).model);
    let outline = outline_value(&ring, sm::StyleProperty::OutlineStyle);
    assert!(outline.is_none(), "{outline:?}");
}

#[test]
fn a_pseudo_class_of_another_browser_makes_its_rule_invalid() {
    // Selectors 4 §3.9. Chrome has no `:-moz-focusring`, so it ignores the rule.
    let ring = outline_target(".ring:-moz-focusring:where(:not(iframe)) { outline: auto; }");
    let outline = outline_value(&ring, sm::StyleProperty::OutlineStyle);
    assert!(outline.is_none(), "{outline:?}");
}

#[test]
fn outline_none_is_distinguished_from_unknown() {
    let ring = outline_target(".ring { outline: none; }");
    assert!(
        matches!(
            outline_value(&ring, sm::StyleProperty::OutlineStyle),
            Some(sm::StyleValue::Keyword { value }) if value == "none"
        ),
        "outline:none must be a modeled none, not an unknown: {ring:#?}"
    );
    // CSS Basic User Interface 4 removed the zero-width special case (csswg issue
    // 11494): the reference engine keeps the initial medium thickness, which computes
    // to its reference length even though nothing is painted.
    assert_eq!(
        px(outline_value(&ring, sm::StyleProperty::OutlineWidth)),
        Some(3.0),
        "{ring:#?}"
    );
}

#[test]
fn outline_shorthand_never_writes_outline_offset() {
    let ring = outline_target(".ring { outline-offset: 4px; outline: 1px solid red; }");
    assert_eq!(
        px(outline_value(&ring, sm::StyleProperty::OutlineOffset)),
        Some(4.0),
        "the shorthand must not reset the offset: {ring:#?}"
    );
    let reversed = outline_target(".ring { outline: 1px solid red; outline-offset: -4px; }");
    assert_eq!(
        px(outline_value(&reversed, sm::StyleProperty::OutlineOffset)),
        Some(-4.0),
        "{reversed:#?}"
    );
}

#[test]
fn unmodeled_winning_property_records_and_degrades_while_interaction_only_does_not() {
    let sheet = dui_css::StylesheetFile::parse(
        "styles/app.css",
        ".interactive { cursor: pointer; pointer-events: none; user-select: none; will-change: transform; transition-duration: 150ms; } .painted { overflow-anchor: none; }".into(),
    )
    .expect("parse stylesheet");
    let cascade = dui_css::parse_file(&sheet).model;
    let interactive = element("interactive@0", "button", "interactive", vec![], vec![]);
    let painted = element("painted@0", "div", "painted", vec![], vec![]);
    let root = element("root@0", "main", "", vec![interactive, painted], vec![]);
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
    let sm::Node::Element(exp_interactive) = &exp_root.children[0] else {
        panic!("interactive");
    };
    let sm::Node::Element(exp_painted) = &exp_root.children[1] else {
        panic!("painted");
    };

    assert!(
        exp_interactive
            .unmodeled_style
            .iter()
            .any(|u| u.css_property == "cursor" && !u.affects_paint && !u.affects_layout),
        "cursor must leave a typed non-degrading record: {exp_interactive:#?}"
    );
    assert!(
        exp_interactive
            .unmodeled_style
            .iter()
            .all(|u| !u.affects_paint && !u.affects_layout),
        "interaction-only properties must not mark paint/layout affected: {exp_interactive:#?}"
    );
    assert!(
        exp_interactive.unresolved_style.is_empty(),
        "interaction-only properties must not degrade the element: {exp_interactive:#?}"
    );

    assert!(
        exp_painted
            .unmodeled_style
            .iter()
            .any(|u| u.css_property == "overflow-anchor"
                && u.affects_paint
                && !u.affects_layout
                && u.location.file == "styles/app.css"),
        "overflow-anchor must leave a typed degrading record with source location: {exp_painted:#?}"
    );
    assert!(
        exp_painted
            .unresolved_style
            .iter()
            .any(|u| u.reason == "unmodeled property overflow-anchor"),
        "unmodeled paint/layout property must degrade unresolved_style: {exp_painted:#?}"
    );
    assert_eq!(
        expanded
            .report
            .built_css_cascade
            .elements_degraded_by_unmodeled,
        1
    );
}

fn display_of(el: &sm::Element) -> Option<sm::StyleValue> {
    el.style
        .iter()
        .rfind(|d| d.property == sm::StyleProperty::Display)
        .map(|d| d.value.clone())
}

fn element_with_props(id: &str, tag: &str, props: Value, children: Vec<Value>) -> Value {
    json!({
        "kind":"element","id":id,"tag":tag,"props":props,
        "style":[],"children":children,"location":location(),
    })
}

#[test]
fn user_agent_rules_match_only_their_own_namespace_and_closed_dialogs_are_hidden() {
    // An empty author sheet keeps the Chromium support baseline, so the input is a web
    // document and the embedded HTML and SVG user-agent sheets participate.
    let sheet = dui_css::StylesheetFile::parse("styles/app.css", ".unused { color: red; }".into())
        .expect("parse stylesheet");
    let cascade = dui_css::parse_file(&sheet).model;
    let no_props = || json!({});
    let svg_title = element_with_props("svg-title@0", "title", no_props(), vec![]);
    let path = element_with_props(
        "path@0",
        "path",
        json!({"d":{"kind":"literal","value":"M0 0"}}),
        vec![svg_title],
    );
    let svg_hidden = element_with_props(
        "svg-hidden@0",
        "rect",
        json!({"hidden":{"kind":"literal","value":""}}),
        vec![],
    );
    let svg_text = element_with_props("svg-text@0", "text", no_props(), vec![]);
    let svg = element_with_props("svg@0", "svg", no_props(), vec![path, svg_hidden, svg_text]);
    let html_hidden = element_with_props(
        "html-hidden@0",
        "span",
        json!({"hidden":{"kind":"literal","value":""}}),
        vec![],
    );
    let closed_child = element_with_props("closed-child@0", "p", no_props(), vec![]);
    let closed = element_with_props("closed@0", "dialog", no_props(), vec![closed_child]);
    let open = element_with_props(
        "open@0",
        "dialog",
        json!({"open":{"kind":"literal","value":""}}),
        vec![],
    );
    let html_text = element_with_props("html-text@0", "text", no_props(), vec![]);
    let root = element_with_props(
        "root@0",
        "main",
        no_props(),
        vec![svg, html_hidden, closed, open, html_text],
    );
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
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root");
    };
    let child = |parent: &sm::Element, index: usize| -> sm::Element {
        let sm::Node::Element(el) = &parent.children[index] else {
            panic!("child {index} of {}", parent.id);
        };
        el.clone()
    };
    let svg = child(root, 0);
    let path = child(&svg, 0);
    let svg_title = child(&path, 0);
    let svg_hidden = child(&svg, 1);
    let svg_text = child(&svg, 2);
    let html_hidden = child(root, 1);
    let closed = child(root, 2);
    let open = child(root, 3);
    let html_text = child(root, 4);
    let none = Some(sm::StyleValue::Keyword {
        value: "none".into(),
    });
    let block = Some(sm::StyleValue::Keyword {
        value: "block".into(),
    });

    // HTML Standard 15.3.1 hides the HTML `title`; it does not apply to SVG `title`.
    assert_ne!(display_of(&svg_title), none, "{svg_title:#?}");
    // `[hidden]` is an HTML-namespace rule; SVG elements ignore the attribute.
    assert_ne!(display_of(&svg_hidden), none, "{svg_hidden:#?}");
    assert_eq!(display_of(&html_hidden), none, "{html_hidden:#?}");
    // SVG 2 `text` block display applies to SVG `text` only.
    assert_eq!(display_of(&svg_text), block, "{svg_text:#?}");
    assert_ne!(display_of(&html_text), block, "{html_text:#?}");
    // HTML Standard 15.3.3: `dialog:not([open]) { display: none; }`.
    assert_eq!(display_of(&closed), none, "{closed:#?}");
    assert_eq!(display_of(&open), block, "{open:#?}");
    assert!(
        expanded
            .model
            .files
            .iter()
            .any(|file| file.path == dui_css::ua::SVG_USER_AGENT_PATH),
        "SVG user-agent declarations need their source file fact"
    );
}

#[test]
fn user_agent_popover_rules_follow_static_and_observed_open_state() {
    let sheet = dui_css::StylesheetFile::parse("styles/app.css", ".unused { color: red; }".into())
        .expect("parse stylesheet");
    let cascade = dui_css::parse_file(&sheet).model;
    let popover_props = || json!({"popover":{"kind":"literal","value":""}});
    let closed = element_with_props("closed-popover@0", "div", popover_props(), vec![]);
    let shown = element_with_props(
        "shown-popover@0",
        "div",
        json!({
            "popover":{"kind":"literal","value":""},
            "data-dui-popover-open":{"kind":"literal","value":"true"},
        }),
        vec![],
    );
    let observed_closed = element_with_props(
        "observed-closed-popover@0",
        "div",
        json!({
            "popover":{"kind":"literal","value":""},
            "data-dui-popover-open":{"kind":"literal","value":"false"},
        }),
        vec![],
    );
    let open_dialog = element_with_props(
        "open-dialog-popover@0",
        "dialog",
        json!({
            "popover":{"kind":"literal","value":""},
            "open":{"kind":"literal","value":""},
        }),
        vec![],
    );
    let closed_dialog =
        element_with_props("closed-dialog-popover@0", "dialog", popover_props(), vec![]);
    let unknown = element_with_props(
        "unknown-popover@0",
        "div",
        json!({"popover":{"kind":"opaque","text":"popoverState"}}),
        vec![],
    );
    let observed_unknown = element_with_props(
        "observed-unknown-popover@0",
        "div",
        json!({
            "popover":{"kind":"literal","value":""},
            "data-dui-popover-open":{"kind":"literal","value":"unknown"},
        }),
        vec![],
    );
    let plain = element_with_props("plain@0", "div", json!({}), vec![]);
    let root = element_with_props(
        "root@0",
        "main",
        json!({}),
        vec![
            closed,
            shown,
            observed_closed,
            open_dialog,
            closed_dialog,
            unknown,
            observed_unknown,
            plain,
        ],
    );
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
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root");
    };
    let child = |index: usize| -> sm::Element {
        let sm::Node::Element(el) = &root.children[index] else {
            panic!("child {index}");
        };
        el.clone()
    };
    let none = Some(sm::StyleValue::Keyword {
        value: "none".into(),
    });
    let block = Some(sm::StyleValue::Keyword {
        value: "block".into(),
    });
    let closed = child(0);
    let shown = child(1);
    let observed_closed = child(2);
    let open_dialog = child(3);
    let closed_dialog = child(4);
    let unknown = child(5);
    let observed_unknown = child(6);
    let plain = child(7);
    assert_eq!(display_of(&closed), none, "{closed:#?}");
    assert_eq!(display_of(&shown), block, "{shown:#?}");
    assert_eq!(display_of(&observed_closed), none, "{observed_closed:#?}");
    assert_eq!(display_of(&open_dialog), block, "{open_dialog:#?}");
    assert_eq!(display_of(&closed_dialog), none, "{closed_dialog:#?}");
    assert!(
        matches!(
            display_of(&unknown),
            Some(sm::StyleValue::Unresolved { .. })
        ),
        "unknown popover attribute evidence must stay unresolved: {unknown:#?}"
    );
    assert!(
        matches!(
            display_of(&observed_unknown),
            Some(sm::StyleValue::Unresolved { .. })
        ),
        "unknown observed popover state must stay unresolved: {observed_unknown:#?}"
    );
    assert_eq!(display_of(&plain), block, "{plain:#?}");
    let value = |element: &sm::Element, property: sm::StyleProperty| {
        element
            .style
            .iter()
            .rfind(|declaration| declaration.property == property)
            .map(|declaration| declaration.value.clone())
    };
    assert!(
        matches!(
            value(&shown, sm::StyleProperty::Position),
            Some(sm::StyleValue::Keyword { value }) if value == "fixed"
        ),
        "{shown:#?}"
    );
    assert!(
        matches!(
            value(&shown, sm::StyleProperty::Width),
            Some(sm::StyleValue::Keyword { value }) if value == "fit"
        ),
        "{shown:#?}"
    );
}

#[test]
fn user_agent_dialog_rules_follow_the_observed_modal_state() {
    // Chrome 159: `<dialog open>` is absolute and outside the top layer; a dialog opened by
    // `showModal()` is fixed, limited to the viewport less 6px + 2em, and in the top layer, as
    // is an open popover.
    let sheet = dui_css::StylesheetFile::parse("styles/app.css", ".unused { color: red; }".into())
        .expect("parse stylesheet");
    let cascade = dui_css::parse_file(&sheet).model;
    let open = || json!({"kind":"literal","value":""});
    let shown = |value: &str| json!({"kind":"literal","value":value});
    let root = element_with_props(
        "root@0",
        "main",
        json!({}),
        vec![
            element_with_props("open@0", "dialog", json!({"open":open()}), vec![]),
            element_with_props(
                "modal@0",
                "dialog",
                json!({"open":open(), "data-dui-dialog-modal":shown("true")}),
                vec![],
            ),
            element_with_props(
                "popover@0",
                "div",
                json!({"popover":open(), "data-dui-popover-open":shown("true")}),
                vec![],
            ),
        ],
    );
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
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root");
    };
    let keyword = |index: usize, property: sm::StyleProperty| {
        let sm::Node::Element(element) = &root.children[index] else {
            panic!("child {index}");
        };
        element
            .style
            .iter()
            .rfind(|declaration| declaration.property == property)
            .and_then(|declaration| match &declaration.value {
                sm::StyleValue::Keyword { value } => Some(value.clone()),
                _ => None,
            })
    };
    use sm::StyleProperty as P;
    assert_eq!(keyword(0, P::Position).as_deref(), Some("absolute"));
    assert_ne!(keyword(0, P::TopLayer).as_deref(), Some("auto"));
    assert_eq!(keyword(1, P::Position).as_deref(), Some("fixed"));
    assert_eq!(keyword(1, P::TopLayer).as_deref(), Some("auto"));
    assert_eq!(keyword(2, P::Position).as_deref(), Some("fixed"));
    assert_eq!(keyword(2, P::TopLayer).as_deref(), Some("auto"));
    // Inside a `visibility: hidden` parent Chrome 159 shows only the modal dialog.
    assert_eq!(keyword(1, P::Visibility).as_deref(), Some("visible"));
    assert_ne!(keyword(0, P::Visibility).as_deref(), Some("visible"));
    assert_ne!(keyword(2, P::Visibility).as_deref(), Some("visible"));
    let sm::Node::Element(modal) = &root.children[1] else {
        panic!("modal");
    };
    assert!(
        modal
            .style
            .iter()
            .any(|declaration| declaration.property == P::MaxWidth
                && matches!(declaration.value, sm::StyleValue::LengthExpression { .. })),
        "{modal:#?}"
    );
}

const UNREADABLE_STYLESHEET: &str = "unreadable stylesheet: an author stylesheet whose rules could not be read may override this value";

fn with_unknown_sheets(mut source: sm::SourceModel, sheets: Value) -> sm::SourceModel {
    source
        .built_css_cascade
        .as_mut()
        .expect("cascade table")
        .unknown_sheets = serde_json::from_value(sheets).expect("unknown sheets");
    source
}

fn unbounded_unknown_sheet() -> Value {
    json!([{"position":0,"href":"https://styles.example.invalid/remote.css",
        "reason":"stylesheet link does not resolve to a readable local artifact"}])
}

fn narrow_media_unknown_sheet() -> Value {
    json!([{"position":0,"reason":"no CSSOM sheet",
        "when":[{"query":"(max-width: 600px)","maxWidth":{"value":600,"unit":"px"}}]}])
}

fn unreadable_reason(value: Option<&sm::StyleValue>) -> Option<&str> {
    match value {
        Some(sm::StyleValue::Unresolved { reason, .. }) => Some(reason.as_str()),
        _ => None,
    }
}

fn card_width_case(
    rules: Vec<Value>,
    layers: Vec<Value>,
    sheets: Value,
    width_px: f64,
) -> (dui_expand::ExpandedModel, sm::Element) {
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("width", "width")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = with_unknown_sheets(model(root, rules, layers), sheets);
    let expanded = expand(&source, Some(width_px));
    let target = target(&expanded.model);
    (expanded, target)
}

#[test]
fn unreadable_sheet_keeps_an_overridable_winner_unresolved_with_its_reason() {
    let readable = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let (expanded, target) =
        card_width_case(vec![readable], vec![], unbounded_unknown_sheet(), 800.0);
    assert_eq!(
        unreadable_reason(width(&target)),
        Some(UNREADABLE_STYLESHEET)
    );
    let report = &expanded.report.built_css_cascade;
    assert_eq!(
        report.still_unresolved_by_reason.get(UNREADABLE_STYLESHEET),
        Some(&1)
    );
    let row = report
        .rows
        .iter()
        .find(|row| row.property == sm::StyleProperty::Width && row.outcome == "unresolved")
        .expect("width row");
    assert!(
        row.reasons.iter().any(|reason| reason
            .starts_with("unreadable stylesheet: document position 0")
            && reason.contains("remote.css")),
        "the row names the unread sheet: {:?}",
        row.reasons
    );
}

fn inherited_line_height_case(sheets: Value) -> Option<sm::StyleValue> {
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("lineHeight", "line-height")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    // The only known rule matches no element, so no known rule declares line-height.
    let unmatched = width_rule("r1", json!({"compounds":[class(&["other"])]}), 1, 42.0);
    let source = with_unknown_sheets(model(root, vec![unmatched], vec![]), sheets);
    let expanded = expand(&source, Some(800.0));
    target(&expanded.model)
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::LineHeight)
        .map(|declaration| declaration.value.clone())
}

#[test]
fn unreadable_sheet_leaves_the_inherited_initial_value_unproven() {
    assert!(
        matches!(inherited_line_height_case(json!([])), Some(sm::StyleValue::Keyword { ref value }) if value == "normal"),
        "without an unknown sheet the initial value is inherited"
    );
    // An unknown sheet may declare the inherited property on any ancestor.
    assert_eq!(
        unreadable_reason(inherited_line_height_case(unbounded_unknown_sheet()).as_ref()),
        Some(UNREADABLE_STYLESHEET)
    );
    // A sheet whose media bound is proven false does not unprove it.
    assert!(matches!(
        inherited_line_height_case(narrow_media_unknown_sheet()),
        Some(sm::StyleValue::Keyword { ref value }) if value == "normal"
    ));
}

#[test]
fn readable_winner_resolves_where_the_unreadable_sheet_media_is_proven_false() {
    let readable = || width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let (a, wide) = card_width_case(
        vec![readable()],
        vec![],
        narrow_media_unknown_sheet(),
        800.0,
    );
    assert_eq!(a.report.built_css_cascade.unknown_sheet_count, Some(0));
    assert!(
        matches!(width(&wide), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "the unread sheet cannot apply at 800px: {:?}",
        width(&wide)
    );
    let (b, narrow) = card_width_case(
        vec![readable()],
        vec![],
        narrow_media_unknown_sheet(),
        390.0,
    );
    assert_eq!(b.report.built_css_cascade.unknown_sheet_count, Some(1));
    assert_eq!(
        unreadable_reason(width(&narrow)),
        Some(UNREADABLE_STYLESHEET)
    );
}

#[test]
fn unknown_media_does_not_bound_an_unreadable_sheet() {
    let readable = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let sheets = json!([{"position":0,"reason":"no CSSOM sheet",
        "when":[{"query":"(unknown-feature: fast)","unsupported":["media-feature:unknown-feature: fast"]}]}]);
    let (c, target) = card_width_case(vec![readable], vec![], sheets, 800.0);
    assert_eq!(c.report.built_css_cascade.unknown_sheet_count, Some(1));
    assert_eq!(
        unreadable_reason(width(&target)),
        Some(UNREADABLE_STYLESHEET)
    );
}

#[test]
fn print_media_is_proven_false_on_the_screen_medium() {
    let readable = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let sheets = json!([{"position":0,"reason":"no CSSOM sheet",
        "when":[{"query":"print","unsupported":["media-feature:print"]}]}]);
    let (_, target) = card_width_case(vec![readable], vec![], sheets, 800.0);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "a print-only unknown sheet cannot apply on screen: {:?}",
        width(&target)
    );
}

#[test]
fn a_print_only_later_winner_does_not_conflict_with_the_screen_winner() {
    let screen = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let mut print = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 10.0);
    print["when"] = json!([{"query":"print","unsupported":["media-feature:print"]}]);
    let (_, target) = card_width_case(vec![screen, print], vec![], json!([]), 800.0);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "the print-only rule cannot override on screen: {:?}",
        width(&target)
    );
}

#[test]
fn author_important_and_earliest_layer_winners_stay_unresolved_beside_an_unreadable_sheet() {
    // The unread sheet precedes the readable rule in document order. Position does not
    // bound it: its rules may be more specific, important, or in an earlier layer.
    let mut layered_important = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([1, 0, 0], Some("base"), 9, true),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42,"unit":"px"}})],
        json!(null),
    );
    layered_important["declarations"][0]["important"] = json!(true);
    let unlayered_important = rule(
        "r2",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([1, 0, 0], None, 10, true),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":7,"unit":"px"}})],
        json!(null),
    );
    let layers = vec![json!({"name":"base","order":0})];
    let (_, without_unknown) = card_width_case(
        vec![layered_important.clone(), unlayered_important.clone()],
        layers.clone(),
        json!([]),
        800.0,
    );
    assert!(
        matches!(width(&without_unknown), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "readable-only cascade proves the earliest important layer: {:?}",
        width(&without_unknown)
    );
    let (_, target) = card_width_case(
        vec![layered_important, unlayered_important],
        layers,
        unbounded_unknown_sheet(),
        800.0,
    );
    assert_eq!(
        unreadable_reason(width(&target)),
        Some(UNREADABLE_STYLESHEET)
    );
}

#[test]
fn user_agent_important_winner_is_proven_beside_an_unreadable_sheet() {
    let mut ua_important = rule(
        "ua-r1",
        "div",
        json!({"compounds":[{"tag":"div"}]}),
        ([0, 0, 1], None, 1, true),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42,"unit":"px"}})],
        json!(null),
    );
    ua_important["declarations"][0]["from"]["syntax"] = json!("userAgent");
    let author = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 7.0);
    let (_, target) = card_width_case(
        vec![author, ua_important],
        vec![],
        unbounded_unknown_sheet(),
        800.0,
    );
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "no author rule outranks user-agent !important: {:?}",
        width(&target)
    );
}

#[test]
fn element_attached_declarations_follow_the_unreadable_sheet_bound() {
    let inline = json!({
        "property":"opacity","value":{"kind":"number","value":0.5},
        "from":{"syntax":"inline","text":"opacity: 0.5","location":location()},
    });
    let readable = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let case_at = |sheets: Value, width_px: f64| {
        let target_node = element("target@0", "div", "card", vec![], vec![inline.clone()]);
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let source = with_unknown_sheets(model(root, vec![readable.clone()], vec![]), sheets);
        target(&expand(&source, Some(width_px)).model)
    };
    let bounded_out = case_at(narrow_media_unknown_sheet(), 800.0);
    assert!(
        matches!(opacity(&bounded_out), Some(sm::StyleValue::Number { value }) if *value == 0.5),
        "{:?}",
        opacity(&bounded_out)
    );
    let applies = case_at(narrow_media_unknown_sheet(), 390.0);
    assert_eq!(
        unreadable_reason(opacity(&applies)),
        Some(UNREADABLE_STYLESHEET)
    );
}

fn display_rule(id: &str, order: u32, important: bool, value: &str) -> Value {
    rule(
        id,
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, order, important),
        "display",
        vec![json!({"cssProperty":"display","value":{"kind":"keyword","value":value}})],
        json!(null),
    )
}

fn inline_display_case(inline_important: bool, display_rule_value: Value) -> sm::Element {
    let inline_display = json!({
        "property":"display","value":{"kind":"keyword","value":"contents"},
        "important":inline_important,
        "from":{"syntax":"inline","text":"display: contents","location":location()},
    });
    let target_node = element("target@0", "div", "card", vec![], vec![inline_display]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![display_rule_value], vec![]);
    target(&expand(&source, Some(390.0)).model)
}

#[test]
fn author_important_outranks_inline_normal_but_not_inline_important() {
    let normal_target = inline_display_case(false, display_rule("r1", 1, false, "none"));
    assert!(
        matches!(
            display_of(&normal_target),
            Some(sm::StyleValue::Keyword { value }) if value == "contents"
        ),
        "author normal rules lose to inline normal declarations: {normal_target:#?}"
    );

    let important_target = inline_display_case(false, display_rule("r1", 1, true, "none"));
    assert!(
        matches!(
            display_of(&important_target),
            Some(sm::StyleValue::Keyword { value }) if value == "none"
        ),
        "author important rules outrank inline normal declarations: {important_target:#?}"
    );

    let inline_important_target = inline_display_case(true, display_rule("r1", 1, true, "none"));
    assert!(
        matches!(
            display_of(&inline_important_target),
            Some(sm::StyleValue::Keyword { value }) if value == "contents"
        ),
        "inline important declarations outrank author important rules: {inline_important_target:#?}"
    );
}

#[test]
fn inline_important_is_proven_beside_an_unreadable_sheet_while_inline_normal_is_not() {
    let inline_color = json!({
        "property":"color","value":{"kind":"color","value":"#ff0000"},"important":true,
        "from":{"syntax":"inline","text":"color: red","location":location()},
    });
    let inline_width = json!({
        "property":"width","value":{"kind":"length","value":10,"unit":"px"},"important":false,
        "from":{"syntax":"inline","text":"width: 10px","location":location()},
    });
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![inline_color, inline_width],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let unmatched = width_rule("r1", json!({"compounds":[class(&["other"])]}), 1, 42.0);
    let mut source = with_unknown_sheets(
        model(root, vec![unmatched], vec![]),
        unbounded_unknown_sheet(),
    );
    source.extractor.name = "dui-lang-html".into();
    let target = target(&expand(&source, Some(800.0)).model);
    let color = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Color)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(color, Some(sm::StyleValue::Color { value, .. }) if value == "#ff0000"),
        "author rules cannot outrank inline !important: {color:?}"
    );
    assert_eq!(
        unreadable_reason(width(&target)),
        Some(UNREADABLE_STYLESHEET)
    );
}

#[test]
fn user_agent_important_outranks_inline_important_even_beside_an_unreadable_sheet() {
    let inline_display = json!({
        "property":"display","value":{"kind":"keyword","value":"block"},"important":true,
        "from":{"syntax":"inline","text":"display: block","location":location()},
    });
    let mut target_node = element("target@0", "input", "card", vec![], vec![inline_display]);
    target_node["props"]["type"] = json!({"kind":"literal","value":"hidden"});
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let unmatched = width_rule("r1", json!({"compounds":[class(&["other"])]}), 1, 42.0);
    let mut source = with_unknown_sheets(
        model(root, vec![unmatched], vec![]),
        unbounded_unknown_sheet(),
    );
    source.extractor.name = "dui-lang-html".into();
    let target = target(&expand(&source, Some(800.0)).model);
    assert!(
        matches!(
            display_of(&target),
            Some(sm::StyleValue::Keyword { value }) if value == "none"
        ),
        "the hidden-input user-agent !important rule wins regardless of unknown author sheets: {target:#?}"
    );
}

#[test]
fn custom_property_color_mix_keeps_interpolation_space() {
    let mut custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--muted",
        json!({"kind":"color","value":"#f1f5f9"}),
    );
    custom["declarations"][0]["from"]["text"] = json!("--muted:oklch(96.8% .007 247.896);");
    let background_rule = rule(
        "r2",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "background-color",
        vec![
            json!({"cssProperty":"background-color","value":{"kind":"unresolved","text":"color-mix(in oklab, var(--muted) 25%, transparent)","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    let target_decl = declaration("background", "background-color");
    let target_node = element("target@0", "button", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![custom, background_rule], vec![]),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let background = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Background)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(background, Some(sm::StyleValue::Color { value, css }) if value == "#f1f5f940" && css.as_deref() == Some("oklab(0.968 -0.00263402 -0.00648552 / 0.25)")),
        "background keeps the exact oklab interpolation-space result with an sRGB fallback: {target:#?}"
    );
}

#[test]
fn inherited_box_lengths_require_proven_parent_absence_or_computed_value() {
    use sm::StyleProperty as P;
    let scenario =
        |tag: &str, css: &str, prop: P, specified: Option<&str>, web: bool, unknown: bool| {
            let inner = element("target@0", "div", "card", vec![], vec![]);
            let parent = element("root@0", tag, "shell", vec![inner], vec![]);
            let mut rules = vec![grid_rule("c", 1, css, "inherit")];
            if let Some(value) = specified {
                let mut rule = grid_rule("p", 2, css, value);
                rule["selector"] = json!(".shell");
                rule["selectorAst"] = json!({"compounds":[class(&["shell"])]});
                rules.push(rule);
            }
            let mut source = model(parent, rules, vec![]);
            if web {
                source.extractor.name = "dui-lang-html".to_owned();
                close_static_document(&mut source);
            }
            if unknown {
                source = with_unknown_sheets(source, unbounded_unknown_sheet());
            }
            let child = target(&expand(&source, Some(800.)).model);
            style_value(&child, prop).cloned()
        };
    for (css, prop) in [("width", P::Width), ("height", P::Height)] {
        let resolve = |raw| scenario("div", css, prop, raw, true, false);
        assert_eq!(
            resolve(None),
            Some(sm::StyleValue::Keyword {
                value: "auto".into()
            }),
            "{css}"
        );
        assert_eq!(
            resolve(Some("2em")),
            Some(sm::StyleValue::Length {
                value: 32.,
                unit: sm::LengthUnit::Px
            })
        );
        assert_eq!(
            resolve(Some("50%")),
            Some(sm::StyleValue::Length {
                value: 50.,
                unit: sm::LengthUnit::Percent
            })
        );
        for value in [
            resolve(Some("2ch")),
            scenario("div", css, prop, None, true, true),
            scenario("div", css, prop, None, false, false),
        ] {
            assert!(
                matches!(value, Some(sm::StyleValue::Unresolved { .. })),
                "{css}: {value:?}"
            );
        }
    }
    for (css, prop) in [
        ("margin-bottom", P::MarginBottom),
        ("margin-top", P::MarginTop),
        ("margin-left", P::MarginStart),
        ("margin-right", P::MarginEnd),
        ("padding-top", P::PaddingTop),
        ("padding-bottom", P::PaddingBottom),
        ("padding-left", P::PaddingStart),
        ("padding-right", P::PaddingEnd),
    ] {
        let value = scenario("div", css, prop, None, true, false);
        assert!(
            matches!(
                value,
                Some(sm::StyleValue::Length {
                    value: 0.,
                    unit: sm::LengthUnit::Px
                })
            ),
            "{css}: {value:?}"
        );
    }
    for (tag, raw, web, unknown, expected) in [
        ("div", Some("13px"), true, false, Some(13.)),
        ("body", None, true, false, Some(8.)),
        ("div", Some("2em"), true, false, Some(32.)),
        ("div", Some("2ch"), true, false, None),
        ("div", None, true, true, None),
        ("div", None, false, false, None),
        ("p", None, true, false, Some(16.)),
    ] {
        let value = scenario(tag, "margin-bottom", P::MarginBottom, raw, web, unknown);
        match (&value, expected) {
            (
                Some(sm::StyleValue::Length {
                    value,
                    unit: sm::LengthUnit::Px,
                }),
                Some(px),
            ) => assert_eq!(*value, px),
            (Some(sm::StyleValue::Unresolved { .. }), None) => {}
            _ => panic!("{tag} {raw:?} web={web} unknown={unknown}: {value:?}"),
        }
    }
}

#[test]
fn inherited_spacing_uses_the_parent_font_and_keeps_conditional_spacing_unknown() {
    let parent_rule = |id, order, css, raw| {
        let mut rule = grid_rule(id, order, css, raw);
        rule["selector"] = json!(".shell");
        rule["selectorAst"] = json!({"compounds":[class(&["shell"])]});
        rule
    };
    for conditional in [false, true] {
        let child = element("target@0", "div", "card", vec![], vec![]);
        let parent = element("root@0", "section", "shell", vec![child], vec![]);
        let mut padding = parent_rule("r1", 1, "padding-bottom", "1.5em");
        if conditional {
            padding["when"] =
                json!([{"query":"(prefers-color-scheme: dark)","colorScheme":"dark"}]);
        }
        let mut source = model(
            parent,
            vec![
                padding,
                parent_rule("r2", 2, "font-size", "20px"),
                grid_rule("r3", 3, "font-size", "10px"),
                grid_rule("r4", 4, "padding-bottom", "inherit"),
            ],
            vec![],
        );
        source.extractor.name = "dui-lang-html".to_owned();
        close_static_document(&mut source);
        let child = target(&expand(&source, Some(800.)).model);
        let result = style_value(&child, sm::StyleProperty::PaddingBottom);
        if conditional {
            assert!(
                matches!(result, Some(sm::StyleValue::Unresolved { .. })),
                "{result:?}"
            );
        } else {
            assert!(
                matches!(
                    result,
                    Some(sm::StyleValue::Length {
                        value: 30.,
                        unit: sm::LengthUnit::Px
                    })
                ),
                "{result:?}"
            );
        }
    }
}

#[test]
fn box_resets_require_an_explicit_winning_initial_or_unset() {
    use sm::StyleProperty as P;
    for reset in ["initial", "unset"] {
        for (css, property, expected) in [
            ("box-sizing", P::BoxSizing, "content-box"),
            ("max-width", P::MaxWidth, "none"),
            ("max-height", P::MaxHeight, "none"),
        ] {
            assert_keyword(&grid_target(css, reset), property, expected);
        }
        for (css, property) in [
            ("margin-block-start", P::MarginTop),
            ("margin-block-end", P::MarginBottom),
            ("padding-block-start", P::PaddingTop),
            ("padding-block-end", P::PaddingBottom),
            ("margin-inline-start", P::MarginStart),
            ("margin-inline-end", P::MarginEnd),
            ("padding-inline-start", P::PaddingStart),
            ("padding-inline-end", P::PaddingEnd),
            ("margin-left", P::MarginStart),
            ("margin-right", P::MarginEnd),
            ("margin-top", P::MarginTop),
            ("margin-bottom", P::MarginBottom),
            ("padding-left", P::PaddingStart),
            ("padding-right", P::PaddingEnd),
            ("padding-top", P::PaddingTop),
            ("padding-bottom", P::PaddingBottom),
        ] {
            let target = grid_target(css, reset);
            let value = style_value(&target, property);
            assert!(
                matches!(
                    value,
                    Some(sm::StyleValue::Length {
                        value: 0.,
                        unit: sm::LengthUnit::Px
                    })
                ),
                "{css}: {reset} -> {value:?}"
            );
        }
    }
    for rollback in ["revert", "revert-layer", "inherit"] {
        let target = grid_target("box-sizing", rollback);
        assert_keyword(&target, P::BoxSizing, "content-box");
    }
    assert!(style_value(&grid_target("width", "20px"), P::BoxSizing).is_none());
}

#[test]
fn css_wide_unset_on_non_inherited_width_uses_the_initial_value() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let unset = rule(
        "r-unset",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"keyword","value":"unset"}})],
        json!(null),
    );
    let expanded = expand(&model(root, vec![unset], vec![]), Some(800.0));
    let target = target(&expanded.model);
    // CSS Cascade 5 §4.3: for non-inherited width, `unset` is the initial value;
    // CSS Sizing 4 §4.1 gives width's initial value as `auto`.
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Keyword { value }) if value == "auto"),
        "width:unset must compute to width's initial auto keyword: {target:#?}"
    );
}

#[test]
fn auto_fit_projects_only_the_winning_minimum_not_an_unresolved_track_list() {
    use sm::StyleProperty as P;
    let css = "grid-template-columns";
    let auto = "repeat(auto-fit, minmax(12rem, 1fr))";
    for (first, second) in [("50px 1fr", auto), (auto, "50px 1fr")] {
        let root = element(
            "root@0",
            "section",
            "shell",
            vec![element("target@0", "div", "card", vec![], vec![])],
            vec![],
        );
        let source = model(
            root,
            vec![
                grid_rule("r1", 1, css, first),
                grid_rule("r2", 2, css, second),
            ],
            vec![],
        );
        let expanded = expand(&source, Some(800.0));
        let el = target(&expanded.model);
        let columns = grid_style_value(&el, P::GridTemplateColumns);
        let minimum = grid_style_value(&el, P::GridColumnMinimum);
        if second == auto {
            assert!(
                matches!(
                    minimum,
                    Some(sm::StyleValue::Length {
                        value: 12.0,
                        unit: sm::LengthUnit::Rem
                    })
                ),
                "{minimum:?}"
            );
            assert!(columns.is_none(), "{columns:?}");
        } else {
            assert!(
                matches!(columns, Some(sm::StyleValue::Tracks { tracks }) if tracks.len()==2),
                "{columns:?}"
            );
            assert!(minimum.is_none(), "{minimum:?}");
        }
    }
}

#[test]
fn explicit_repeat_minmax_tracks_do_not_produce_an_auto_fit_minimum_projection() {
    let target = grid_target("grid-template-columns", "repeat(3,minmax(0,1fr))");
    let tracks = grid_style_value(&target, sm::StyleProperty::GridTemplateColumns);
    let Some(sm::StyleValue::Tracks { tracks }) = tracks else {
        panic!("explicit repeat(minmax()) tracks must be representable: {target:#?}")
    };
    assert_eq!(tracks.len(), 3, "{tracks:#?}");
    assert!(
        !matches!(
            grid_style_value(&target, sm::StyleProperty::GridColumnMinimum),
            Some(sm::StyleValue::Unresolved { .. })
        ),
        "the auto-fit-only gridColumnMinimum projection must not degrade explicit tracks: {target:#?}"
    );
}

#[test]
fn transform_custom_property_environment_resolves_composed_utility_transform() {
    let universal_custom = |id: &str, order: u32, name: &str, value: Value| {
        rule(
            id,
            "*",
            json!({"compounds":[{"universal":true}]}),
            ([0, 0, 0], None, order, false),
            name,
            vec![json!({"cssProperty":name,"value":value})],
            json!(null),
        )
    };
    let rules = vec![
        universal_custom(
            "r-a",
            1,
            "--move-x",
            json!({"kind":"length","value":0.0,"unit":"px"}),
        ),
        universal_custom(
            "r-b",
            2,
            "--move-y",
            json!({"kind":"length","value":0.0,"unit":"px"}),
        ),
        universal_custom("r-c", 3, "--turn", json!({"kind":"keyword","value":"0deg"})),
        universal_custom(
            "r-d",
            4,
            "--slant-x",
            json!({"kind":"keyword","value":"0deg"}),
        ),
        universal_custom(
            "r-e",
            5,
            "--slant-y",
            json!({"kind":"keyword","value":"0deg"}),
        ),
        universal_custom("r-f", 6, "--scale-x", json!({"kind":"number","value":1.0})),
        universal_custom("r-g", 7, "--scale-y", json!({"kind":"number","value":1.0})),
        rule(
            "r-h",
            ".card",
            json!({"compounds":[class(&["card"])]}),
            ([0, 1, 0], None, 8, false),
            "transform",
            vec![
                json!({"cssProperty":"transform","value":{"kind":"unresolved","text":"translate(var(--move-x),var(--move-y)) rotate(var(--turn)) skew(var(--slant-x)) skewY(var(--slant-y)) scaleX(var(--scale-x)) scaleY(var(--scale-y))","reason":"CSS custom property depends on the element cascade environment"}}),
            ],
            json!(null),
        ),
    ];
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, rules, vec![]), Some(800.0));
    let target = target(&expanded.model);
    let Some(sm::StyleValue::Transforms { operations }) = transform(&target) else {
        panic!(
            "the proven per-element custom-property environment must resolve transform: {target:#?}"
        )
    };
    assert!(
        operations
            .iter()
            .any(|operation| matches!(operation, sm::TransformOperation::Translate(_))),
        "the resolved transform must keep its translate operation: {operations:#?}"
    );
}

// --- #895: container queries, root inherit seeding, list-style-type, SVG transform ---

fn close_static_document(source: &mut sm::SourceModel) {
    let mount_ancestors: Vec<sm::DocumentElementFacts> = serde_json::from_value(json!([
        {"tag":"html","closed":true,"classes":[],"attributes":{},"location":location()},
        {"tag":"body","closed":true,"classes":[],"attributes":{},"location":location()}
    ]))
    .expect("mount ancestors");
    let document = source.document_style.get_or_insert_with(Default::default);
    if document.mount_ancestors.is_empty() {
        document.mount_ancestors = mount_ancestors;
    }
}

fn container_query_case(
    query: Value,
    container_width: Value,
    with_container_type: bool,
) -> dui_expand::ExpandedModel {
    container_query_case_with_sizes(query, container_width, with_container_type, BTreeMap::new())
}

fn container_query_case_with_sizes(
    query: Value,
    container_width: Value,
    with_container_type: bool,
    proven_container_inline_sizes: BTreeMap<String, f64>,
) -> dui_expand::ExpandedModel {
    container_query_case_with_type(
        query,
        container_width,
        with_container_type.then_some("inline-size"),
        proven_container_inline_sizes,
    )
}

fn container_query_case_with_type(
    query: Value,
    container_width: Value,
    container_type: Option<&str>,
    proven_container_inline_sizes: BTreeMap<String, f64>,
) -> dui_expand::ExpandedModel {
    let mut rules = vec![width_rule(
        "r-width",
        json!({"compounds":[class(&["container"])]}),
        1,
        200.0,
    )];
    if !container_width.is_null() {
        rules[0]["declarations"][0]["longhands"][0]["value"] = container_width;
    }
    rules.push(rule(
        "r-display",
        ".container",
        json!({"compounds":[class(&["container"])]}),
        ([0, 1, 0], None, 2, false),
        "display",
        vec![json!({"cssProperty":"display","value":{"kind":"keyword","value":"block"}})],
        json!(null),
    ));
    if let Some(container_type) = container_type {
        rules.push(rule(
            "r-type",
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0],
            None,
            3,
            false),
            "container-type",
            vec![json!({"cssProperty":"container-type","value":{"kind":"keyword","value":container_type}})],
            json!(null),
        ));
    }
    let mut queried = width_rule(
        "r-queried",
        json!({"compounds":[class(&["card"])]}),
        3,
        42.0,
    );
    queried["containers"] = json!([query]);
    rules.push(queried);
    rules.sort_by_key(|rule| rule["id"].as_str().map(str::to_owned));
    let target_decl = declaration("width", "width");
    let card = element("card@0", "div", "card", vec![], vec![target_decl]);
    let container = element("container@0", "div", "container", vec![card], vec![]);
    let root = element("root@0", "section", "shell", vec![container], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    expand_with_container_sizes(&source, Some(800.0), proven_container_inline_sizes)
}

fn card_element(model: &sm::SourceModel) -> sm::Element {
    nested_target(model, &[0, 0])
}

#[test]
fn container_query_width_applies_when_the_container_size_proves_it() {
    let query = json!({"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}});
    let expanded = container_query_case(query, json!(null), true);
    let card = card_element(&expanded.model);
    assert!(
        matches!(width(&card), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "200px container satisfies min-width 150px, so the rule applies: {card:#?}"
    );
}

#[test]
fn container_query_width_does_not_apply_above_the_proven_container_size() {
    let query = json!({"query":"(min-width: 250px)","minWidth":{"value":250.0,"unit":"px"}});
    let expanded = container_query_case(query, json!(null), true);
    let card = card_element(&expanded.model);
    assert!(
        width(&card).is_none(),
        "200px container can never satisfy min-width 250px: {card:#?}"
    );
}

#[test]
fn container_query_never_matches_without_an_eligible_query_container() {
    let query = json!({"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}});
    let expanded = container_query_case(query, json!(null), false);
    let card = card_element(&expanded.model);
    assert!(
        width(&card).is_none(),
        "without container-type no ancestor is a query container, so the rule never applies: {card:#?}"
    );
}

#[test]
fn container_query_uncertain_nearest_container_blocks_an_outer_match() {
    let mut rules = vec![
        width_rule(
            "r-outer-width",
            json!({"compounds":[class(&["outer"])]}),
            1,
            200.0,
        ),
        width_rule(
            "r-inner-width",
            json!({"compounds":[class(&["inner"])]}),
            2,
            100.0,
        ),
        rule(
            "r-outer-type",
            ".outer",
            json!({"compounds":[class(&["outer"])]}),
            ([0, 1, 0], None, 3, false),
            "container-type",
            vec![
                json!({"cssProperty":"container-type","value":{"kind":"keyword","value":"inline-size"}}),
            ],
            json!(null),
        ),
    ];
    let mut uncertain_inner_type = rule(
        "r-inner-type",
        ".inner",
        json!({"compounds":[class(&["inner"])]}),
        ([0, 1, 0], None, 4, false),
        "container-type",
        vec![
            json!({"cssProperty":"container-type","value":{"kind":"keyword","value":"inline-size"}}),
        ],
        json!(null),
    );
    uncertain_inner_type["when"] =
        json!([{"query":"(unknown)","unsupported":["media-feature:unknown"]}]);
    rules.push(uncertain_inner_type);
    let mut queried = width_rule(
        "r-queried",
        json!({"compounds":[class(&["card"])]}),
        5,
        42.0,
    );
    queried["containers"] =
        json!([{"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}}]);
    rules.push(queried);
    rules.sort_by_key(|rule| rule["id"].as_str().map(str::to_owned));

    let target_decl = declaration("width", "width");
    let card = element("card@0", "div", "card", vec![], vec![target_decl]);
    let inner = element("inner@0", "div", "inner", vec![card], vec![]);
    let outer = element("outer@0", "div", "outer", vec![inner], vec![]);
    let root = element("root@0", "section", "shell", vec![outer], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let card = nested_target(&expanded.model, &[0, 0, 0]);
    assert!(
        matches!(
            width(&card),
            Some(sm::StyleValue::Unresolved { reason, .. })
                if reason.contains("eligibility of an ancestor as query container is unproven")
        ),
        "an uncertain nearer ancestor cannot be skipped in favor of the outer container: {card:#?}"
    );
}

#[test]
fn container_query_unmodeled_layout_evidence_blocks_compile_width_proof() {
    let mut rules = vec![
        width_rule(
            "r-width",
            json!({"compounds":[class(&["container"])]}),
            1,
            200.0,
        ),
        rule(
            "r-display",
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0], None, 2, false),
            "display",
            vec![json!({"cssProperty":"display","value":{"kind":"keyword","value":"block"}})],
            json!(null),
        ),
        rule(
            "r-type",
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0], None, 3, false),
            "container-type",
            vec![
                json!({"cssProperty":"container-type","value":{"kind":"keyword","value":"inline-size"}}),
            ],
            json!(null),
        ),
        rule(
            "r-content-visibility",
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0], None, 4, false),
            "content-visibility",
            vec![
                json!({"cssProperty":"content-visibility","value":{"kind":"keyword","value":"auto"}}),
            ],
            json!(null),
        ),
    ];
    let mut queried = width_rule(
        "r-queried",
        json!({"compounds":[class(&["card"])]}),
        5,
        42.0,
    );
    queried["containers"] =
        json!([{"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}}]);
    rules.push(queried);
    rules.sort_by_key(|rule| rule["id"].as_str().map(str::to_owned));
    let target_decl = declaration("width", "width");
    let card = element("card@0", "div", "card", vec![], vec![target_decl]);
    let container = element("container@0", "div", "container", vec![card], vec![]);
    let root = element("root@0", "section", "shell", vec![container], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let card = nested_target(&expanded.model, &[0, 0]);
    assert!(
        !matches!(width(&card), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "an unmodeled layout-affecting winner on the container must not be ignored by compile-time width proof: {card:#?}"
    );
}

#[test]
fn container_query_svg_child_boxes_cannot_supply_width_evidence() {
    let mut queried = width_rule(
        "r-queried",
        json!({"compounds":[class(&["card"])]}),
        4,
        42.0,
    );
    queried["containers"] =
        json!([{"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}}]);
    let mut rules = vec![
        width_rule(
            "r-width",
            json!({"compounds":[class(&["container"])]}),
            1,
            200.0,
        ),
        rule(
            "r-display",
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0], None, 2, false),
            "display",
            vec![json!({"cssProperty":"display","value":{"kind":"keyword","value":"block"}})],
            json!(null),
        ),
        rule(
            "r-type",
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0], None, 3, false),
            "container-type",
            vec![
                json!({"cssProperty":"container-type","value":{"kind":"keyword","value":"inline-size"}}),
            ],
            json!(null),
        ),
        queried,
    ];
    rules.sort_by_key(|rule| rule["id"].as_str().map(str::to_owned));
    let target_decl = declaration("width", "width");
    let card = element("card@0", "div", "card", vec![], vec![target_decl]);
    let group = element("g@0", "g", "container", vec![card], vec![]);
    let svg = element("svg@0", "svg", "", vec![group], vec![]);
    let root = element("root@0", "section", "shell", vec![svg], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let card = nested_target(&expanded.model, &[0, 0, 0]);
    assert!(
        !matches!(width(&card), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "an SVG child box has no CSS layout principal box whose width can prove the query: {card:#?}"
    );
}

#[test]
fn container_query_container_without_size_containment_stays_unknown() {
    for (display, expected_reason, uncertain_display) in [
        (Some("contents"), "no principal box", false),
        (
            Some("inline"),
            "inline-size containment cannot apply",
            false,
        ),
        (Some("table"), "inline-size containment cannot apply", false),
        (None, "display is unproven", true),
    ] {
        let class_rule = |id, order, property, value| {
            rule(
                id,
                ".container",
                json!({"compounds":[class(&["container"])]}),
                ([0, 1, 0], None, order, false),
                property,
                vec![json!({"cssProperty":property,"value":value})],
                json!(null),
            )
        };
        let mut rules = vec![
            width_rule(
                "r-width",
                json!({"compounds":[class(&["container"])]}),
                1,
                200.0,
            ),
            class_rule(
                "r-type",
                2,
                "container-type",
                json!({"kind":"keyword","value":"inline-size"}),
            ),
        ];
        if let Some(display) = display {
            rules.push(class_rule(
                "r-display",
                3,
                "display",
                json!({"kind":"keyword","value":display}),
            ));
        } else if uncertain_display {
            let mut uncertain = class_rule(
                "r-display",
                3,
                "display",
                json!({"kind":"keyword","value":"contents"}),
            );
            uncertain["when"] =
                json!([{"query":"(unknown)","unsupported":["media-feature:unknown"]}]);
            rules.push(uncertain);
        }
        let mut queried = width_rule(
            "r-queried",
            json!({"compounds":[class(&["card"])]}),
            4,
            42.0,
        );
        queried["containers"] =
            json!([{"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}}]);
        rules.push(queried);
        rules.sort_by_key(|rule| rule["id"].as_str().map(str::to_owned));

        let target_decl = declaration("width", "width");
        let card = element("card@0", "div", "card", vec![], vec![target_decl]);
        let container = element("container@0", "div", "container", vec![card], vec![]);
        let root = element("root@0", "section", "shell", vec![container], vec![]);
        let mut source = model(root, rules, vec![]);
        close_static_document(&mut source);
        let expanded = expand(&source, Some(800.0));
        let card = nested_target(&expanded.model, &[0, 0]);
        assert!(
            matches!(
                width(&card),
                Some(sm::StyleValue::Unresolved { reason, .. })
                    if reason.contains(expected_reason)
            ),
            "display:{display:?} cannot supply a contained size-query box: {card:#?}"
        );
    }
}

fn assert_container_query_flex_input_blocks_the_width_compile_time_proof(
    property: &str,
    value: Value,
    parent_display: &str,
) {
    let class_rule = |id, order, property, value| {
        rule(
            id,
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0], None, order, false),
            property,
            vec![json!({"cssProperty":property,"value":value})],
            json!(null),
        )
    };
    let mut rules = vec![
        rule(
            "r-display",
            ".shell",
            json!({"compounds":[class(&["shell"])]}),
            ([0, 1, 0], None, 1, false),
            "display",
            vec![
                json!({"cssProperty":"display","value":{"kind":"keyword","value":parent_display}}),
            ],
            json!(null),
        ),
        width_rule(
            "r-width",
            json!({"compounds":[class(&["container"])]}),
            2,
            200.0,
        ),
        class_rule(
            "r-container-display",
            3,
            "display",
            json!({"kind":"keyword","value":"block"}),
        ),
        class_rule(
            "r-shrink",
            4,
            "flex-shrink",
            json!({"kind":"number","value":0.0}),
        ),
        class_rule("r-obstruction", 4, property, value),
        class_rule(
            "r-type",
            5,
            "container-type",
            json!({"kind":"keyword","value":"inline-size"}),
        ),
    ];
    let mut queried = width_rule(
        "r-queried",
        json!({"compounds":[class(&["card"])]}),
        6,
        42.0,
    );
    queried["containers"] =
        json!([{"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}}]);
    rules.push(queried);
    rules.sort_by_key(|rule| rule["id"].as_str().map(str::to_owned));

    let target_decl = declaration("width", "width");
    let card = element("card@0", "div", "card", vec![], vec![target_decl]);
    let container = element("container@0", "div", "container", vec![card], vec![]);
    let root = element("root@0", "section", "shell", vec![container], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let card = nested_target(&expanded.model, &[0, 0]);
    assert!(
        matches!(
            width(&card),
            Some(sm::StyleValue::Unresolved { reason, .. })
                if reason.contains("content-box inline size")
        ),
        "{property} must keep width:200px from proving a 200px flex item: {card:#?}"
    );
}

#[test]
fn container_query_width_stays_unproven_in_a_vertical_writing_mode() {
    let class_rule = |id, order, selector, property, value| {
        rule(
            id,
            selector,
            json!({"compounds":[class(&[selector.strip_prefix('.').unwrap_or(selector)])]}),
            ([0, 1, 0], None, order, false),
            property,
            vec![json!({"cssProperty":property,"value":value})],
            json!(null),
        )
    };
    let mut rules = vec![
        width_rule(
            "r-width",
            json!({"compounds":[class(&["container"])]}),
            1,
            200.0,
        ),
        class_rule(
            "r-type",
            2,
            ".container",
            "container-type",
            json!({"kind":"keyword","value":"inline-size"}),
        ),
        class_rule(
            "r-writing-mode",
            3,
            ".shell",
            "writing-mode",
            json!({"kind":"keyword","value":"vertical-rl"}),
        ),
    ];
    let mut queried = width_rule(
        "r-queried",
        json!({"compounds":[class(&["card"])]}),
        4,
        42.0,
    );
    queried["containers"] =
        json!([{"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}}]);
    rules.push(queried);
    rules.sort_by_key(|rule| rule["id"].as_str().map(str::to_owned));

    let target_decl = declaration("width", "width");
    let card = element("card@0", "div", "card", vec![], vec![target_decl]);
    let container = element("container@0", "div", "container", vec![card], vec![]);
    let root = element("root@0", "section", "shell", vec![container], vec![]);
    let expanded = expand(&model(root, rules, vec![]), Some(800.0));
    let card = nested_target(&expanded.model, &[0, 0]);
    assert!(
        matches!(width(&card), Some(sm::StyleValue::Unresolved { .. })),
        "an inline-size container does not expose physical width in vertical writing mode: {card:#?}"
    );
}

fn container_query_width_clamp_case(extra_rules: Vec<Value>, query_min_width: f64) -> sm::Element {
    container_query_width_clamp_case_with_values(
        extra_rules,
        query_min_width,
        InputValues::default(),
    )
}

fn container_query_width_clamp_case_with_values(
    extra_rules: Vec<Value>,
    query_min_width: f64,
    values: InputValues,
) -> sm::Element {
    let mut rules = vec![
        width_rule(
            "r-width",
            json!({"compounds":[class(&["container"])]}),
            1,
            200.0,
        ),
        rule(
            "r-type",
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0], None, 2, false),
            "container-type",
            vec![
                json!({"cssProperty":"container-type","value":{"kind":"keyword","value":"inline-size"}}),
            ],
            json!(null),
        ),
        rule(
            "r-display",
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0], None, 3, false),
            "display",
            vec![json!({"cssProperty":"display","value":{"kind":"keyword","value":"block"}})],
            json!(null),
        ),
    ];
    rules.extend(extra_rules);
    let mut queried = width_rule(
        "r-queried",
        json!({"compounds":[class(&["card"])]}),
        20,
        42.0,
    );
    queried["containers"] = json!([{
        "query":format!("(min-width: {query_min_width}px)"),
        "minWidth":{"value":query_min_width,"unit":"px"},
    }]);
    rules.push(queried);
    rules.sort_by_key(|rule| rule["id"].as_str().map(str::to_owned));

    let target_decl = declaration("width", "width");
    let card = element("card@0", "div", "card", vec![], vec![target_decl]);
    let container = element("container@0", "div", "container", vec![card], vec![]);
    let root = element("root@0", "section", "shell", vec![container], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand_model(
        &source,
        &ExpandOptions {
            component: "root".into(),
            values,
            viewport: Some(Viewport {
                width: 800.0,
                height: Some(844.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media: MediaEnvironment::default(),
            }),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion");
    nested_target(&expanded.model, &[0, 0])
}

fn container_clamp_rule(order: u32, property: &str, value: Value) -> Value {
    rule(
        &format!("r-{property}"),
        ".container",
        json!({"compounds":[class(&["container"])]}),
        ([0, 1, 0], None, order, false),
        property,
        vec![json!({"cssProperty":property,"value":value})],
        json!(null),
    )
}

#[test]
fn container_query_width_limits_apply_max_before_min_and_none_has_no_limit() {
    let conflicted = container_query_width_clamp_case(
        vec![
            container_clamp_rule(
                3,
                "max-width",
                json!({"kind":"length","value":180.0,"unit":"px"}),
            ),
            container_clamp_rule(
                4,
                "min-width",
                json!({"kind":"length","value":190.0,"unit":"px"}),
            ),
        ],
        185.0,
    );
    assert!(
        matches!(width(&conflicted), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "width 200 clamps to max 180, then min 190 wins the conflict: {conflicted:#?}"
    );

    let unlimited = container_query_width_clamp_case(
        vec![container_clamp_rule(
            3,
            "max-width",
            json!({"kind":"keyword","value":"none"}),
        )],
        150.0,
    );
    assert!(
        matches!(width(&unlimited), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "max-width:none imposes no limit on the 200px width: {unlimited:#?}"
    );
}

#[test]
fn container_query_unknown_display_keyword_stays_compile_time_unproven() {
    let mut bogus_display =
        container_clamp_rule(4, "display", json!({"kind":"keyword","value":"bogus"}));
    bogus_display["id"] = json!("r-display-bogus");
    let unproven = container_query_width_clamp_case(vec![bogus_display], 150.0);
    assert!(
        matches!(
            width(&unproven),
            Some(sm::StyleValue::Unresolved { reason, .. })
                if reason.contains("inline-size containment cannot apply")
        ),
        "an unrecognized display keyword is not proof of a block-like principal box: {unproven:#?}"
    );

    let mut uppercase_display =
        container_clamp_rule(4, "display", json!({"kind":"keyword","value":"BLOCK"}));
    uppercase_display["id"] = json!("r-display-uppercase");
    let uppercase = container_query_width_clamp_case(vec![uppercase_display], 150.0);
    assert!(
        matches!(width(&uppercase), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "display keywords remain ASCII case-insensitive: {uppercase:#?}"
    );
}

#[test]
fn container_query_border_box_uses_medium_initial_border_width_when_style_is_visible() {
    let expanded = container_query_width_clamp_case(
        vec![
            container_clamp_rule(
                4,
                "box-sizing",
                json!({"kind":"keyword","value":"border-box"}),
            ),
            container_clamp_rule(
                5,
                "border-left-style",
                json!({"kind":"keyword","value":"solid"}),
            ),
            container_clamp_rule(
                6,
                "border-right-style",
                json!({"kind":"keyword","value":"solid"}),
            ),
        ],
        195.0,
    );
    assert!(
        !matches!(
            width(&expanded),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "the 200px border-box width loses 3px of initial medium border on each side, so min-width:195px cannot match: {expanded:#?}"
    );

    for style in ["initial", "bogus"] {
        let unproven = container_query_width_clamp_case(
            vec![
                container_clamp_rule(
                    4,
                    "box-sizing",
                    json!({"kind":"keyword","value":"border-box"}),
                ),
                container_clamp_rule(
                    5,
                    "border-left-style",
                    json!({"kind":"keyword","value":style}),
                ),
                container_clamp_rule(
                    6,
                    "border-right-style",
                    json!({"kind":"keyword","value":style}),
                ),
            ],
            150.0,
        );
        assert!(
            matches!(
                width(&unproven),
                Some(sm::StyleValue::Unresolved { reason, .. })
                    if reason.contains("content-box inline size")
            ),
            "border-left/right-style:{style} is not proof of a visible border: {unproven:#?}"
        );
    }
}

#[test]
fn container_query_border_box_deducts_logical_padding_in_horizontal_ltr() {
    let logical_rules = || {
        vec![
            container_clamp_rule(
                4,
                "box-sizing",
                json!({"kind":"keyword","value":"border-box"}),
            ),
            container_clamp_rule(
                5,
                "padding-inline-start",
                json!({"kind":"length","value":10.0,"unit":"px"}),
            ),
            container_clamp_rule(
                6,
                "padding-inline-end",
                json!({"kind":"length","value":10.0,"unit":"px"}),
            ),
        ]
    };
    let above = container_query_width_clamp_case(logical_rules(), 190.0);
    assert!(
        !matches!(
            width(&above),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "logical inline padding is horizontal padding in LTR, so the content width is 180 rather than 200: {above:#?}"
    );
    let exact = container_query_width_clamp_case(logical_rules(), 180.0);
    assert!(
        matches!(
            width(&exact),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "the exact 180px content width satisfies the inclusive bound: {exact:#?}"
    );
}

#[test]
fn container_query_scrollbar_affecting_overflow_stays_compile_time_unproven() {
    let overflow_rule = |order: u32, property: &str, keyword: &str| {
        container_clamp_rule(order, property, json!({"kind":"keyword","value":keyword}))
    };
    for (label, rules, applies) in [
        (
            "a vertical scroll bar can consume inline space",
            vec![overflow_rule(4, "overflow-y", "scroll")],
            false,
        ),
        (
            "overlay is a legacy alias of auto, not proof of overlay scrollbars",
            vec![overflow_rule(4, "overflow-y", "overlay")],
            false,
        ),
        (
            "horizontal auto computes vertical visible to auto",
            vec![
                overflow_rule(4, "overflow-x", "auto"),
                overflow_rule(5, "overflow-y", "visible"),
            ],
            false,
        ),
        (
            "clip in both axes cannot create a scrollbar gutter",
            vec![
                overflow_rule(4, "overflow-x", "clip"),
                overflow_rule(5, "overflow-y", "visible"),
            ],
            true,
        ),
        (
            "a stable gutter with hidden block overflow reserves space for classic scrollbars",
            vec![
                overflow_rule(4, "overflow-y", "hidden"),
                overflow_rule(5, "scrollbar-gutter", "stable"),
            ],
            false,
        ),
        (
            "hidden block overflow with the automatic gutter reserves no scrollbar space",
            vec![
                overflow_rule(4, "overflow-y", "hidden"),
                overflow_rule(5, "scrollbar-gutter", "auto"),
            ],
            true,
        ),
        (
            "overflow-block aliases overflow-y in the proven horizontal writing mode",
            vec![overflow_rule(4, "overflow-block", "scroll")],
            false,
        ),
        (
            "scrollbar-width:none proves that even overflow:scroll has no gutter",
            vec![
                overflow_rule(4, "overflow-y", "scroll"),
                overflow_rule(5, "scrollbar-width", "none"),
            ],
            true,
        ),
        (
            "a stable gutter does not apply when both computed axes are non-scrollable",
            vec![
                overflow_rule(4, "overflow-x", "clip"),
                overflow_rule(5, "overflow-y", "visible"),
                overflow_rule(6, "scrollbar-gutter", "stable"),
            ],
            true,
        ),
    ] {
        let card = container_query_width_clamp_case(rules, 150.0);
        assert_eq!(
            matches!(width(&card), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
            applies,
            "{label}: {card:#?}"
        );
    }
}

#[test]
fn overlay_scrollbar_environment_proves_container_query_width_input() {
    let overflow_rule = |order: u32, property: &str, keyword: &str| {
        container_clamp_rule(order, property, json!({"kind":"keyword","value":keyword}))
    };
    let rules = || {
        vec![
            overflow_rule(4, "overflow-y", "scroll"),
            overflow_rule(5, "scrollbar-gutter", "stable"),
        ]
    };
    let mut overlay_values = InputValues::default();
    overlay_values.environment.scrollbar = Some(sm::ScrollbarEnvironment {
        kind: sm::ScrollbarType::Overlay,
        auto_thickness: None,
        thin_thickness: None,
    });
    let overlay = container_query_width_clamp_case_with_values(rules(), 150.0, overlay_values);
    assert!(
        matches!(width(&overlay), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "overlay scrollbars reserve no gutter even with overflow:scroll and stable: {overlay:#?}"
    );

    let mut classic_values = InputValues::default();
    classic_values.environment.scrollbar = Some(sm::ScrollbarEnvironment {
        kind: sm::ScrollbarType::Classic,
        auto_thickness: Some(15.0),
        thin_thickness: Some(11.0),
    });
    let classic = container_query_width_clamp_case_with_values(rules(), 150.0, classic_values);
    assert!(
        !matches!(width(&classic), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "a classic stable gutter consumes inline space even when its thickness is proven: {classic:#?}"
    );
}

#[test]
fn container_query_flex_item_width_requires_a_definite_minimum() {
    let shell_flex = || {
        rule(
            "r-shell-flex",
            ".shell",
            json!({"compounds":[class(&["shell"])]}),
            ([0, 1, 0], None, 1, false),
            "display",
            vec![json!({"cssProperty":"display","value":{"kind":"keyword","value":"flex"}})],
            json!(null),
        )
    };
    let shrink_zero =
        || container_clamp_rule(5, "flex-shrink", json!({"kind":"number","value":0.0}));

    let automatic_minimum =
        container_query_width_clamp_case(vec![shell_flex(), shrink_zero()], 150.0);
    assert!(
        !matches!(
            width(&automatic_minimum),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "min-width:auto can enlarge a flex item from its contents, even with flex-shrink:0: {automatic_minimum:#?}"
    );

    let definite_minimum = container_query_width_clamp_case(
        vec![
            shell_flex(),
            shrink_zero(),
            container_clamp_rule(
                6,
                "min-width",
                json!({"kind":"length","value":0.0,"unit":"px"}),
            ),
        ],
        150.0,
    );
    assert!(
        matches!(
            width(&definite_minimum),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "min-width:0 removes the content-based automatic minimum: {definite_minimum:#?}"
    );
}

#[test]
fn container_query_border_box_min_width_clamps_before_padding_is_subtracted() {
    let class_rule = |id, order, property, value| {
        rule(
            id,
            ".container",
            json!({"compounds":[class(&["container"])]}),
            ([0, 1, 0], None, order, false),
            property,
            vec![json!({"cssProperty":property,"value":value})],
            json!(null),
        )
    };
    let mut rules = vec![
        width_rule(
            "r-width",
            json!({"compounds":[class(&["container"])]}),
            1,
            200.0,
        ),
        class_rule(
            "r-sizing",
            2,
            "box-sizing",
            json!({"kind":"keyword","value":"border-box"}),
        ),
        class_rule(
            "r-padding-left",
            3,
            "padding-left",
            json!({"kind":"length","value":10.0,"unit":"px"}),
        ),
        class_rule(
            "r-padding-right",
            4,
            "padding-right",
            json!({"kind":"length","value":10.0,"unit":"px"}),
        ),
        class_rule(
            "r-min-width",
            5,
            "min-width",
            json!({"kind":"length","value":190.0,"unit":"px"}),
        ),
        class_rule(
            "r-type",
            6,
            "container-type",
            json!({"kind":"keyword","value":"inline-size"}),
        ),
        class_rule(
            "r-display",
            7,
            "display",
            json!({"kind":"keyword","value":"block"}),
        ),
    ];
    let mut queried = width_rule(
        "r-queried",
        json!({"compounds":[class(&["card"])]}),
        8,
        42.0,
    );
    queried["containers"] =
        json!([{"query":"(min-width: 185px)","minWidth":{"value":185.0,"unit":"px"}}]);
    rules.push(queried);
    rules.sort_by_key(|rule| rule["id"].as_str().map(str::to_owned));

    let target_decl = declaration("width", "width");
    let card = element("card@0", "div", "card", vec![], vec![target_decl]);
    let container = element("container@0", "div", "container", vec![card], vec![]);
    let root = element("root@0", "section", "shell", vec![container], vec![]);
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let card = nested_target(&expanded.model, &[0, 0]);
    assert!(
        width(&card).is_none(),
        "border-box width 200 clamped at 190 leaves only 180px of content, below 185px: {card:#?}"
    );
}

#[test]
fn container_query_flex_basis_blocks_the_width_compile_time_proof() {
    assert_container_query_flex_input_blocks_the_width_compile_time_proof(
        "flex-basis",
        json!({"kind":"length","value":50.0,"unit":"px"}),
        "flex",
    );
}

#[test]
fn container_query_flex_growth_blocks_the_width_compile_time_proof() {
    assert_container_query_flex_input_blocks_the_width_compile_time_proof(
        "flex-grow",
        json!({"kind":"number","value":1.0}),
        "flex",
    );
}

#[test]
fn container_query_multi_keyword_flex_display_blocks_the_width_compile_time_proof() {
    assert_container_query_flex_input_blocks_the_width_compile_time_proof(
        "flex-grow",
        json!({"kind":"number","value":1.0}),
        "inline flex",
    );
}

#[test]
fn container_query_stays_unresolved_with_named_evidence_when_size_is_unproven() {
    let query = json!({"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}});
    let expanded = container_query_case(
        query,
        json!({"kind":"length","value":50.0,"unit":"percent"}),
        true,
    );
    let card = card_element(&expanded.model);
    assert!(
        matches!(
            width(&card),
            Some(sm::StyleValue::Unresolved { reason, .. })
                if reason.contains("content-box inline size")
        ),
        "a percentage container width is not compile-time proof, so the named evidence must surface: {card:#?}"
    );
}

#[test]
fn container_query_uses_layout_proven_input_width() {
    let query = json!({"query":"(min-width: 150px)","minWidth":{"value":150.0,"unit":"px"}});
    let expanded = container_query_case_with_sizes(
        query,
        json!({"kind":"length","value":50.0,"unit":"percent"}),
        true,
        BTreeMap::from([("dui-expand/root/1".to_owned(), 200.0)]),
    );
    let card = card_element(&expanded.model);
    assert!(
        matches!(width(&card), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "the shell-proven 200px input must decide the query even though compile-time width is unproven: {card:#?}"
    );
}

#[test]
fn container_query_range_comparison_keeps_strict_edges() {
    let query = json!({
        "query":"(width > 200px)",
        "logic":{
            "type":"width",
            "minWidth":{"value":200.0,"unit":"px"},
            "minWidthExclusive":true
        }
    });
    let at_edge = container_query_case_with_sizes(
        query.clone(),
        json!({"kind":"length","value":50.0,"unit":"percent"}),
        true,
        BTreeMap::from([("dui-expand/root/1".to_owned(), 200.0)]),
    );
    assert!(
        width(&card_element(&at_edge.model)).is_none(),
        "200px does not satisfy a strict width > 200px query: {at_edge:#?}"
    );
    let above_edge = container_query_case_with_sizes(
        query,
        json!({"kind":"length","value":50.0,"unit":"percent"}),
        true,
        BTreeMap::from([("dui-expand/root/1".to_owned(), 200.5)]),
    );
    assert!(
        matches!(
            width(&card_element(&above_edge.model)),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "200.5px satisfies the strict query: {above_edge:#?}"
    );
}

#[test]
fn container_query_not_and_or_use_tri_state_width_leaves() {
    let width_leaf = |min: f64| json!({"type":"width","minWidth":{"value":min,"unit":"px"}});
    for (logic, applies, label) in [
        (
            json!({"type":"not","query":width_leaf(250.0)}),
            true,
            "not false is true",
        ),
        (
            json!({"type":"not","query":width_leaf(150.0)}),
            false,
            "not true is false",
        ),
        (
            json!({"type":"or","queries":[width_leaf(250.0),width_leaf(150.0)]}),
            true,
            "one true disjunct is enough",
        ),
        (
            json!({"type":"and","queries":[width_leaf(150.0),width_leaf(250.0)]}),
            false,
            "one false conjunct is enough",
        ),
    ] {
        let query = json!({"query":"boolean fixture","logic":logic});
        let expanded = container_query_case(query, json!(null), true);
        let card = card_element(&expanded.model);
        assert_eq!(
            matches!(width(&card), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
            applies,
            "{label}: {card:#?}"
        );
    }
}

#[test]
fn container_query_negative_width_bounds_follow_range_semantics() {
    for (logic, applies, label) in [
        (
            json!({"type":"width","minWidth":{"value":-100.0,"unit":"px"}}),
            true,
            "every nonnegative width is greater than or equal to a negative bound",
        ),
        (
            json!({"type":"width","maxWidth":{"value":-100.0,"unit":"px"}}),
            false,
            "a nonnegative width is never less than or equal to a negative bound",
        ),
    ] {
        let query = json!({"query":"negative range fixture","logic":logic});
        let expanded = container_query_case(query, json!(null), true);
        let card = card_element(&expanded.model);
        assert_eq!(
            matches!(width(&card), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
            applies,
            "{label}: {card:#?}"
        );
    }
}

#[test]
fn container_query_block_axis_features_select_only_size_containers() {
    let query = || {
        json!({"query":"(min-width: 150px) or (height > 10px)","logic":{
            "type":"or","queries":[
                {"type":"width","minWidth":{"value":150.0,"unit":"px"}},
                {"type":"unsupported","reason":"container-feature:height > 10px"}
            ]
        },"unsupported":["container-feature:height > 10px"]})
    };
    let inline = container_query_case(query(), json!(null), true);
    assert!(
        !matches!(
            width(&card_element(&inline.model)),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "an inline-size container is not eligible for a height feature, even in a true width disjunct: {inline:#?}"
    );
    let full = container_query_case_with_type(query(), json!(null), Some("size"), BTreeMap::new());
    assert!(
        matches!(
            width(&card_element(&full.model)),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "a size container is eligible for both features, so the true width disjunct decides: {full:#?}"
    );

    let value_first_height = json!({"query":"(min-width: 150px) or (100px < height < 200px)","logic":{
        "type":"or","queries":[
            {"type":"width","minWidth":{"value":150.0,"unit":"px"}},
            {"type":"unsupported","reason":"container-feature:100px < height < 200px"}
        ]
    },"unsupported":["container-feature:100px < height < 200px"]});
    let inline = container_query_case(value_first_height, json!(null), true);
    assert!(
        !matches!(
            width(&card_element(&inline.model)),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "value-first range syntax still names a block-axis height feature: {inline:#?}"
    );

    let escaped_height = json!({"query":"(min-width: 150px) or (\\68 eight > 10px)","logic":{
        "type":"or","queries":[
            {"type":"width","minWidth":{"value":150.0,"unit":"px"}},
            {"type":"unsupported","reason":"container-feature:\\68 eight > 10px"}
        ]
    },"unsupported":["container-feature:\\68 eight > 10px"]});
    let inline = container_query_case(escaped_height.clone(), json!(null), true);
    assert!(
        !matches!(
            width(&card_element(&inline.model)),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "the escaped identifier \\68 eight decodes to the block-axis height feature: {inline:#?}"
    );
    let full =
        container_query_case_with_type(escaped_height, json!(null), Some("size"), BTreeMap::new());
    assert!(
        matches!(
            width(&card_element(&full.model)),
            Some(sm::StyleValue::Length { value, .. }) if *value == 42.0
        ),
        "a size container remains eligible for the escaped height feature: {full:#?}"
    );
}

#[test]
fn document_root_proven_font_family_resolves_explicit_inherit() {
    let inherit_rule = rule(
        "r1",
        ".btn",
        json!({"compounds":[class(&["btn"])]}),
        ([0, 1, 0], None, 1, false),
        "font-family",
        vec![json!({"cssProperty":"font-family","value":{"kind":"keyword","value":"inherit"}})],
        json!(null),
    );
    let target_decl = declaration("fontFamily", "font-family");
    let button = element("button@0", "div", "btn", vec![], vec![target_decl]);
    let root = element("root@0", "div", "shell", vec![button], vec![]);
    let mut source = model(root, vec![inherit_rule], vec![]);
    source.document_style = serde_json::from_value(json!({
        "root": {
            "style": [{
                "property":"fontFamily",
                "value":{"kind":"keyword","value":"Inter,\"sans-serif\""},
                "from":{"syntax":"stylesheet","text":"font-family:Inter","location":location()},
            }],
        },
    }))
    .expect("document style");
    // Extraction proves the document shell elements, so their class evidence is closed
    // and no component-local class selector can speculatively match them.
    let mut body_node = element("body@0", "body", "", vec![], vec![]);
    body_node["location"] = json!({"file":"src/test.tsx","line":3,"column":1,"start":20,"end":30});
    let mut html_node = element("html@0", "html", "", vec![body_node], vec![]);
    html_node["location"] = json!({"file":"src/test.tsx","line":2,"column":1,"start":10,"end":40});
    let document: sm::Component = serde_json::from_value(json!({
        "id":"document","name":"document","location":location(),
        "root":html_node,
    }))
    .expect("document component");
    source.components.push(document);
    let expanded = expand(&source, Some(800.0));
    let button = nested_target(&expanded.model, &[0]);
    let value = button
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FontFamily)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(value, Some(sm::StyleValue::Keyword { value }) if value.starts_with("Inter")),
        "the explicit inherit must resolve to the document-root proven font family: {button:#?}"
    );
}

#[test]
fn explicit_inherit_stays_unresolved_without_document_root_evidence() {
    let inherit_rule = rule(
        "r1",
        ".btn",
        json!({"compounds":[class(&["btn"])]}),
        ([0, 1, 0], None, 1, false),
        "font-family",
        vec![json!({"cssProperty":"font-family","value":{"kind":"keyword","value":"inherit"}})],
        json!(null),
    );
    let target_decl = declaration("fontFamily", "font-family");
    let button = element("button@0", "div", "btn", vec![], vec![target_decl]);
    let root = element("root@0", "div", "shell", vec![button], vec![]);
    let source = model(root, vec![inherit_rule], vec![]);
    let expanded = expand(&source, Some(800.0));
    let button = nested_target(&expanded.model, &[0]);
    let value = button
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FontFamily)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(value, Some(sm::StyleValue::Unresolved { .. })),
        "without any proven parent or document value, inherit must stay unresolved: {button:#?}"
    );
}

#[test]
fn list_style_type_inherits_from_the_list_to_items() {
    let item = element("item@0", "li", "item", vec![], vec![]);
    let list = element("list@0", "ul", "list", vec![item], vec![]);
    let root = element("root@0", "section", "shell", vec![list], vec![]);
    let dummy = width_rule(
        "r-unused",
        json!({"compounds":[class(&["unused"])]}),
        1,
        42.0,
    );
    let expanded = expand(&model(root, vec![dummy], vec![]), Some(800.0));
    let item = nested_target(&expanded.model, &[0, 0]);
    let value = item
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::ListStyleType)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(value, Some(sm::StyleValue::Keyword { value }) if value == "disc"),
        "the UA list-style-type disc must inherit from the ul onto the li: {item:#?}"
    );
}

#[test]
fn author_list_style_type_none_wins_and_inherits() {
    let none_rule = rule(
        "r-none",
        ".list",
        json!({"compounds":[class(&["list"])]}),
        ([0, 1, 0], None, 1, false),
        "list-style-type",
        vec![json!({"cssProperty":"list-style-type","value":{"kind":"keyword","value":"none"}})],
        json!(null),
    );
    let item = element("item@0", "li", "item", vec![], vec![]);
    let list = element("list@0", "ul", "list", vec![item], vec![]);
    let root = element("root@0", "section", "shell", vec![list], vec![]);
    let expanded = expand(&model(root, vec![none_rule], vec![]), Some(800.0));
    let item = nested_target(&expanded.model, &[0, 0]);
    let value = item
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::ListStyleType)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(value, Some(sm::StyleValue::Keyword { value }) if value == "none"),
        "author none beats the UA disc and inherits onto the li: {item:#?}"
    );
}

#[test]
fn svg_transform_presentation_attribute_types_unitless_translations() {
    let mut group = element("group@0", "g", "tick", vec![], vec![]);
    group["props"]["transform"] = json!({"kind":"literal","value":"translate(0 -10)"});
    let image = element("image@0", "svg", "chart", vec![group], vec![]);
    let root = element("root@0", "section", "shell", vec![image], vec![]);
    let dummy = width_rule(
        "r-unused",
        json!({"compounds":[class(&["unused"])]}),
        1,
        42.0,
    );
    let expanded = expand(&model(root, vec![dummy], vec![]), Some(800.0));
    let group = nested_target(&expanded.model, &[0, 0]);
    let value = group
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Transform)
        .map(|declaration| &declaration.value);
    let Some(sm::StyleValue::Transforms { operations }) = value else {
        panic!("the unitless attribute translation must type as transform operations: {group:#?}");
    };
    let serialized = serde_json::to_value(operations).expect("serialize operations");
    assert!(
        serialized
            == json!([{"translate":{"x":{"value":0,"unit":"px"},"y":{"value":-10,"unit":"px"}}}]),
        "unitless numbers are user units in the SVG attribute grammar: {serialized}"
    );
}

#[test]
fn physical_overflow_only_bypasses_axis_mapping_without_a_possible_competitor() {
    for (direction, challenger, proven) in [
        ("rtl", "overflow-block", true),
        ("auto", "", true),
        ("rtl", "", true),
        ("auto", "unrelated", true),
        ("", "vertical", true),
        ("auto", "overflow-inline", false),
        // A proven rtl writing mode maps overflow-block onto overflow-y; the
        // writing-direction tests cover that winner.
        ("vertical-unknown", "overflow-block", false),
        ("auto", "all", false),
        ("auto", "inline", false),
        ("auto", "animation-name", false),
        ("auto", "unreadable", false),
    ] {
        let mut child = element("target@0", "div", "card", vec![], vec![]);
        if challenger == "inline" {
            child["props"]["style"] = json!({"kind":"literal","value":{"overflowBlock":"hidden"}});
        }
        let mut root = element("root@0", "section", "shell", vec![child], vec![]);
        // `auto` stands for a `dir` attribute whose value is not static: a static
        // `dir=auto` over text without a strong character is ltr (HTML §3.2.6.4).
        if direction == "auto" || direction == "vertical-unknown" {
            root["props"]["dir"] = json!({"kind":"opaque","text":"dir","reads":[]});
        } else if !direction.is_empty() {
            root["props"]["dir"] = json!({"kind":"literal","value":direction});
        }
        let make_rule = |id: &str, selector: &str, name: &str, keyword: &str| {
            rule(
                id,
                selector,
                json!({"compounds":[class(&[selector])]}),
                ([0, 1, 0], None, 2, false),
                name,
                vec![],
                json!({"kind":"keyword","value":keyword}),
            )
        };
        let mut rules = vec![rule(
            "r1",
            ".card",
            json!({"compounds":[class(&["card"])]}),
            ([0, 1, 0], None, 1, false),
            "overflow",
            vec![
                json!({"cssProperty":"overflow-x","value":{"kind":"keyword","value":"auto"}}),
                json!({"cssProperty":"overflow-y","value":{"kind":"keyword","value":"hidden"}}),
            ],
            json!(null),
        )];
        match challenger {
            "unrelated" => rules.push(make_rule("r2", "other", "overflow-block", "hidden")),
            "vertical" => rules.push(make_rule("r2", "shell", "writing-mode", "vertical-rl")),
            "animation-name" => rules.push(make_rule("r2", "card", "animation-name", "shift")),
            "all" => rules.push(make_rule("r2", "card", "all", "initial")),
            "overflow-inline" | "overflow-block" => {
                rules.push(make_rule("r2", "card", challenger, "scroll"))
            }
            _ => {}
        }
        let mut source = model_with_keyframes(
            root,
            rules,
            vec![],
            vec![keyframes("shift", &["overflow-block"])],
        );
        if challenger == "unreadable" {
            source
                .built_css_cascade
                .as_mut()
                .expect("table")
                .unknown_sheets
                .push(sm::BuiltCssUnknownSheet {
                    position: 1,
                    href: None,
                    reason: "pending".into(),
                    when: vec![],
                });
        }
        let got = target(&expand(&source, Some(800.0)).model);
        for (property, expected) in [
            (sm::StyleProperty::OverflowX, "auto"),
            (
                sm::StyleProperty::OverflowY,
                if challenger == "overflow-block" {
                    "scroll"
                } else {
                    "hidden"
                },
            ),
        ] {
            let value = got
                .style
                .iter()
                .find(|d| d.property == property)
                .map(|d| &d.value);
            if proven {
                assert!(
                    matches!(value, Some(sm::StyleValue::Keyword { value }) if value == expected),
                    "{direction} {challenger} {property:?} {value:?}"
                );
            } else {
                assert!(
                    matches!(value, Some(sm::StyleValue::Unresolved { .. })),
                    "{direction} {challenger} {property:?} {value:?}"
                );
            }
        }
    }
}

#[test]
fn physical_overflow_cache_separates_inline_competitors_in_both_orders() {
    let overflow = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "overflow-x",
        vec![],
        json!({"kind":"keyword","value":"auto"}),
    );
    for inline_at in [0, 1] {
        let mut children = vec![
            element("first", "div", "card", vec![], vec![]),
            element("second", "div", "card", vec![], vec![]),
        ];
        children[inline_at]["props"]["style"] =
            json!({"kind":"literal","value":{"overflowInline":"clip"}});
        let mut root = element("root@0", "section", "shell", children, vec![]);
        root["props"]["dir"] = json!({"kind":"opaque","text":"dir","reads":[]});
        let expanded = expand(&model(root, vec![overflow.clone()], vec![]), Some(390.0));
        for (index, node) in expanded.model.components[0]
            .root
            .children()
            .iter()
            .enumerate()
        {
            let sm::Node::Element(child) = node else {
                panic!("element")
            };
            let column = child
                .style
                .iter()
                .find(|d| d.property == sm::StyleProperty::OverflowX)
                .expect("overflow");
            assert_eq!(
                matches!(&column.value, sm::StyleValue::Unresolved { .. }),
                index == inline_at
            );
        }
    }
}

#[test]
fn inline_geometry_uses_proven_inherited_variables_and_preserves_source() {
    for (property, raw, expected) in [
        ("top", "var(--gap)", Some(12.0)),
        ("left", "var(--none, -3px)", Some(-3.0)),
        ("width", "var(--gap)", Some(12.0)),
        ("height", "var(--none, -3px)", None),
        ("top", "var(--missing)", None),
        ("top", "var(--none, red)", None),
    ] {
        let inline = json!({"property":property,"value":{"kind":"unresolved","text":raw,"reason":"CSS custom property depends on the element cascade environment"},
            "from":{"syntax":"inline","text":format!("{property}: {raw}"),"location":location()}});
        let child = element("target@0", "div", "card", vec![], vec![inline]);
        let root = element("root@0", "section", "parent", vec![child], vec![]);
        let rule = custom_rule(
            "r1",
            "parent",
            1,
            false,
            None,
            "--gap",
            json!({"kind":"length","unit":"px","value":12.0}),
        );
        let node = target(&expand(&model(root, vec![rule], vec![]), Some(800.)).model);
        let result = node
            .style
            .iter()
            .find(|d| d.from.syntax == sm::StyleSyntax::Inline)
            .expect("inline");
        assert!(result.from.text.contains(raw));
        match expected {
            Some(want) => assert!(
                matches!(result.value,sm::StyleValue::Length{value,..} if value==want),
                "{result:?}"
            ),
            None => assert!(
                matches!(result.value, sm::StyleValue::Unresolved { .. }),
                "{result:?}"
            ),
        }
    }
}

fn inline_variable_case(
    property: &str,
    raw: &str,
    important: bool,
    extra: Vec<Value>,
    unknown: bool,
) -> sm::Element {
    let inline = json!({"property":property,"value":{"kind":"unresolved","text":raw,"reason":"CSS custom property depends on the element cascade environment"},
        "important":important,"from":{"syntax":"inline","text":format!("{property}: {raw}"),"location":location()}});
    let child = element("target@0", "a", "card", vec![], vec![inline]);
    let root = element("root@0", "section", "parent", vec![child], vec![]);
    let mut rules = vec![
        custom_rule(
            "r1",
            "parent",
            1,
            false,
            None,
            "--weight",
            json!({"kind":"number","value":500.0}),
        ),
        custom_rule(
            "r2",
            "parent",
            2,
            false,
            None,
            "--face",
            json!({"kind":"keyword","value":"Example Sans, serif"}),
        ),
        custom_rule(
            "r3",
            "parent",
            3,
            false,
            None,
            "--ink",
            json!({"kind":"color","value":"#123456"}),
        ),
    ];
    rules.extend(extra);
    let mut source = model(root, rules, vec![]);
    if unknown {
        source = with_unknown_sheets(source, unbounded_unknown_sheet());
    }
    target(&expand(&source, Some(800.)).model)
}

#[test]
fn inline_text_variables_follow_inheritance_fallback_and_importance() {
    for (property, raw, expected) in [
        (
            "fontWeight",
            "var(--weight)",
            json!({"kind":"number","value":500.0}),
        ),
        (
            "fontWeight",
            "var(--none, var(--weight))",
            json!({"kind":"number","value":500.0}),
        ),
        (
            "fontWeight",
            "var(--none, bold)",
            json!({"kind":"number","value":700.0}),
        ),
        (
            "fontFamily",
            "var(--face)",
            json!({"kind":"keyword","value":"\"Example Sans\", serif"}),
        ),
        (
            "color",
            "var(--ink)",
            json!({"kind":"color","value":"#123456"}),
        ),
    ] {
        let node = inline_variable_case(property, raw, false, vec![], false);
        let d = node
            .style
            .iter()
            .find(|d| d.from.syntax == sm::StyleSyntax::Inline)
            .expect("inline evidence");
        assert!(d.from.text.contains(raw));
        assert_eq!(
            d.value,
            serde_json::from_value::<sm::StyleValue>(expected).expect("expected value"),
            "{raw}"
        );
    }
    for (important, want) in [(false, 700.), (true, 500.)] {
        let competing = rule(
            "r4",
            ".card",
            json!({"compounds":[class(&["card"])]}),
            ([0, 1, 0], None, 4, true),
            "font-weight",
            vec![],
            json!({"kind":"number","value":700.}),
        );
        let node = inline_variable_case(
            "fontWeight",
            "var(--weight)",
            important,
            vec![competing],
            false,
        );
        let winner = node
            .style
            .iter()
            .rev()
            .find(|d| d.property == sm::StyleProperty::FontWeight)
            .expect("weight");
        assert!(
            matches!(winner.value,sm::StyleValue::Number{value} if value==want),
            "{important}: {:?}",
            node.style
        );
    }
}

#[test]
fn inline_text_variables_do_not_guess_invalid_or_incomplete_values() {
    for (property, raw, unknown) in [
        ("fontWeight", "var(--missing)", false),
        ("fontWeight", "var(--weight)", true),
        ("fontWeight", "var(--none, 1001)", false),
        ("fontWeight", "var(--none, 0)", false),
        ("fontWeight", "var(--none, 5)00", false),
        ("fontWeight", "var(--none, var(--x, 5)00)", false),
        ("fontWeight", "var(--face)", false),
        ("fontFamily", "var(--weight)", false),
        ("fontFamily", "var(--none, inherit)", false),
        ("fontFamily", "'var(--face)'", false),
        ("color", "var(--none, currentColor)", false),
        ("color", "var(--weight)", false),
    ] {
        let node = inline_variable_case(property, raw, false, vec![], unknown);
        assert!(
            !node
                .style
                .iter()
                .any(|d| d.from.syntax == sm::StyleSyntax::Inline
                    && !matches!(d.value, sm::StyleValue::Unresolved { .. })),
            "{raw}: {:?}",
            node.style
        );
    }
}

fn wrap_case(rules: &[(&str, &str, &str, bool)]) -> dui_expand::ExpandedModel {
    let leaf = element("leaf@0", "span", "leaf", vec![], vec![]);
    let heading = element("heading@0", "h1", "title", vec![leaf], vec![]);
    let root = element("root@0", "section", "shell", vec![heading], vec![]);
    let rules = rules
        .iter()
        .enumerate()
        .map(|(i, &(class_name, name, value, important))| {
            let mut r = rule(
                &format!("r{i}"),
                "test",
                json!({"compounds":[class(&[class_name])]}),
                ([0, 1, 0],
                None,
                i as u32,
                important),
                name,
                vec![],
                json!({"kind":"keyword","value":value}),
            );
            r["declarations"][0]["from"]["text"] = json!(format!("{name}:{value}"));
            if name == "text-wrap" {
                if matches!(value, "wrap" | "nowrap") {
                    r["declarations"][0]["longhands"] = json!([
                        {"cssProperty":"text-wrap-mode","value":{"kind":"keyword","value":value}}
                    ]);
                    r["declarations"][0]["omittedLonghandResets"] = json!([
                        {"cssProperty":"text-wrap-style","value":{"kind":"keyword","value":"greedy"}}
                    ]);
                } else if matches!(value, "balance" | "pretty") {
                    r["declarations"][0]["longhands"] = json!([
                        {"cssProperty":"text-wrap-style","value":{"kind":"keyword","value":value}}
                    ]);
                    r["declarations"][0]["omittedLonghandResets"] = json!([
                        {"cssProperty":"text-wrap-mode","value":{"kind":"keyword","value":"wrap"}}
                    ]);
                } else if matches!(value, "initial" | "inherit" | "unset" | "revert" | "revert-layer") {
                    r["declarations"][0]["longhands"] = json!([
                        {"cssProperty":"text-wrap-mode","value":{"kind":"keyword","value":value}},
                        {"cssProperty":"text-wrap-style","value":{"kind":"keyword","value":value}}
                    ]);
                }
            }
            r
        })
        .collect();
    expand(&model(root, rules, vec![]), Some(390.0))
}

#[test]
fn text_overflow_maps_to_the_inline_truncation_union() {
    let expanded = wrap_case(&[("title", "text-overflow", "ellipsis", false)]);
    let title = target(&expanded.model);
    assert_keyword(&title, sm::StyleProperty::InlineTruncation, "ellipsis");
    assert!(
        !title
            .unmodeled_style
            .iter()
            .any(|entry| entry.css_property == "text-overflow"),
        "{title:#?}"
    );
}

#[test]
fn text_wrap_inherits_and_can_be_reset_without_changing_collapse() {
    for (base, nowrap, wrap) in [
        ("normal", "nowrap", "normal"),
        ("pre-wrap", "pre", "pre-wrap"),
    ] {
        for reset in ["wrap", "initial"] {
            let expanded = wrap_case(&[
                ("shell", "white-space", base, false),
                ("title", "text-wrap", "nowrap", false),
                ("leaf", "text-wrap-mode", reset, false),
            ]);
            let title = target(&expanded.model);
            assert_keyword(&title, sm::StyleProperty::WhiteSpace, nowrap);
            let leaf = nested_target(&expanded.model, &[0, 0]);
            assert_keyword(&leaf, sm::StyleProperty::WhiteSpace, wrap);
            assert!(title.unmodeled_style.is_empty() && leaf.unmodeled_style.is_empty());
        }
    }
    let expanded = wrap_case(&[("title", "text-wrap", "nowrap", false)]);
    let leaf = nested_target(&expanded.model, &[0, 0]);
    assert_keyword(&leaf, sm::StyleProperty::WhiteSpace, "nowrap");
    assert!(
        leaf.style
            .iter()
            .any(|s| s.property == sm::StyleProperty::WhiteSpace
                && s.from.text == "text-wrap:nowrap")
    );
}

#[test]
fn text_wrap_competes_with_white_space_by_priority_and_source_order() {
    for (first, second, expected) in [
        (
            ("white-space", "pre", false),
            ("text-wrap", "wrap", false),
            "pre-wrap",
        ),
        (
            ("white-space", "pre", true),
            ("text-wrap", "wrap", false),
            "pre",
        ),
        (
            ("text-wrap-mode", "nowrap", false),
            ("white-space", "normal", false),
            "normal",
        ),
        (
            ("text-wrap", "nowrap", true),
            ("white-space", "pre-wrap", false),
            "pre",
        ),
        (
            ("text-wrap", "nowrap", false),
            ("text-wrap-mode", "wrap", false),
            "normal",
        ),
    ] {
        let expanded = wrap_case(&[
            ("title", first.0, first.1, first.2),
            ("title", second.0, second.1, second.2),
        ]);
        let title = target(&expanded.model);
        assert_keyword(&title, sm::StyleProperty::WhiteSpace, expected);
        assert!(title.unmodeled_style.is_empty());
    }
}

#[test]
fn text_wrap_style_resets_only_the_mode_and_is_modeled() {
    for style in ["balance", "pretty"] {
        for (space, expected) in [("nowrap", "normal"), ("pre", "pre-wrap")] {
            let expanded = wrap_case(&[
                ("shell", "white-space", space, false),
                ("title", "text-wrap", style, false),
            ]);
            let title = target(&expanded.model);
            assert_keyword(&title, sm::StyleProperty::WhiteSpace, expected);
            let leaf = nested_target(&expanded.model, &[0, 0]);
            assert_keyword(&leaf, sm::StyleProperty::WhiteSpace, expected);
            assert_keyword(&title, sm::StyleProperty::LineBreakStrategy, style);
            assert!(
                title.unmodeled_style.is_empty(),
                "{style}: {:?}",
                title.unmodeled_style
            );
            assert_keyword(&leaf, sm::StyleProperty::LineBreakStrategy, style);
        }
        let expanded = wrap_case(&[
            ("title", "white-space", "nowrap", true),
            ("title", "text-wrap", style, false),
            ("leaf", "text-wrap-mode", "wrap", false),
        ]);
        let title = target(&expanded.model);
        assert_keyword(&title, sm::StyleProperty::WhiteSpace, "nowrap");
        assert_keyword(&title, sm::StyleProperty::LineBreakStrategy, style);
        assert!(
            title.unmodeled_style.is_empty(),
            "{style}: {:?}",
            title.unmodeled_style
        );
        let leaf = nested_target(&expanded.model, &[0, 0]);
        assert_keyword(&leaf, sm::StyleProperty::WhiteSpace, "normal");
        assert_keyword(&leaf, sm::StyleProperty::LineBreakStrategy, style);
    }
}

#[test]
fn text_wrap_preserves_unmodeled_evidence_for_unsupported_combinations() {
    for (name, value, mode) in [
        ("white-space", "pre-line", "nowrap"),
        ("white-space-collapse", "preserve-breaks", "nowrap"),
    ] {
        let expanded = wrap_case(&[
            ("title", name, value, name == "text-wrap-mode"),
            ("title", "text-wrap", mode, false),
        ]);
        let title = target(&expanded.model);
        assert!(
            title.unmodeled_style.iter().any(
                |s| s.css_property == "text-wrap-mode" && s.text == format!("text-wrap:{mode}")
            ),
            "{name}:{value} and {mode}"
        );
    }
}

#[test]
fn text_wrap_mode_explicit_inheritance_keeps_local_space_preservation() {
    for mode in ["inherit", "unset"] {
        let expanded = wrap_case(&[
            ("shell", "white-space", "normal", false),
            ("shell", "text-wrap", "nowrap", false),
            ("title", "white-space", "pre-wrap", false),
            ("title", "text-wrap-mode", mode, false),
        ]);
        assert_keyword(
            &target(&expanded.model),
            sm::StyleProperty::WhiteSpace,
            "pre",
        );
    }
}

#[test]
fn text_wrap_retains_evidence_when_an_inline_value_can_compete() {
    let mut inline = direct_declaration(
        "whiteSpace",
        json!({"kind":"keyword","value":"pre-wrap"}),
        "white-space:pre-wrap",
    );
    inline["from"]["syntax"] = json!("inline");
    let title = element("title@0", "div", "title", vec![], vec![inline]);
    let root = element("root@0", "section", "shell", vec![title], vec![]);
    let mut nowrap = rule(
        "r0",
        ".title",
        json!({"compounds":[class(&["title"])]}),
        ([0, 1, 0], None, 0, false),
        "text-wrap",
        vec![],
        json!({"kind":"keyword","value":"nowrap"}),
    );
    nowrap["declarations"][0]["from"]["text"] = json!("text-wrap:nowrap");
    let expanded = expand(&model(root, vec![nowrap], vec![]), Some(390.0));
    let title = target(&expanded.model);
    assert_keyword(&title, sm::StyleProperty::WhiteSpace, "pre-wrap");
    assert!(
        title
            .unmodeled_style
            .iter()
            .any(|entry| entry.css_property == "text-wrap")
    );
}

fn animated_variable_case(css: &str, legacy: bool) -> sm::Element {
    compiled_variable_case(css, legacy, vec![])
}

fn compiled_variable_case(css: &str, legacy: bool, inline: Vec<Value>) -> sm::Element {
    let sheet = dui_css::StylesheetFile::parse("styles/app.css", css.into()).expect("compiled CSS");
    let mut cascade = dui_css::parse_file(&sheet).model;
    if legacy {
        cascade.keyframes[0].properties_unknown = true;
    }
    let card = element("card@0", "div", "card", vec![], inline);
    let panel = element("panel@0", "section", "panel", vec![card], vec![]);
    let root = element("root@0", "main", "root", vec![panel], vec![]);
    let mut source = model(root, vec![], vec![]);
    source.files.push(sm::SourceFile {
        path: "styles/app.css".into(),
        language: sm::Language::Css,
        sha256: "0".repeat(64),
        imports: vec![],
    });
    source.files.sort_by(|a, b| a.path.cmp(&b.path));
    source.built_css_cascade = Some(cascade);
    nested_target(
        &expand_with_execution(&source, Some(390.0), true).model,
        &[0, 0],
    )
}

#[test]
fn inline_text_variables_respect_animated_and_local_custom_properties() {
    for (rules, expected) in [
        (
            ".panel{--weight:500;--alias:var(--weight)}.card{--weight:300}",
            Some(500.),
        ),
        (".panel{--alias:500;animation:change 1s}", None),
        (
            ".panel{--alias:500;animation:change 1s}.card{--alias:600}",
            Some(600.),
        ),
        (".card{--alias:500;animation:direct 1s}", None),
    ] {
        let css = format!(
            "@keyframes change{{to{{--alias:900}}}}@keyframes direct{{to{{font-weight:900}}}}{rules}"
        );
        let raw = "var(--alias, 400)";
        let inline = json!({"property":"fontWeight","value":{"kind":"unresolved","text":raw,"reason":"CSS custom property depends on the element cascade environment"},
            "from":{"syntax":"inline","text":format!("font-weight:{raw}"),"location":location()}});
        let card = compiled_variable_case(&css, false, vec![inline]);
        let weight = card
            .style
            .iter()
            .find(|d| {
                d.from.syntax == sm::StyleSyntax::Inline
                    && d.property == sm::StyleProperty::FontWeight
            })
            .expect("inline weight");
        match expected {
            None => assert!(
                matches!(weight.value, sm::StyleValue::Unresolved { .. }),
                "{rules}: {weight:?}"
            ),
            Some(want) => assert!(
                matches!(weight.value,sm::StyleValue::Number{value} if value==want),
                "{rules}: {weight:?}"
            ),
        }
    }
}

#[test]
fn animated_variable_keeps_independent_literals_and_unrelated_variables() {
    for declarations in [
        "animation:reveal 1s;width:42px",
        "animation:reveal 1s;--Gap:42px;width:var(--Gap)",
        "animation:reveal 1s;--other:42px;width:var(--other,var(--gap))",
        "--gap:42px;width:var(--gap)",
    ] {
        let css = format!(
            "@keyframes reveal{{from{{--gap:0px}}to{{--gap:var(--size,10px)}}}}.card{{{declarations}}}"
        );
        let card = animated_variable_case(&css, false);
        assert!(
            matches!(
                width(&card),
                Some(sm::StyleValue::Length { value: 42.0, .. })
            ),
            "{css}: {:?}",
            width(&card)
        );
        assert_keyword(&card, sm::StyleProperty::Display, "block");
    }
}

#[test]
fn animated_variable_prevents_static_or_fallback_geometry_across_ancestors() {
    for rules in [
        ".card{animation:reveal 1s;--gap:42px;width:var(--gap)}",
        ".card{animation:reveal 1s;width:var(--gap,42px)}",
        ".card{animation:reveal 1s;--a:var(--gap,42px);--b:var(--a);width:var(--b)}",
        ".panel{animation:reveal 1s;--gap:42px}.card{width:var(--gap)}",
        ".panel{animation:reveal 1s;--size:var(--gap,42px)}.card{--gap:8px;width:var(--size)}",
        ".panel{animation:reveal 1s}.card{width:var(--missing,var(--gap,42px))}",
        ".card{animation:reveal 1s;width:var(--gap/**/,42px)}",
        r".card{animation:reveal 1s;width:var(--g\61 p,42px)}",
    ] {
        let css = format!("@keyframes reveal{{to{{--gap:var(--size,10px)}}}}{rules}");
        let card = animated_variable_case(&css, false);
        assert!(
            matches!(width(&card), Some(sm::StyleValue::Unresolved { .. })),
            "{rules}: {:?}",
            width(&card)
        );
    }
}

#[test]
fn animated_variable_local_reset_blocks_inheritance_and_dynamic_names_do_not_recurse() {
    let css = "@keyframes reveal{to{--gap:5px}}.panel{animation:reveal 1s}.card{--gap:42px;width:var(--gap)}";
    let card = animated_variable_case(css, false);
    assert!(matches!(
        width(&card),
        Some(sm::StyleValue::Length { value: 42.0, .. })
    ));
    let css = "@keyframes reveal{to{--name:other}}.card{--name:reveal;animation-name:var(--name);width:42px}";
    assert!(matches!(
        width(&animated_variable_case(css, false)),
        Some(sm::StyleValue::Unresolved { .. })
    ));
}

#[test]
fn animated_variable_keeps_legacy_unknown_and_direct_keyframe_effects() {
    let css =
        "@keyframes reveal{to{--gap:5px;opacity:0}}.card{animation:reveal 1s;opacity:1;width:42px}";
    let card = animated_variable_case(css, false);
    assert!(matches!(
        width(&card),
        Some(sm::StyleValue::Length { value: 42.0, .. })
    ));
    assert!(matches!(
        opacity(&card),
        Some(sm::StyleValue::Unresolved { .. })
    ));
    assert!(matches!(
        width(&animated_variable_case(css, true)),
        Some(sm::StyleValue::Unresolved { .. })
    ));
}

#[test]
fn named_grid_areas_and_named_placements_model_valid_matrices_and_reject_invalid_ones() {
    use sm::StyleProperty as P;
    let run = |raw: &str, area: &str, columns: &str, unknown: bool| {
        let child = element("target@0", "article", "card", vec![], vec![]);
        let parent = element("root@0", "section", "shell", vec![child], vec![]);
        let mut rules = vec![grid_rule("a", 1, "grid-area", area)];
        rules[0]["declarations"][0]["from"]["text"] = json!(format!("grid-area: {area};"));
        for (id, order, css, value) in [
            ("d", 2, "display", "grid"),
            ("r", 3, "grid-template-rows", "40px 60px"),
            ("s", 4, "grid-template-columns", columns),
            ("t", 5, "grid-template-areas", raw),
        ] {
            let mut rule = grid_rule(id, order, css, value);
            rule["declarations"][0]["from"]["text"] = json!(format!("{css}: {value};"));
            rule["selector"] = json!(".shell");
            rule["selectorAst"] = json!({"compounds":[class(&["shell"])]});
            rules.push(rule);
        }
        let mut source = model(parent, rules, vec![]);
        source.extractor.name = "dui-lang-html".into();
        if unknown {
            source = with_unknown_sheets(source, unbounded_unknown_sheet());
        }
        expand(&source, Some(800.)).model
    };
    let good = r#""nav body" "nav .""#;
    let expanded = run(good, "nav", "30px 1fr", false);
    let sm::Node::Element(shell) = &expanded.components[0].root else {
        panic!("expected shell element");
    };
    assert_eq!(
        style_value(shell, P::GridTemplateAreas),
        Some(&sm::StyleValue::GridAreas {
            rows: vec![
                vec![Some("nav".into()), Some("body".into())],
                vec![Some("nav".into()), None],
            ],
        })
    );
    assert!(
        !shell
            .unmodeled_style
            .iter()
            .any(|entry| entry.css_property == "grid-template-areas")
    );
    let child = target(&expanded);
    for property in [
        P::GridColumnStart,
        P::GridColumnEnd,
        P::GridRowStart,
        P::GridRowEnd,
    ] {
        assert_eq!(
            style_value(&child, property),
            Some(&sm::StyleValue::GridLine {
                name: "nav".into(),
                index: None,
                span: false,
            }),
            "{property:?}"
        );
    }

    let unknown_expanded = run(good, "nav", "30px 1fr", true);
    let sm::Node::Element(unknown_shell) = &unknown_expanded.components[0].root else {
        panic!("expected shell element");
    };
    assert!(matches!(
        style_value(unknown_shell, P::GridTemplateAreas),
        Some(sm::StyleValue::Unresolved { .. })
    ));
    let unknown_child = target(&unknown_expanded);
    assert!(matches!(
        style_value(&unknown_child, P::GridColumnStart),
        Some(sm::StyleValue::Unresolved { .. })
    ));

    for invalid_template in [r#""nav nav" "nav .""#, r#""nav body" "nav""#] {
        let invalid_expanded = run(invalid_template, "nav", "30px 1fr", false);
        let sm::Node::Element(invalid_shell) = &invalid_expanded.components[0].root else {
            panic!("expected shell element");
        };
        assert!(
            matches!(
                style_value(invalid_shell, P::GridTemplateAreas),
                Some(sm::StyleValue::Unresolved { .. })
            ),
            "{invalid_template}"
        );
    }

    let css = r#"
      .panel {
        display: grid;
        grid-template: ". scrollbar-y" 1fr "scrollbar-x ." auto / 1fr auto;
      }
      .glyph {
        grid-area: scrollbar-y;
      }
    "#;
    let expanded_coreui = expand(&generated_source(css), Some(1440.)).model;
    let sm::Node::Element(panel) = &expanded_coreui.components[0].root else {
        panic!("expected panel element");
    };
    assert_eq!(
        style_value(panel, P::GridTemplateAreas),
        Some(&sm::StyleValue::GridAreas {
            rows: vec![
                vec![None, Some("scrollbar-y".into())],
                vec![Some("scrollbar-x".into()), None],
            ],
        })
    );
    assert!(
        !panel
            .style
            .iter()
            .any(|d| d.property == P::GridColumnMinimum)
    );
    assert!(!panel.unmodeled_style.iter().any(|entry| matches!(
        entry.css_property.as_str(),
        "grid-template" | "grid-template-areas"
    )));
    let scrollbar_y = target(&expanded_coreui);
    for property in [
        P::GridRowStart,
        P::GridColumnStart,
        P::GridRowEnd,
        P::GridColumnEnd,
    ] {
        assert_eq!(
            style_value(&scrollbar_y, property),
            Some(&sm::StyleValue::GridLine {
                name: "scrollbar-y".into(),
                index: None,
                span: false,
            }),
            "{property:?}"
        );
    }
}

fn generated_source(css: &str) -> sm::SourceModel {
    let sheet =
        dui_css::StylesheetFile::parse("styles/compiled.css", css.into()).expect("stylesheet");
    let child = element("glyph", "i", "glyph", vec![], vec![]);
    let mut source = model(
        element("panel", "div", "panel", vec![child], vec![]),
        vec![],
        vec![],
    );
    source.extractor.name = "dui-lang-html".into();
    let mut css_file = source.files[0].clone();
    css_file.path = "styles/compiled.css".into();
    source.files.push(css_file);
    source.built_css_cascade = Some(dui_css::parse_file(&sheet).model);
    source
}

fn generated_icon(css: &str, width: f64) -> sm::Element {
    target(&expand(&generated_source(css), Some(width)).model)
}

#[test]
fn generated_text_uses_compiled_content_without_inventing_dom_children() {
    let css = r#"::before { box-sizing: border-box }
      .panel .glyph::before { content: "\eb0f" }
      .other::before { content: "bad" }
      .glyph::before { content: "lower specificity" }
      .glyph::after { content: "가\"나" }
      @media (min-width: 900px) { .glyph::before { content: "wide" !important } }"#;
    let small = generated_icon(css, 390.);
    assert!(small.children.is_empty());
    let both = small.generated_text.expect("generated text");
    let before = both.before.expect("before");
    assert_eq!(before.text, "\u{eb0f}");
    assert_eq!(before.location.file, "styles/compiled.css");
    assert_eq!(both.after.expect("after").text, "가\"나");
    let wide = generated_icon(css, 1440.);
    assert_eq!(
        wide.generated_text
            .expect("wide")
            .before
            .expect("before")
            .text,
        "wide"
    );
}

#[test]
fn generated_text_withholds_nonliteral_or_separately_styled_pseudo_elements() {
    for extra in [
        "content:none",
        "content:attr(title)",
        "content:counter(item)",
        "content:var(--content)",
        "content:'a' 'b'",
        "content:url(image.png)",
        "display:none",
        "font-size:20px",
        "position:absolute",
        "all:unset",
    ] {
        let css = format!(".glyph::before{{content:'old'}} .glyph::before{{{extra}}}");
        assert!(generated_icon(&css, 390.).generated_text.is_none(), "{css}");
    }
}

#[test]
fn generated_text_requires_closed_sheet_and_selector_evidence() {
    let source = generated_source(".glyph::before{content:'label'}");
    let unreadable = with_unknown_sheets(source, unbounded_unknown_sheet());
    assert!(
        target(&expand(&unreadable, Some(390.)).model)
            .generated_text
            .is_none()
    );
    let uncertain = generated_source(
        ".glyph::before{content:'label'} @media (min-width:800px){.glyph::before{content:'large'}}",
    );
    assert!(
        target(&expand(&uncertain, None).model)
            .generated_text
            .is_none()
    );
}

#[test]
fn generated_text_does_not_turn_the_host_into_a_nonempty_element() {
    let icon = generated_icon(
        ".glyph:empty::before{content:'A'} .glyph:not(:empty)::after{content:'B'}",
        390.,
    );
    let text = icon.generated_text.expect("generated label");
    assert_eq!(text.before.expect("before").text, "A");
    assert!(text.after.is_none());
    assert!(icon.children.is_empty());
}

fn generated_side(css: &str, before: bool) -> Option<sm::Element> {
    let boxes = generated_icon(css, 390.).generated_boxes?;
    let node = if before { boxes.before } else { boxes.after };
    match node {
        Some(sm::Node::Element(element)) => Some(element),
        _ => None,
    }
}

fn generated_box_text(element: &sm::Element) -> String {
    element
        .children
        .iter()
        .filter_map(|child| match child {
            sm::Node::Text(text) => match text.parts.as_slice() {
                [sm::Expr::Literal { value }] => value.as_str().map(str::to_owned),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

#[test]
fn generated_boxes_carry_their_own_cascaded_style_and_inherit_from_the_host() {
    let css = r#"
      .glyph { color: rgb(1, 2, 3); font-size: 20px }
      * { width: 99px }
      .glyph::before { content: ""; position: absolute; width: 8px; height: 1em; background-color: red }
      .panel .glyph::before { width: 12px }
      .glyph:after { content: "a" "b"; display: block }"#;
    let before = generated_side(css, true).expect("before box");
    assert_eq!(before.tag, sm::GENERATED_BEFORE_TAG);
    assert_eq!(
        before.id,
        format!("{}::before", generated_icon(css, 390.).id)
    );
    assert!(before.children.is_empty());
    assert_eq!(
        px(style_value(&before, sm::StyleProperty::Width).cloned()),
        Some(12.),
        "* never matches a pseudo-element, and the more specific rule wins"
    );
    assert_eq!(
        style_value(&before, sm::StyleProperty::Position),
        Some(&sm::StyleValue::Keyword {
            value: "absolute".into()
        })
    );
    assert!(before.unmodeled_style.is_empty());
    assert!(before.unresolved_style.is_empty());
    let after = generated_side(css, false).expect("after box");
    assert_eq!(generated_box_text(&after), "ab");
    let host = generated_icon(css, 390.);
    assert!(host.children.is_empty());
    assert_eq!(
        px(style_value(&host, sm::StyleProperty::Width).cloned()),
        Some(99.)
    );
}

#[test]
fn generated_box_content_resolves_custom_properties_and_attributes() {
    for (css, expected) in [
        (
            ".glyph{--c:'x'} .glyph::before{content:var(--c)}",
            Some("x"),
        ),
        (
            ".glyph{--c:'x'} .glyph::before{--c:'own';content:var(--c)}",
            Some("own"),
        ),
        (
            "::before{--c:''} .glyph::before{content:var(--c)}",
            Some(""),
        ),
        (".glyph::before{content:var(--missing)}", None),
        (".glyph::before{content:var(--missing,'f')}", Some("f")),
        (".glyph::before{content:attr(class) '!'}", Some("glyph!")),
        (".glyph::before{content:attr(data-none)}", Some("")),
        (".glyph::before{content:none}", None),
        (".glyph::before{color:red}", None),
        (
            ".glyph::before{content:'a'} .panel .glyph::before{content:none}",
            None,
        ),
    ] {
        assert_eq!(
            generated_side(css, true)
                .as_ref()
                .map(generated_box_text)
                .as_deref(),
            expected,
            "{css}"
        );
    }
}

#[test]
fn generated_content_counts_and_quotes_in_tree_order() {
    for (css, expected) in [
        (".glyph::before{content:counter(item)}", "0"),
        (
            ".panel{counter-reset:item 4} .glyph{counter-increment:item} \
              .glyph::before{content:counter(item) '/' counter(item,lower-roman)}",
            "5/v",
        ),
        (
            ".panel{counter-reset:item 1} .glyph{counter-reset:item 2} \
              .glyph::before{counter-increment:item;content:counters(item,'.')}",
            "1.3",
        ),
        (
            ".glyph{counter-increment:item 2;counter-set:item 9} .glyph::before{content:counter(item)}",
            "9",
        ),
        (
            ".glyph{display:contents;counter-increment:item} .glyph::before{content:counter(item)}",
            "0",
        ),
        (
            ".panel{quotes:'<' '>'} .glyph::before{content:open-quote 'x' close-quote close-quote}",
            "<x>",
        ),
        (
            ".glyph{quotes:'<' '>' '(' ')'} .glyph::before{content:no-open-quote open-quote}",
            "(",
        ),
        (".glyph{quotes:none} .glyph::before{content:open-quote}", ""),
    ] {
        assert_eq!(
            generated_side(css, true)
                .as_ref()
                .map(generated_box_text)
                .as_deref(),
            Some(expected),
            "{css}"
        );
    }
    let css = ".glyph{quotes:'<' '>'} .glyph::before{content:open-quote} .glyph::after{content:close-quote;quotes:'[' ']'}";
    assert_eq!(
        generated_side(css, false).as_ref().map(generated_box_text),
        Some("]".to_owned())
    );
}

#[test]
fn generated_boxes_leave_structural_selectors_alone() {
    let css = ".glyph:empty::before{content:'A'} .glyph:not(:empty)::after{content:'B'} \
      .panel::before{content:'P'} .glyph:first-child:last-child{width:7px}";
    let host = generated_icon(css, 390.);
    assert_eq!(
        px(style_value(&host, sm::StyleProperty::Width).cloned()),
        Some(7.)
    );
    let boxes = host.generated_boxes.expect("boxes");
    assert!(boxes.before.is_some());
    assert!(boxes.after.is_none());
}

#[test]
fn unproven_generated_content_is_reported_on_the_host() {
    for css in [
        ".glyph::before{content:counter(item,unknown-style)}",
        ".glyph::before{content:counter(list-item)}",
        // A url() image becomes an image box; a gradient has no natural size.
        ".glyph::before{content:linear-gradient(red,blue)}",
    ] {
        let host = generated_icon(css, 390.);
        assert!(host.generated_boxes.is_none(), "{css}");
        assert!(
            host.unresolved_style
                .iter()
                .any(|style| style.css_property.as_deref() == Some("content")
                    && style.reason.starts_with("::before box is not drawn")),
            "{css}: {:?}",
            host.unresolved_style
        );
    }
}

#[test]
fn attached_generated_boxes_surround_the_children() {
    let css = ".panel::before{content:'1'} .panel::after{content:'2'}";
    let expanded = expand(&generated_source(css), Some(390.)).model;
    let mut root = expanded.components[0].root.clone();
    assert!(root.has_generated_boxes());
    root.attach_generated_boxes();
    assert!(!root.has_generated_boxes());
    let tags: Vec<_> = root
        .children()
        .into_iter()
        .map(|child| match child {
            sm::Node::Element(element) => element.tag.clone(),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(
        tags,
        [sm::GENERATED_BEFORE_TAG, "i", sm::GENERATED_AFTER_TAG]
    );
}

fn expand_stylesheet(css: &str, classes: &[&str]) -> Vec<sm::Element> {
    expand_stylesheet_with_media(css, classes, MediaEnvironment::default())
}

fn expand_stylesheet_with_media(
    css: &str,
    classes: &[&str],
    media: MediaEnvironment,
) -> Vec<sm::Element> {
    let sheet =
        dui_css::StylesheetFile::parse("styles/app.css", css.into()).expect("parse stylesheet");
    let cascade = dui_css::parse_file(&sheet).model;
    let children = classes
        .iter()
        .enumerate()
        .map(|(index, class)| element(&format!("case@{index}"), "div", class, vec![], vec![]))
        .collect();
    let root = element("root@0", "main", "", children, vec![]);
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
    let expanded = expand_with_media(&source, Some(1440.0), false, media);
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root");
    };
    root.children
        .iter()
        .map(|child| match child {
            sm::Node::Element(element) => element.clone(),
            _ => panic!("element"),
        })
        .collect()
}

fn style_of(element: &sm::Element, property: sm::StyleProperty) -> Option<&sm::StyleValue> {
    element
        .style
        .iter()
        .find(|declaration| declaration.property == property)
        .map(|declaration| &declaration.value)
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
fn winners_with_an_existing_or_no_effect_leave_only_inert_evidence() {
    let css = "\
        .legible{text-rendering:optimizeLegibility}\
        .fast{text-rendering:optimizeSpeed}\
        .named{isolation:auto;view-transition-name:Hero}\
        .unnamed{view-transition-name:none}";
    let elements = expand_stylesheet(css, &["legible", "fast", "named", "unnamed"]);
    let inert = |element: &sm::Element| {
        element.unresolved_style.is_empty()
            && element
                .unmodeled_style
                .iter()
                .all(|entry| !entry.affects_paint && !entry.affects_layout)
    };
    assert_eq!(
        elements.iter().map(inert).collect::<Vec<_>>(),
        [true, false, true, true],
        "{elements:#?}"
    );
    let isolation = |element: &sm::Element| {
        style_of(element, sm::StyleProperty::Isolation).map(|value| format!("{value:?}"))
    };
    assert!(isolation(&elements[2]).is_some_and(|value| value.contains("isolate")));
    assert_eq!(isolation(&elements[3]), None);
}

/// CSS Overflow 4 §webkit-line-clamp and §continue: a vertical legacy box with a clamp
/// computes to a block container (`flow-root` / `inline-block`, measured in Chrome 158)
/// and becomes `maxLines` + `blockEllipsis`. Everything the specification or the
/// reference engine leaves undecided stays unresolved with a reason.
#[test]
fn legacy_line_clamp_maps_into_max_lines_only_when_proven() {
    let css = "\
        .clamp{display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:2;overflow:hidden}\
        .inline{display:-webkit-inline-box;-webkit-box-orient:vertical;-webkit-line-clamp:3;overflow:clip}\
        .visible{display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:2}\
        .horizontal{display:-webkit-box;-webkit-box-orient:horizontal;-webkit-line-clamp:2;overflow:hidden}\
        .noorient{display:-webkit-box;-webkit-line-clamp:2;overflow:hidden}\
        .none{display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:none;overflow:hidden}\
        .standard{line-clamp:2;overflow:hidden}";
    let elements = expand_stylesheet(
        css,
        &[
            "clamp",
            "inline",
            "visible",
            "horizontal",
            "noorient",
            "none",
            "standard",
        ],
    );
    let keyword = |value: Option<&sm::StyleValue>| match value {
        Some(sm::StyleValue::Keyword { value }) => Some(value.clone()),
        _ => None,
    };
    let unresolved = |value: Option<&sm::StyleValue>| match value {
        Some(sm::StyleValue::Unresolved { reason, .. }) => Some(reason.clone()),
        _ => None,
    };
    use sm::StyleProperty as P;

    for (element, display, lines) in [
        (&elements[0], "block", 2.0),
        (&elements[1], "inline-block", 3.0),
    ] {
        assert_eq!(
            keyword(style_of(element, P::Display)).as_deref(),
            Some(display),
            "{element:#?}"
        );
        assert_eq!(
            number(style_of(element, P::MaxLines)),
            Some(lines),
            "{element:#?}"
        );
        assert_eq!(
            keyword(style_of(element, P::BlockEllipsis)).as_deref(),
            Some("ellipsis")
        );
        let max_lines = element
            .style
            .iter()
            .find(|d| d.property == P::MaxLines)
            .expect("maxLines");
        assert!(
            max_lines.from.text.contains("-webkit-line-clamp"),
            "{max_lines:#?}"
        );
        assert!(
            element
                .unmodeled_style
                .iter()
                .all(|entry| !entry.css_property.starts_with("-webkit-box")
                    && entry.css_property != "-webkit-line-clamp")
                && element.unresolved_style.is_empty(),
            "{element:#?}"
        );
    }

    // Chrome 158 paints lines past the clamp point when overflow is visible.
    let visible = &elements[2];
    assert_eq!(
        keyword(style_of(visible, P::Display)).as_deref(),
        Some("block")
    );
    assert!(
        unresolved(style_of(visible, P::MaxLines))
            .is_some_and(|reason| reason.contains("block-axis overflow is hidden or clip")),
        "{visible:#?}"
    );

    // Horizontal, undecided orientation and `none` keep the legacy box unresolved.
    for element in &elements[3..6] {
        assert!(
            unresolved(style_of(element, P::Display)).is_some(),
            "{element:#?}"
        );
        assert!(style_of(element, P::MaxLines).is_none(), "{element:#?}");
        assert!(
            element
                .unmodeled_style
                .iter()
                .any(|entry| entry.css_property == "-webkit-line-clamp"),
            "{element:#?}"
        );
    }

    // The Chromium 158 baseline has no standard `line-clamp`; Chrome drops it at parse
    // time (a 4-line box stays 80px tall), and so does expansion.
    let standard = &elements[6];
    assert!(style_of(standard, P::MaxLines).is_none(), "{standard:#?}");
    assert!(
        standard
            .unmodeled_style
            .iter()
            .all(|entry| entry.css_property != "line-clamp"),
        "{standard:#?}"
    );
}

fn parsed_rule_with_layer(
    id: &str,
    order: u32,
    class_name: &str,
    css_property: &str,
    raw: &str,
    layer: Option<&str>,
) -> Value {
    let mut rule = parsed_class_css_rule(id, order, class_name, css_property, raw);
    if let Some(layer) = layer {
        rule["layer"] = json!(layer);
    }
    rule
}

fn css_wide_keyword_case(
    keyword: &str,
    keyword_css_property: &str,
    lower_css_property: &str,
    lower_raw: &str,
    parent_css_property: &str,
    parent_raw: &str,
    layered_keyword: bool,
) -> sm::Element {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let parent = element("parent@0", "div", "parent", vec![target_node], vec![]);
    let root = element("root@0", "section", "shell", vec![parent], vec![]);
    let rules = vec![
        parsed_class_css_rule("r1-parent", 1, "parent", parent_css_property, parent_raw),
        parsed_rule_with_layer(
            "r2-lower",
            2,
            "card",
            lower_css_property,
            lower_raw,
            Some("base"),
        ),
        parsed_rule_with_layer(
            "r3-keyword",
            3,
            "card",
            keyword_css_property,
            keyword,
            layered_keyword.then_some("reset"),
        ),
    ];
    let layers = vec![
        json!({"name":"base","order":0}),
        json!({"name":"reset","order":1}),
    ];
    let mut source = model(root, rules, layers);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    nested_target(&expanded.model, &[0, 0])
}

#[test]
fn css_wide_keywords_follow_spec_defaults_on_inherited_and_non_inherited_longhands() {
    for layered in [false, true] {
        for (keyword, expected) in [
            ("initial", "visible"),
            ("inherit", "hidden"),
            ("unset", "hidden"),
            ("revert", "hidden"),
            ("revert-layer", "visible"),
        ] {
            let target = css_wide_keyword_case(
                keyword,
                "visibility",
                "visibility",
                "visible",
                "visibility",
                "hidden",
                layered,
            );
            assert_keyword(&target, sm::StyleProperty::Visibility, expected);
        }
        for keyword in ["initial", "inherit", "unset", "revert", "revert-layer"] {
            let target =
                css_wide_keyword_case(keyword, "width", "width", "20px", "width", "40px", layered);
            if keyword == "inherit" {
                assert!(
                    matches!(
                        style_value(&target, sm::StyleProperty::Width),
                        Some(sm::StyleValue::Length { value, .. }) if *value == 40.0
                    ),
                    "width:inherit must copy the proven parent value with layered={layered}: {target:#?}"
                );
            } else if keyword == "revert-layer" {
                assert!(
                    matches!(
                        style_value(&target, sm::StyleProperty::Width),
                        Some(sm::StyleValue::Length { value, .. }) if *value == 20.0
                    ),
                    "width:revert-layer must use the lower layer with layered={layered}: {target:#?}"
                );
            } else {
                assert_keyword(&target, sm::StyleProperty::Width, "auto");
            }
        }
    }
}

#[test]
fn css_wide_keywords_follow_spec_defaults_on_inherited_and_non_inherited_shorthands() {
    for layered in [false, true] {
        for keyword in ["initial", "inherit", "unset", "revert", "revert-layer"] {
            let target = css_wide_keyword_case(
                keyword,
                "font",
                "font-weight",
                "700",
                "font-weight",
                "600",
                layered,
            );
            let expected = match keyword {
                "inherit" | "unset" | "revert" => 600.0,
                "revert-layer" => 700.0,
                _ => 400.0,
            };
            assert!(
                matches!(
                    style_value(&target, sm::StyleProperty::FontWeight),
                    Some(sm::StyleValue::Number { value }) if *value == expected
                ),
                "font:{keyword} must resolve font-weight to {expected} with layered={layered}: {target:#?}"
            );
        }
        for (keyword, expected) in [
            ("initial", "#00000000"),
            ("inherit", "#ff0000"),
            ("unset", "#00000000"),
            ("revert", "#00000000"),
            ("revert-layer", "#0000ff"),
        ] {
            let target = css_wide_keyword_case(
                keyword,
                "background",
                "background-color",
                "blue",
                "background-color",
                "red",
                layered,
            );
            assert!(
                matches!(
                    style_value(&target, sm::StyleProperty::Background),
                    Some(sm::StyleValue::Color { value, .. }) if value == expected
                ),
                "background:{keyword} must resolve background-color to {expected} with layered={layered}: {target:#?}"
            );
        }
    }
}

fn composite_background_keyword_case(keyword: &str, layered_keyword: bool) -> sm::Element {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let parent = element("parent@0", "div", "parent", vec![target_node], vec![]);
    let root = element("root@0", "section", "shell", vec![parent], vec![]);
    let radial = "radial-gradient(#ff0000ff 1px, #00000000 1px)";
    let linear = "linear-gradient(#0000ffff 1px, #00000000 1px)";
    let rules = vec![
        parsed_class_css_rule("r01-parent-image", 1, "parent", "background-image", radial),
        parsed_class_css_rule(
            "r02-parent-clip",
            2,
            "parent",
            "background-clip",
            "padding-box",
        ),
        parsed_rule_with_layer(
            "r03-lower-image",
            3,
            "card",
            "background-image",
            linear,
            Some("base"),
        ),
        parsed_rule_with_layer(
            "r04-lower-clip",
            4,
            "card",
            "background-clip",
            "content-box",
            Some("base"),
        ),
        parsed_rule_with_layer(
            "r05-keyword",
            5,
            "card",
            "background",
            keyword,
            layered_keyword.then_some("reset"),
        ),
    ];
    let layers = vec![
        json!({"name":"base","order":0}),
        json!({"name":"reset","order":1}),
    ];
    let mut source = model(root, rules, layers);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    nested_target(&expanded.model, &[0, 0])
}

#[test]
fn css_wide_keywords_on_background_shorthand_resolve_composite_fill_and_clip() {
    for layered in [false, true] {
        for keyword in ["initial", "inherit", "unset", "revert", "revert-layer"] {
            let target = composite_background_keyword_case(keyword, layered);
            let layers = style_value(&target, sm::StyleProperty::FillLayers);
            match keyword {
                "inherit" => {
                    assert!(
                        matches!(
                            layers,
                            Some(sm::StyleValue::FillLayers { layers })
                                if matches!(layers.as_slice(), [sm::FillLayer { paint: sm::FillPaint::RadialGradient { .. }, .. }])
                        ),
                        "background:inherit must copy the parent composite fill with layered={layered}: {target:#?}"
                    );
                    assert_keyword(&target, sm::StyleProperty::BackgroundClip, "padding-box");
                    assert!(
                        style_value(&target, sm::StyleProperty::TileWidth).is_none(),
                        "inherited auto background-size has no scalar tile width: {target:#?}"
                    );
                }
                "revert-layer" => {
                    assert!(
                        matches!(
                            layers,
                            Some(sm::StyleValue::FillLayers { layers })
                                if matches!(layers.as_slice(), [sm::FillLayer { paint: sm::FillPaint::LinearGradient { .. }, .. }])
                        ),
                        "background:revert-layer must use the lower-layer composite fill with layered={layered}: {target:#?}"
                    );
                    assert_keyword(&target, sm::StyleProperty::BackgroundClip, "content-box");
                }
                _ => {
                    assert!(
                        matches!(
                            layers,
                            Some(sm::StyleValue::FillLayers { layers }) if layers.is_empty()
                        ),
                        "background:{keyword} must use the initial empty fill list with layered={layered}: {target:#?}"
                    );
                    assert_keyword(&target, sm::StyleProperty::BackgroundClip, "border-box");
                }
            }
        }
    }
}

fn border_width_keyword_case(keyword: &str, layered_keyword: bool) -> sm::Element {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let parent = element("parent@0", "div", "parent", vec![target_node], vec![]);
    let root = element("root@0", "section", "shell", vec![parent], vec![]);
    let rules = vec![
        parsed_class_css_rule("r01-parent-style", 1, "parent", "border-style", "solid"),
        parsed_class_css_rule("r02-parent-width", 2, "parent", "border-width", "4px"),
        parsed_class_css_rule("r03-card-style", 3, "card", "border-style", "solid"),
        parsed_rule_with_layer(
            "r04-lower-width",
            4,
            "card",
            "border-width",
            "2px",
            Some("base"),
        ),
        parsed_rule_with_layer(
            "r05-keyword",
            5,
            "card",
            "border-width",
            keyword,
            layered_keyword.then_some("reset"),
        ),
    ];
    let layers = vec![
        json!({"name":"base","order":0}),
        json!({"name":"reset","order":1}),
    ];
    let mut source = model(root, rules, layers);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    nested_target(&expanded.model, &[0, 0])
}

#[test]
fn css_wide_keywords_on_border_width_resolve_the_uniform_border_composite() {
    for layered in [false, true] {
        for (keyword, expected) in [
            ("initial", 3.0),
            ("inherit", 4.0),
            ("unset", 3.0),
            ("revert", 3.0),
            ("revert-layer", 2.0),
        ] {
            let target = border_width_keyword_case(keyword, layered);
            for property in [
                sm::StyleProperty::BorderWidth,
                sm::StyleProperty::BorderTopWidth,
                sm::StyleProperty::BorderRightWidth,
                sm::StyleProperty::BorderBottomWidth,
                sm::StyleProperty::BorderLeftWidth,
            ] {
                assert_border_width_px(&target, property, expected);
            }
        }
    }
}

#[test]
fn important_revert_layer_removes_intervening_unlayered_author_rules() {
    let ast = json!({"compounds":[class(&["card"])]});
    let width_value = |width: f64| {
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":width,"unit":"px"}})]
    };
    let component = rule(
        "r1-component",
        ".card",
        ast.clone(),
        ([0, 1, 0], Some("components"), 1, false),
        "width",
        width_value(20.0),
        json!(null),
    );
    let unlayered = rule(
        "r2-unlayered",
        ".card",
        ast.clone(),
        ([0, 1, 0], None, 2, false),
        "width",
        width_value(40.0),
        json!(null),
    );
    let rollback = rule(
        "r3-rollback",
        ".card",
        ast,
        ([0, 1, 0], Some("utilities"), 3, true),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"keyword","value":"revert-layer"}})],
        json!(null),
    );
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        vec![component, unlayered, rollback],
        vec![
            json!({"name":"components","order":0}),
            json!({"name":"utilities","order":1}),
        ],
    );
    close_static_document(&mut source);
    let target = target(&expand(&source, Some(800.0)).model);
    assert!(
        matches!(
            style_value(&target, sm::StyleProperty::Width),
            Some(sm::StyleValue::Length { value, .. }) if *value == 20.0
        ),
        "important revert-layer must remove the utilities layer and intervening unlayered rules: {target:#?}"
    );
}

#[test]
fn css_wide_initial_on_grid_placement_shorthand_resolves_auto_lines() {
    let target = grid_target("grid-column", "initial");
    for property in [
        sm::StyleProperty::GridColumnStart,
        sm::StyleProperty::GridColumnEnd,
    ] {
        assert!(
            keyword_auto(grid_style_value(&target, property)),
            "grid-column: initial must resolve {property:?} to auto: {target:#?}"
        );
    }
    assert!(
        grid_style_value(&target, sm::StyleProperty::GridColumnSpan).is_none(),
        "auto grid placement has no span projection: {target:#?}"
    );
}

#[test]
fn css_wide_initial_on_background_shorthand_resolves_every_model_longhand() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        vec![parsed_css_rule("r-background", 1, "background", "initial")],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(
            style_value(&target, sm::StyleProperty::Background),
            Some(sm::StyleValue::Color { value, .. }) if value == "#00000000"
        ),
        "background-color initial must be transparent: {target:#?}"
    );
    assert!(
        matches!(
            style_value(&target, sm::StyleProperty::FillLayers),
            Some(sm::StyleValue::FillLayers { layers }) if layers.is_empty()
        ),
        "background-image initial must be an empty fill list: {target:#?}"
    );
    assert_keyword(&target, sm::StyleProperty::BackgroundClip, "border-box");
    for property in [sm::StyleProperty::DotColor, sm::StyleProperty::DotRadius] {
        assert!(
            style_value(&target, property).is_none(),
            "{property:?} must be absent for an empty initial fill list: {target:#?}"
        );
    }
}

#[test]
fn css_wide_initial_on_a_longhand_and_transform_origin_use_spec_values() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        vec![
            parsed_css_rule("r-background-color", 1, "background-color", "initial"),
            parsed_css_rule("r-transform-origin", 2, "transform-origin", "initial"),
        ],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(
            style_value(&target, sm::StyleProperty::Background),
            Some(sm::StyleValue::Color { value, .. }) if value == "#00000000"
        ),
        "background-color: initial must be transparent: {target:#?}"
    );
    for property in [
        sm::StyleProperty::TransformOriginX,
        sm::StyleProperty::TransformOriginY,
    ] {
        assert!(
            matches!(
                style_value(&target, property),
                Some(sm::StyleValue::Length {
                    value: 50.0,
                    unit: sm::LengthUnit::Percent,
                })
            ),
            "{property:?} must be the spec initial 50%: {target:#?}"
        );
    }
}

#[test]
fn revert_rolls_back_to_user_agent_then_default_and_revert_layer_to_lower_layer() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut display_source = model(
        root.clone(),
        vec![parsed_css_rule("r-display", 1, "display", "revert")],
        vec![],
    );
    close_static_document(&mut display_source);
    let display_target = target(&expand(&display_source, Some(800.0)).model);
    assert_keyword(&display_target, sm::StyleProperty::Display, "block");

    let mut sizing_source = model(
        root,
        vec![parsed_css_rule("r-box-sizing", 1, "box-sizing", "revert")],
        vec![],
    );
    close_static_document(&mut sizing_source);
    let sizing_target = target(&expand(&sizing_source, Some(800.0)).model);
    assert_keyword(&sizing_target, sm::StyleProperty::BoxSizing, "content-box");

    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let ast = json!({"compounds":[class(&["card"])]});
    let width_value = |width: f64| {
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":width,"unit":"px"}})]
    };
    let mut rollback = parsed_css_rule("r-rollback", 2, "width", "revert-layer");
    rollback["layer"] = json!("reset");
    let base = rule(
        "r-base",
        ".card",
        ast,
        ([0, 1, 0], Some("base"), 1, false),
        "width",
        width_value(20.0),
        json!(null),
    );
    let mut layer_source = model(
        root,
        vec![base, rollback],
        vec![
            json!({"name":"base","order":0}),
            json!({"name":"reset","order":1}),
        ],
    );
    close_static_document(&mut layer_source);
    let layer_target = target(&expand(&layer_source, Some(800.0)).model);
    assert!(
        matches!(
            style_value(&layer_target, sm::StyleProperty::Width),
            Some(sm::StyleValue::Length { value, .. }) if *value == 20.0
        ),
        "revert-layer must roll back to the lower base layer: {layer_target:#?}"
    );
}

fn masked_entry(css_property: &str, raw: &str, model_property: &str) -> Value {
    let from = sm::StyleSource {
        syntax: sm::StyleSyntax::Stylesheet,
        text: format!("{css_property}:{raw};"),
        location: serde_json::from_value(location()).expect("location"),
    };
    let declaration = dui_css::expand_declaration(css_property, raw, false, from.clone());
    let longhand = declaration.longhands.first().expect("longhand").clone();
    json!({
        "property": model_property,
        "value": serde_json::to_value(&longhand.value).expect("value json"),
        "from": {"syntax":"stylesheet","text":from.text,"location":location()},
    })
}

#[test]
fn masked_css_wide_keyword_entries_reenter_the_cascade_decision() {
    // Property-specific extraction masks `initial` on flex longhands into unresolved text
    // ("Unsupported flex layout value"). The element-attached entry must still re-enter the
    // cascade decision and resolve the keyword against spec initial values before mapping.
    let style = vec![
        masked_entry("flex-wrap", "initial", "wrap"),
        masked_entry("flex-direction", "initial", "direction"),
    ];
    let target_node = element("target@0", "div", "card", vec![], style);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let rules = vec![
        parsed_css_rule("r-direction", 1, "flex-direction", "initial"),
        parsed_css_rule("r-wrap", 2, "flex-wrap", "initial"),
    ];
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert_keyword(&target, sm::StyleProperty::Wrap, "nowrap");
    assert_keyword(&target, sm::StyleProperty::Direction, "row");
}

#[test]
fn pass_through_css_wide_keyword_entries_resolve_before_mapping() {
    // Some properties pass a css-wide keyword through extraction as a concrete keyword.
    // That element-attached evidence must resolve before mapping rather than leaking the
    // keyword into the model; `font-family: initial` is user-agent-dependent, so it stays
    // unresolved with the precise dependency reason.
    let style = vec![masked_entry("font-family", "initial", "fontFamily")];
    let target_node = element("target@0", "div", "card", vec![], style);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let rules = vec![parsed_css_rule("r-font", 1, "font-family", "initial")];
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    match style_value(&target, sm::StyleProperty::FontFamily) {
        Some(sm::StyleValue::Keyword { value }) if value == "initial" => {
            panic!("font-family initial must never leak into the model: {target:#?}")
        }
        Some(sm::StyleValue::Unresolved { reason, .. }) => {
            assert!(
                reason.contains("user-agent"),
                "font-family initial stays unresolved with the user-agent dependency reason: {reason}"
            );
        }
        other => panic!("unexpected font-family outcome: {other:?}"),
    }
}

fn marker_source(root: Value, css: &str) -> sm::SourceModel {
    let sheet = dui_css::StylesheetFile::parse("styles/app.css", css.into()).expect("parse css");
    let mut source = model_components(
        vec![json!({"id":"root","name":"root","location":location(),"root":root})],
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
    source.built_css_cascade = Some(dui_css::parse_file(&sheet).model);
    close_static_document(&mut source);
    source
}

fn marker_collect_li(node: &sm::Node, out: &mut Vec<sm::ListMarker>) {
    if let sm::Node::Element(element) = node {
        if element.tag == "li"
            && let Some(marker) = &element.marker
        {
            out.push(marker.as_ref().clone());
        }
        for child in &element.children {
            marker_collect_li(child, out);
        }
    }
}

fn expanded_li_markers(source: &sm::SourceModel) -> Vec<sm::ListMarker> {
    let expanded = expand(source, Some(800.0));
    let mut out = Vec::new();
    marker_collect_li(&expanded.model.components[0].root, &mut out);
    out
}

#[test]
fn list_markers_resolve_html_counters_and_predefined_styles() {
    let first = element_with_props("first@0", "li", json!({}), vec![]);
    let second = element_with_props("second@0", "li", json!({}), vec![]);
    let ordered = element_with_props(
        "ordered@0",
        "ol",
        json!({"start":{"kind":"literal","value":"4"}}),
        vec![first, second],
    );
    let bullet = element_with_props("bullet@0", "li", json!({}), vec![]);
    let unordered = element_with_props("unordered@0", "ul", json!({}), vec![bullet]);
    let root = element("root@0", "main", "root", vec![ordered, unordered], vec![]);
    let source = marker_source(root, ".root { font-family: Arial; }");

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 3, "{markers:#?}");
    let first = markers[0].clone();
    assert_eq!(first.position, sm::ListMarkerPosition::Outside);
    assert_eq!(
        first.content,
        sm::ListMarkerContent::Text {
            text: "4. ".into(),
            counter_style: Some("decimal".into()),
        }
    );
    assert!(
        matches!(first.font, sm::ListMarkerFont::Resolved(_)),
        "plain HTML list markers need a resolved font: {first:#?}"
    );
    let serialized = serde_json::to_value(&first).expect("serialize marker");
    assert!(serialized["content"].get("counterStyle").is_some());
    assert!(serialized["content"].get("counter_style").is_none());
    assert!(serialized["font"].get("letterSpacing").is_some());
    assert!(serialized["font"].get("letter_spacing").is_none());

    let second = markers[1].clone();
    assert_eq!(
        second.content,
        sm::ListMarkerContent::Text {
            text: "5. ".into(),
            counter_style: Some("decimal".into()),
        }
    );
    let bullet = markers[2].clone();
    assert_eq!(
        bullet.content,
        sm::ListMarkerContent::Text {
            text: "\u{2022} ".into(),
            counter_style: Some("disc".into()),
        }
    );
}

#[test]
fn string_list_style_type_is_the_exact_marker_text() {
    let item = element("item@0", "li", "string", vec![], vec![]);
    let list = element_with_props("list@0", "ul", json!({}), vec![item]);
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .string { list-style-type: \"Note: \"; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 1, "{markers:#?}");
    assert_eq!(
        markers[0].content,
        sm::ListMarkerContent::Text {
            text: "Note: ".into(),
            counter_style: None,
        }
    );
}

#[test]
fn predefined_counter_style_names_lowercase_on_parse() {
    let item = element("item@0", "li", "mixed", vec![], vec![]);
    let list = element_with_props("list@0", "ol", json!({}), vec![item]);
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .mixed { list-style-type: LoWeR-AlPhA; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 1, "{markers:#?}");
    assert_eq!(
        markers[0].content,
        sm::ListMarkerContent::Text {
            text: "a. ".into(),
            counter_style: Some("lower-alpha".into()),
        }
    );
}

#[test]
fn list_markers_follow_type_none_alpha_and_marker_content_font_rules() {
    let none = element("none@0", "li", "plain", vec![], vec![]);
    let alpha_a = element("alpha-a@0", "li", "alpha", vec![], vec![]);
    let alpha_b = element("alpha-b@0", "li", "alpha", vec![], vec![]);
    let custom = element("custom@0", "li", "custom", vec![], vec![]);
    let sized = element("sized@0", "li", "sized", vec![], vec![]);
    let list = element_with_props(
        "list@0",
        "ol",
        json!({}),
        vec![none, alpha_a, alpha_b, custom, sized],
    );
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .plain { list-style-type: none; }\n\
         .alpha { list-style-type: lower-alpha; }\n\
         .custom::marker { content: \"*\"; }\n\
         .sized::marker { font-size: 24px; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 5, "{markers:#?}");
    assert_eq!(markers[0].content, sm::ListMarkerContent::None);
    assert_eq!(
        markers[1].content,
        sm::ListMarkerContent::Text {
            text: "b. ".into(),
            counter_style: Some("lower-alpha".into()),
        }
    );
    assert_eq!(
        markers[2].content,
        sm::ListMarkerContent::Text {
            text: "c. ".into(),
            counter_style: Some("lower-alpha".into()),
        }
    );
    assert_eq!(
        markers[3].content,
        sm::ListMarkerContent::Text {
            text: "*".into(),
            counter_style: None,
        }
    );
    let sized = markers[4].clone();
    let sm::ListMarkerFont::Resolved(font) = &sized.font else {
        panic!("::marker font-size must resolve: {sized:#?}");
    };
    let size = &font.size;
    assert_eq!(
        size,
        &sm::StyleValue::Length {
            value: 24.0,
            unit: sm::LengthUnit::Px
        }
    );
}

#[test]
fn marker_content_url_becomes_a_content_image_and_list_style_image_does_not() {
    let content = element("content@0", "li", "content", vec![], vec![]);
    let styled = element("styled@0", "li", "styled", vec![], vec![]);
    let gradient = element("gradient@0", "li", "gradient", vec![], vec![]);
    // A string with a multi-byte character at byte 4 followed by a counter (Chrome draws
    // "😀 1") is not a url() and must not stop the cascade.
    let emoji = element("emoji@0", "li", "emoji", vec![], vec![]);
    let list = element_with_props(
        "list@0",
        "ul",
        json!({}),
        vec![content, styled, gradient, emoji],
    );
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .content::marker { content: url(images/dot.png); }\n\
         .styled { list-style-image: url(images/dot.png); }\n\
         .gradient::marker { content: linear-gradient(red, blue); }\n\
         .emoji::marker { content: \"😀 \" counter(list-item); }",
    );
    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 4, "{markers:#?}");
    assert!(
        !matches!(markers[3].content, sm::ListMarkerContent::Image { .. }),
        "{markers:#?}"
    );
    let image_of = |content: &sm::ListMarkerContent| match content {
        sm::ListMarkerContent::Image {
            image,
            from_content,
        } => match image.as_ref() {
            sm::StyleValue::Image {
                paint: sm::FillPaint::Image { reference },
                ..
            } => Some((format!("{reference:?}"), *from_content)),
            _ => None,
        },
        _ => None,
    };
    let content = image_of(&markers[0].content);
    assert!(
        content
            .as_ref()
            .is_some_and(|(reference, from)| reference.contains("images/dot.png") && *from),
        "{markers:#?}"
    );
    let styled = image_of(&markers[1].content);
    assert!(
        styled.as_ref().is_some_and(|(_, from)| !*from),
        "{markers:#?}"
    );
    assert!(
        matches!(markers[2].content, sm::ListMarkerContent::Unresolved { .. }),
        "{markers:#?}"
    );
}

#[test]
fn spec_allowed_but_unmodeled_marker_properties_keep_the_font_unresolved() {
    let animated = element("animated@0", "li", "animated", vec![], vec![]);
    let combined = element("combined@0", "li", "combined", vec![], vec![]);
    let synthesis = element("synthesis@0", "li", "synthesis", vec![], vec![]);
    let shorthand = element("shorthand@0", "li", "shorthand", vec![], vec![]);
    let list = element_with_props(
        "list@0",
        "ol",
        json!({}),
        vec![animated, combined, synthesis, shorthand],
    );
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         @keyframes marker-pulse { to { font-size: 24px; } }\n\
         .animated::marker { animation: marker-pulse 1s; }\n\
         .combined::marker { text-combine-upright: all; }\n\
         .synthesis::marker { font-synthesis: none; }\n\
         .shorthand::marker { font: 20px Arial; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 4, "{markers:#?}");
    for (index, property) in [
        "animation",
        "text-combine-upright",
        "font-synthesis",
        "font",
    ]
    .into_iter()
    .enumerate()
    {
        let sm::ListMarkerFont::Unresolved { reason } = &markers[index].font else {
            panic!("::marker {property} must not be silently dropped: {markers:#?}");
        };
        assert!(
            reason.contains(property),
            "item {index} reason must name {property}: {reason}"
        );
    }
}

#[test]
fn marker_color_css_wide_keywords_do_not_invent_paint() {
    let initial = element("initial@0", "li", "initial", vec![], vec![]);
    let inherit = element("inherit@0", "li", "inherit", vec![], vec![]);
    let list = element_with_props("list@0", "ol", json!({}), vec![initial, inherit]);
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .initial::marker { color: initial; }\n\
         .inherit::marker { color: inherit; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 2, "{markers:#?}");
    assert!(
        matches!(
            &markers[0].color,
            Some(sm::StyleValue::Unresolved { reason, .. })
                if reason.contains("::marker color initial is not proven")
        ),
        "initial marker color must stay unresolved: {markers:#?}"
    );
    assert_eq!(
        markers[1].color, None,
        "inherited marker color stays implicit on the originating element: {markers:#?}"
    );
}

#[test]
fn reversed_lists_and_li_values_drive_list_item_counters() {
    let first = element_with_props("first@0", "li", json!({}), vec![]);
    let second = element_with_props("second@0", "li", json!({}), vec![]);
    let valued = element_with_props(
        "valued@0",
        "li",
        json!({"value":{"kind":"literal","value":"2"}}),
        vec![],
    );
    let after = element_with_props("after@0", "li", json!({}), vec![]);
    let ordered = element_with_props(
        "ordered@0",
        "ol",
        json!({
            "reversed":{"kind":"literal","value":true},
            "start":{"kind":"literal","value":"5"},
        }),
        vec![first, second, valued, after],
    );
    let root = element_with_props("root@0", "main", json!({}), vec![ordered]);
    let source = marker_source(root, ".unused { color: red; }");
    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 4, "{markers:#?}");
    for (index, text) in ["5. ", "4. ", "2. ", "1. "].into_iter().enumerate() {
        assert_eq!(
            markers[index].content,
            sm::ListMarkerContent::Text {
                text: text.into(),
                counter_style: Some("decimal".into()),
            },
            "item {index}"
        );
    }
}

#[test]
fn nested_list_item_counters_keep_outer_and_inner_scopes() {
    let first = element("first@0", "li", "item", vec![], vec![]);
    let nested_first = element("nested-first@0", "li", "item", vec![], vec![]);
    let nested_second = element("nested-second@0", "li", "item", vec![], vec![]);
    let nested = element_with_props(
        "nested@0",
        "ol",
        json!({}),
        vec![nested_first, nested_second],
    );
    let second = element("second@0", "li", "item", vec![nested], vec![]);
    let third = element("third@0", "li", "item", vec![], vec![]);
    let outer = element_with_props("outer@0", "ol", json!({}), vec![first, second, third]);
    let root = element("root@0", "main", "root", vec![outer], vec![]);
    let source = marker_source(root, ".root { font-family: Arial; }");

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 5, "{markers:#?}");
    for (index, text) in ["1. ", "2. ", "1. ", "2. ", "3. "].into_iter().enumerate() {
        assert_eq!(
            markers[index].content,
            sm::ListMarkerContent::Text {
                text: text.into(),
                counter_style: Some("decimal".into()),
            },
            "item {index}"
        );
    }
}

#[test]
fn reversed_list_item_count_skips_display_none_subtrees() {
    let first = element("first@0", "li", "visible", vec![], vec![]);
    let hidden_item = element("hidden-item@0", "li", "hidden-item", vec![], vec![]);
    let hidden = element("hidden@0", "div", "hidden", vec![hidden_item], vec![]);
    let second = element("second@0", "li", "visible", vec![], vec![]);
    let ordered = element_with_props(
        "ordered@0",
        "ol",
        json!({"reversed":{"kind":"literal","value":true}}),
        vec![first, hidden, second],
    );
    let root = element("root@0", "main", "root", vec![ordered], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .hidden { display: none; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 2, "{markers:#?}");
    for (index, text) in ["2. ", "1. "].into_iter().enumerate() {
        assert_eq!(
            markers[index].content,
            sm::ListMarkerContent::Text {
                text: text.into(),
                counter_style: Some("decimal".into()),
            },
            "item {index}"
        );
    }
}

#[test]
fn list_item_counter_reset_on_a_list_item_does_not_replace_the_ancestor_counter() {
    let first = element("first@0", "li", "item", vec![], vec![]);
    let reset = element("reset@0", "li", "item reset", vec![], vec![]);
    let third = element("third@0", "li", "item", vec![], vec![]);
    let list = element_with_props("list@0", "ol", json!({}), vec![first, reset, third]);
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .reset { counter-reset: list-item 5; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 3, "{markers:#?}");
    for (index, text) in ["1. ", "6. ", "2. "].into_iter().enumerate() {
        assert_eq!(
            markers[index].content,
            sm::ListMarkerContent::Text {
                text: text.into(),
                counter_style: Some("decimal".into()),
            },
            "item {index}"
        );
    }
}

#[test]
fn list_item_counter_reset_replaces_counters_from_any_previous_sibling() {
    let first = element("first@0", "li", "item", vec![], vec![]);
    let reset_a = element("reset-a@0", "li", "item reset-a", vec![], vec![]);
    let middle = element("middle@0", "li", "item", vec![], vec![]);
    let reset_b = element("reset-b@0", "li", "item reset-b", vec![], vec![]);
    let last = element("last@0", "li", "item", vec![], vec![]);
    let group = element(
        "group@0",
        "div",
        "group",
        vec![first, reset_a, middle, reset_b, last],
        vec![],
    );
    let root = element("root@0", "main", "root", vec![group], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .item { list-style-type: decimal; }\n\
         .reset-a { counter-reset: list-item 5; }\n\
         .reset-b { counter-reset: list-item 10; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 5, "{markers:#?}");
    for (index, text) in ["1. ", "6. ", "7. ", "11. ", "12. "]
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            markers[index].content,
            sm::ListMarkerContent::Text {
                text: text.into(),
                counter_style: Some("decimal".into()),
            },
            "item {index}"
        );
    }
}

#[test]
fn symbolic_marker_text_does_not_depend_on_the_numeric_counter() {
    let item = element("item@0", "li", "bullet", vec![], vec![]);
    let list = element_with_props(
        "list@0",
        "ol",
        json!({"start":{"kind":"literal","value":"not-an-integer"}}),
        vec![item],
    );
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .bullet { list-style-type: disc; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 1, "{markers:#?}");
    assert_eq!(
        markers[0].content,
        sm::ListMarkerContent::Text {
            text: "\u{2022} ".into(),
            counter_style: Some("disc".into()),
        }
    );
}

#[test]
fn explicit_counter_increment_and_set_drive_list_item_counters() {
    let step_items: Vec<_> = (0..3)
        .map(|index| element(&format!("step{index}@0"), "li", "step", vec![], vec![]))
        .collect();
    let set_items: Vec<_> = (0..3)
        .map(|index| {
            element(
                &format!("set{index}@0"),
                "li",
                if index == 1 { "set-value" } else { "plain-set" },
                vec![],
                vec![],
            )
        })
        .collect();
    let step_list = element_with_props("step-list@0", "ol", json!({}), step_items);
    let set_list = element_with_props("set-list@0", "ol", json!({}), set_items);
    let root = element("root@0", "main", "root", vec![step_list, set_list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .step { counter-increment: list-item 2; }\n\
         .set-value { counter-set: list-item 10; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 6, "{markers:#?}");
    for (index, text) in ["2. ", "4. ", "6. ", "1. ", "10. ", "11. "]
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            markers[index].content,
            sm::ListMarkerContent::Text {
                text: text.into(),
                counter_style: Some("decimal".into()),
            },
            "item {index}"
        );
    }
}

#[test]
fn display_none_descendants_do_not_drive_list_item_counters() {
    let first = element("first@0", "li", "visible", vec![], vec![]);
    let hidden_item = element("hidden-item@0", "div", "hidden-item", vec![], vec![]);
    let hidden = element("hidden@0", "li", "hidden", vec![hidden_item], vec![]);
    let second = element("second@0", "li", "visible", vec![], vec![]);
    let list = element_with_props("list@0", "ol", json!({}), vec![first, hidden, second]);
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .hidden { display: none; }\n\
         .hidden-item { display: list-item; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 2, "{markers:#?}");
    assert_eq!(
        markers[1].content,
        sm::ListMarkerContent::Text {
            text: "2. ".into(),
            counter_style: Some("decimal".into()),
        }
    );
}

#[test]
fn display_contents_descendants_still_drive_list_item_counters() {
    let first = element("first@0", "li", "visible", vec![], vec![]);
    let contents_item = element("contents-item@0", "div", "contents-item", vec![], vec![]);
    let contents = element("contents@0", "li", "contents", vec![contents_item], vec![]);
    let second = element("second@0", "li", "visible", vec![], vec![]);
    let list = element_with_props("list@0", "ol", json!({}), vec![first, contents, second]);
    let root = element("root@0", "main", "root", vec![list], vec![]);
    let source = marker_source(
        root,
        ".root { font-family: Arial; }\n\
         .contents { display: contents; }\n\
         .contents-item { display: list-item; }",
    );

    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), 2, "{markers:#?}");
    assert_eq!(
        markers[1].content,
        sm::ListMarkerContent::Text {
            text: "3. ".into(),
            counter_style: Some("decimal".into()),
        }
    );
}

#[test]
fn predefined_counter_styles_follow_counter_styles_3_ranges_suffixes_and_fallbacks() {
    let cases: [(&str, i64, &str); 48] = [
        ("decimal-leading-zero", -5, "-5. "),
        ("decimal-leading-zero", 5, "05. "),
        ("decimal-leading-zero", 105, "105. "),
        ("lower-alpha", 27, "aa. "),
        ("lower-alpha", 0, "0. "),
        ("lower-alpha", -1, "-1. "),
        ("hiragana", 1, "あ、"),
        ("hiragana", 48, "ん、"),
        ("hiragana", 49, "ああ、"),
        ("hiragana", 0, "0、"),
        ("hiragana", -1, "-1、"),
        ("hiragana-iroha", 1, "い、"),
        ("katakana", 1, "ア、"),
        ("katakana-iroha", 1, "イ、"),
        ("cjk-decimal", 0, "〇、"),
        ("cjk-decimal", 10, "一〇、"),
        ("cjk-decimal", -1, "-1、"),
        ("arabic-indic", -1, "-١. "),
        ("arabic-indic", 1234567890, "١٢٣٤٥٦٧٨٩٠. "),
        ("bengali", 1234567890, "১২৩৪৫৬৭৮৯০. "),
        ("cambodian", 1234567890, "១២៣៤៥៦៧៨៩០. "),
        ("devanagari", 1234567890, "१२३४५६७८९०. "),
        ("gujarati", 1234567890, "૧૨૩૪૫૬૭૮૯૦. "),
        ("gurmukhi", 1234567890, "੧੨੩੪੫੬੭੮੯੦. "),
        ("kannada", 1234567890, "೧೨೩೪೫೬೭೮೯೦. "),
        ("lao", 1234567890, "໑໒໓໔໕໖໗໘໙໐. "),
        ("malayalam", 1234567890, "൧൨൩൪൫൬൭൮൯൦. "),
        ("mongolian", 1234567890, "᠑᠒᠓᠔᠕᠖᠗᠘᠙᠐. "),
        ("myanmar", 1234567890, "၁၂၃၄၅၆၇၈၉၀. "),
        ("oriya", 1234567890, "୧୨୩୪୫୬୭୮୯୦. "),
        ("persian", 1234567890, "۱۲۳۴۵۶۷۸۹۰. "),
        ("tamil", 1234567890, "௧௨௩௪௫௬௭௮௯௦. "),
        ("telugu", 1234567890, "౧౨౩౪౫౬౭౮౯౦. "),
        ("thai", 1234567890, "๑๒๓๔๕๖๗๘๙๐. "),
        ("tibetan", 1234567890, "༡༢༣༤༥༦༧༨༩༠. "),
        ("cjk-decimal", 1234567890, "一二三四五六七八九〇、"),
        ("lower-roman", 3999, "mmmcmxcix. "),
        ("lower-roman", 4000, "4000. "),
        ("upper-roman", 2024, "MMXXIV. "),
        ("upper-armenian", 100, "Ճ. "),
        ("upper-armenian", 9999, "ՔՋՂԹ. "),
        ("upper-armenian", 10000, "10000. "),
        ("lower-armenian", 100, "ճ. "),
        ("georgian", 19999, "ჵჰშჟთ. "),
        ("georgian", 20000, "20000. "),
        ("hebrew", 15, "טו. "),
        ("hebrew", 10999, "י׳תתקצט. "),
        ("hebrew", 11000, "11000. "),
    ];
    let mut lists = Vec::new();
    let mut css = String::from(".root { font-family: Arial; }\n");
    for (index, (style_name, value, _)) in cases.iter().enumerate() {
        let class = format!("c{index}");
        let mut item = element_with_props(
            &format!("item{index}@0"),
            "li",
            json!({"value":{"kind":"literal","value":value.to_string()}}),
            vec![],
        );
        item["props"]["className"] = json!({"kind":"literal","value":class});
        lists.push(element_with_props(
            &format!("list{index}@0"),
            "ol",
            json!({}),
            vec![item],
        ));
        css.push_str(&format!(".c{index} {{ list-style-type: {style_name}; }}\n"));
    }
    let root = element("root@0", "main", "root", lists, vec![]);
    let source = marker_source(root, &css);
    let markers = expanded_li_markers(&source);
    assert_eq!(markers.len(), cases.len(), "{markers:#?}");
    for (index, (style_name, _, expected)) in cases.iter().enumerate() {
        assert_eq!(
            markers[index].content,
            sm::ListMarkerContent::Text {
                text: (*expected).into(),
                counter_style: Some((*style_name).into()),
            },
            "{style_name} case {index}"
        );
    }
}

fn clip_shape_of(element: &sm::Element) -> Option<&sm::StyleValue> {
    element
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::ClipShape)
        .map(|declaration| &declaration.value)
}

#[test]
fn clip_path_inset_winner_becomes_one_clip() {
    let elements = expand_stylesheet(".hidden{clip-path:inset(50%)}", &["hidden"]);
    let Some(sm::StyleValue::ClipShape { clips }) = clip_shape_of(&elements[0]) else {
        panic!(
            "clip-path must compose into one clip shape: {:#?}",
            elements[0]
        )
    };
    assert_eq!(clips.len(), 1);
    let sm::ClipShape::Inset(inset) = &clips[0].shape else {
        panic!("expected an inset shape: {:#?}", elements[0])
    };
    assert_eq!(inset.inset.top.value, 50.0);
    assert_eq!(inset.inset.top.unit, sm::LengthUnit::Percent);
}

#[test]
fn clip_path_none_creates_no_clip() {
    let elements = expand_stylesheet(".plain{clip-path:none}", &["plain"]);
    assert!(
        clip_shape_of(&elements[0]).is_none(),
        "clip-path:none is the initial value and must emit no clip: {:#?}",
        elements[0]
    );
}

#[test]
fn legacy_clip_applies_on_absolute_position() {
    let elements = expand_stylesheet(
        ".clipped{position:absolute;clip:rect(0,0,0,0)}",
        &["clipped"],
    );
    let Some(sm::StyleValue::ClipShape { clips }) = clip_shape_of(&elements[0]) else {
        panic!(
            "absolute position applies the legacy clip: {:#?}",
            elements[0]
        )
    };
    assert_eq!(clips.len(), 1);
    assert!(
        matches!(clips[0].shape, sm::ClipShape::Rect(_)),
        "{:#?}",
        elements[0]
    );
}

#[test]
fn legacy_clip_does_not_apply_without_absolute_position() {
    // CSS 2 §11.1.2: the legacy clip property applies only to absolutely positioned
    // elements. With no position winner the element is static and the clip is inert.
    let elements = expand_stylesheet(".clipped{clip:rect(0,0,0,0)}", &["clipped"]);
    assert!(
        clip_shape_of(&elements[0]).is_none(),
        "legacy clip must not apply on a static element: {:#?}",
        elements[0]
    );
}

#[test]
fn clip_path_and_legacy_clip_intersect_as_two_clips() {
    let elements = expand_stylesheet(
        ".clipped{position:fixed;clip-path:inset(10%);clip:rect(1px,2px,3px,4px)}",
        &["clipped"],
    );
    let Some(sm::StyleValue::ClipShape { clips }) = clip_shape_of(&elements[0]) else {
        panic!("both winners must compose: {:#?}", elements[0])
    };
    assert_eq!(
        clips.len(),
        2,
        "clip-path and legacy clip intersect as two entries: {:#?}",
        elements[0]
    );
}

#[test]
fn unresolved_clip_path_url_stays_unresolved() {
    let elements = expand_stylesheet(".masked{clip-path:url(#mask)}", &["masked"]);
    let Some(sm::StyleValue::Unresolved { reason, .. }) = clip_shape_of(&elements[0]) else {
        panic!(
            "an unresolved clip-path winner must stay unresolved: {:#?}",
            elements[0]
        )
    };
    assert!(reason.contains("url()"), "unexpected reason: {reason}");
}

#[test]
fn animated_position_keeps_the_legacy_clip_unresolved() {
    // CSS 2 §11.1.2 gates the legacy clip on absolute positioning. A possibly applying
    // animation of position (or clip) is outside the cascade proof, so the composition
    // cannot prove applicability and must stay unresolved rather than guess either way.
    let elements = expand_stylesheet(
        ".moving{position:absolute;clip:rect(0,0,0,0);animation:pos 1s}         @keyframes pos{0%{position:fixed}}",
        &["moving"],
    );
    let Some(sm::StyleValue::Unresolved { reason, .. }) = clip_shape_of(&elements[0]) else {
        panic!(
            "animated position must keep the clip unresolved: {:#?}",
            elements[0]
        )
    };
    assert!(
        reason.contains("animation") || reason.contains("absolutely positioned"),
        "unexpected reason: {reason}"
    );
}

fn paint_rule(id: &str, tag: &str, order: u32, css_property: &str, value: Value) -> Value {
    rule(
        id,
        tag,
        json!({"compounds":[{"tag":tag}]}),
        ([0, 0, 1], None, order + 10, false),
        css_property,
        vec![json!({"cssProperty":css_property,"value":value})],
        json!(null),
    )
}

fn unused_width_rule() -> Value {
    width_rule(
        "r-0-unused",
        json!({"compounds":[class(&["unused"])]}),
        1,
        42.0,
    )
}

fn svg_paint_case(path_props: &[(&str, &str)], rules: Vec<Value>) -> sm::Element {
    let mut path = element("path@0", "path", "icon-stroke", vec![], vec![]);
    for (name, value) in path_props {
        path["props"][*name] = json!({"kind":"literal","value":value});
    }
    let image = element("image@0", "svg", "icon", vec![path], vec![]);
    let root = element("root@0", "section", "shell", vec![image], vec![]);
    let mut all_rules = vec![unused_width_rule()];
    all_rules.extend(rules);
    let expanded = expand(&model(root, all_rules, vec![]), Some(800.0));
    nested_target(&expanded.model, &[0, 0])
}

fn paint_style(element: &sm::Element, property: sm::StyleProperty) -> Option<&sm::StyleValue> {
    element
        .style
        .iter()
        .find(|declaration| declaration.property == property)
        .map(|declaration| &declaration.value)
}

#[test]
fn measured_lab_support_selects_inherited_svg_paint_over_a_distinct_fallback() {
    for (condition, proven) in [("color:lab(0% 0 0)", true), ("color:lab(50% 0 0)", false)] {
        let mut path = element("path@0", "path", "shape", vec![], vec![]);
        for attr in ["fill", "stroke"] {
            path["props"][attr] = json!({"kind":"literal","value":"var(--ink)"});
        }
        let svg = element("svg@0", "svg", "art", vec![path], vec![]);
        let root = element("root@0", "div", "scope", vec![svg], vec![]);
        let mut source = model(root, vec![], vec![]);
        let sheet = dui_css::StylesheetFile::parse(
            "styles/app.css",
            format!(".scope{{--ink:#123456}}@supports ({condition}){{.scope{{--ink:lab(27.8806% .774384 -11.0783)}}}}"),
        )
        .expect("sheet");
        source.files.push(sm::SourceFile {
            path: "styles/app.css".into(),
            language: sm::Language::Css,
            sha256: "0".repeat(64),
            imports: vec![],
        });
        source.files.sort_by(|a, b| a.path.cmp(&b.path));
        source.built_css_cascade = Some(dui_css::parse_file(&sheet).model);
        let result = expand_with_execution(&source, Some(390.), true);
        let path = nested_target(&result.model, &[0, 0]);
        for property in [sm::StyleProperty::FillPaint, sm::StyleProperty::StrokePaint] {
            let paint = paint_style(&path, property);
            if proven {
                assert!(
                    matches!(paint, Some(sm::StyleValue::Color { value, .. }) if value == "#3c4253"),
                    "{paint:?}"
                );
            } else {
                assert!(
                    matches!(paint, Some(sm::StyleValue::Unresolved { .. })),
                    "{paint:?}"
                );
            }
        }
    }
}

#[test]
fn svg_fill_presentation_attribute_types_as_paint_color() {
    let path = svg_paint_case(&[("fill", "#ff0000")], vec![]);
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::FillPaint),
            Some(sm::StyleValue::Color { value, .. }) if value == "#ff0000"
        ),
        "the fill attribute must type as a solid paint color: {path:#?}"
    );
}

#[test]
fn stylesheet_fill_beats_svg_fill_presentation_attribute() {
    let winner = paint_rule(
        "r-fill",
        "path",
        1,
        "fill",
        json!({"kind":"color","value":"#0000ff"}),
    );
    let path = svg_paint_case(&[("fill", "#ff0000")], vec![winner]);
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::FillPaint),
            Some(sm::StyleValue::Color { value, .. }) if value == "#0000ff"
        ),
        "any author rule must beat the specificity-0 presentation attribute: {path:#?}"
    );
}

#[test]
fn svg_fill_none_keyword_survives_the_cascade() {
    let path = svg_paint_case(&[("fill", "none")], vec![]);
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::FillPaint),
            Some(sm::StyleValue::Keyword { value }) if value == "none"
        ),
        "fill:none is the explicit absence of interior paint, not a missing value: {path:#?}"
    );
}

#[test]
fn svg_fill_paint_server_reference_stays_unresolved_with_reason() {
    let path = svg_paint_case(&[("fill", "url(#grad)")], vec![]);
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::FillPaint),
            Some(sm::StyleValue::Unresolved { reason, .. }) if reason.contains("paint server")
        ),
        "a url() paint server never becomes a guessed color: {path:#?}"
    );
}

#[test]
fn svg_stroke_geometry_attributes_type_their_model_values() {
    let path = svg_paint_case(
        &[
            ("stroke", "#336699"),
            ("stroke-width", "2"),
            ("stroke-linecap", "round"),
            ("stroke-linejoin", "bevel"),
            ("stroke-miterlimit", "6"),
            ("stroke-dasharray", "4 2"),
            ("stroke-dashoffset", "1"),
        ],
        vec![],
    );
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::StrokePaint),
            Some(sm::StyleValue::Color { value, .. }) if value == "#336699"
        ),
        "stroke must type as a paint color: {path:#?}"
    );
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::StrokeWidth),
            Some(sm::StyleValue::Length { value, unit }) if *value == 2.0 && *unit == sm::LengthUnit::Px
        ),
        "unitless stroke-width converts to user units: {path:#?}"
    );
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::StrokeLineCap),
            Some(sm::StyleValue::Keyword { value }) if value == "round"
        ),
        "linecap: {path:#?}"
    );
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::StrokeLineJoin),
            Some(sm::StyleValue::Keyword { value }) if value == "bevel"
        ),
        "linejoin: {path:#?}"
    );
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::StrokeMiterlimit),
            Some(sm::StyleValue::Number { value }) if *value == 6.0
        ),
        "miterlimit: {path:#?}"
    );
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::StrokeDashArray),
            Some(sm::StyleValue::DashPattern { dashes }) if dashes.len() == 2
        ),
        "dasharray: {path:#?}"
    );
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::StrokeDashOffset),
            Some(sm::StyleValue::Length { value, .. }) if *value == 1.0
        ),
        "dashoffset: {path:#?}"
    );
}

fn math_eval_case(css_property: &str, model_property: &str, raw: &str) -> sm::Element {
    let target_decl = declaration(model_property, css_property);
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        vec![parsed_class_css_rule("r1", 1, "card", css_property, raw)],
        vec![],
    );
    // Real extractions close the document shell: html/body carry proven class
    // lists, so a class rule is disproved on them and the inherited font stays
    // proven. Mirror that or the synthetic shell keeps every font unproven.
    close_static_document(&mut source);
    target(&expand(&source, Some(390.0)).model)
}

fn assert_length_px(target: &sm::Element, property: sm::StyleProperty, expected: f64) {
    let value = style_value(target, property);
    assert!(
        matches!(
            value,
            Some(sm::StyleValue::Length { value, unit })
                if (*value - expected).abs() < 0.000001 && *unit == sm::LengthUnit::Px
        ),
        "{property:?} must compute to {expected}px: {target:#?}"
    );
}

#[test]
fn svg_fill_inherits_from_the_group_to_the_path() {
    let mut group = element("group@0", "g", "icon-part", vec![], vec![]);
    group["props"]["fill"] = json!({"kind":"literal","value":"#00ff00"});
    let path = element("path@0", "path", "icon-stroke", vec![], vec![]);
    let grouped = {
        let mut group = group;
        group["children"] = json!([path]);
        group
    };
    let image = element("image@0", "svg", "icon", vec![grouped], vec![]);
    let root = element("root@0", "section", "shell", vec![image], vec![]);
    let expanded = expand(&model(root, vec![unused_width_rule()], vec![]), Some(800.0));
    let path = nested_target(&expanded.model, &[0, 0, 0]);
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::FillPaint),
            Some(sm::StyleValue::Color { value, .. }) if value == "#00ff00"
        ),
        "fill inherits through the SVG tree: {path:#?}"
    );
}

#[test]
fn simple_vector_styles_inherit_only_where_the_model_says_so() {
    let mut path = element("path@0", "path", "icon-stroke", vec![], vec![]);
    path["props"]["cx"] = json!({"kind":"literal","value":"3"});
    let mut circle = element("circle@0", "circle", "dot", vec![], vec![]);
    for (name, value) in [("cx", "12"), ("cy", "50%"), ("r", "4")] {
        circle["props"][name] = json!({"kind":"literal","value":value});
    }
    let image = element("image@0", "svg", "icon", vec![path, circle], vec![]);
    let root = element("root@0", "section", "shell", vec![image], vec![]);
    let mut source = model(
        root,
        vec![
            parsed_class_css_rule("r1", 1, "icon", "fill-rule", "evenodd"),
            parsed_class_css_rule("r2", 2, "icon", "vector-effect", "non-scaling-stroke"),
            parsed_class_css_rule("r3", 3, "icon", "shape-rendering", "crispEdges"),
            parsed_class_css_rule("r4", 4, "dot", "r", "7px"),
            parsed_class_css_rule("r5", 5, "icon", "color", "#112233"),
            parsed_class_css_rule("r6", 6, "icon", "-webkit-text-fill-color", "currentcolor"),
            parsed_class_css_rule("r7", 7, "dot", "fill-rule", "initial"),
        ],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let image = nested_target(&expanded.model, &[0]);
    let path = nested_target(&expanded.model, &[0, 0]);
    let circle = nested_target(&expanded.model, &[0, 1]);
    let keyword = |element: &sm::Element, property| match paint_style(element, property) {
        Some(sm::StyleValue::Keyword { value }) => Some(value.clone()),
        _ => None,
    };
    use sm::StyleProperty as P;
    assert_eq!(keyword(&path, P::FillRule).as_deref(), Some("evenodd"));
    assert_eq!(keyword(&path, P::EdgeRendering).as_deref(), Some("crisp"));
    assert_eq!(keyword(&circle, P::FillRule).as_deref(), Some("nonzero"));
    // vector-effect does not inherit.
    assert_eq!(keyword(&image, P::StrokeScaling).as_deref(), Some("fixed"));
    assert!(paint_style(&path, P::StrokeScaling).is_none());
    // currentcolor is the element's own computed color.
    assert!(matches!(
        paint_style(&path, P::TextFillColor),
        Some(sm::StyleValue::Color { value, .. }) if value == "#112233"
    ));
    // Geometry attributes are the lowest-priority input of the geometry style, and apply
    // only to the elements that have that geometry.
    assert_length_px(&circle, P::ShapeCenterX, 12.0);
    assert_length_px(&circle, P::ShapeRadius, 7.0);
    assert!(matches!(
        paint_style(&circle, P::ShapeCenterY),
        Some(sm::StyleValue::Length { value, unit: sm::LengthUnit::Percent }) if *value == 50.0
    ));
    assert!(paint_style(&path, P::ShapeCenterX).is_none());
    for element in [&image, &path, &circle] {
        assert!(element.unmodeled_style.is_empty(), "{element:#?}");
    }
}

#[test]
fn simple_styles_take_part_in_the_cascade_with_their_shorthands() {
    let child = element("child@0", "p", "text", vec![], vec![]);
    let panel = element("panel@0", "div", "panel", vec![child], vec![]);
    let root = element("root@0", "section", "shell", vec![panel], vec![]);
    let mut source = model(
        root,
        vec![
            parsed_class_css_rule("r01", 1, "panel", "column-rule-width", "7px"),
            // The later shorthand resets the width it does not mention.
            parsed_class_css_rule("r02", 2, "panel", "column-rule", "dashed #112233"),
            parsed_class_css_rule("r03", 3, "panel", "hyphens", "auto"),
            parsed_class_css_rule("r04", 4, "panel", "mix-blend-mode", "multiply"),
            parsed_class_css_rule("r05", 5, "panel", "perspective-origin", "left 20px"),
            parsed_class_css_rule("r06", 6, "panel", "contain", "content"),
            parsed_class_css_rule("r07", 7, "text", "initial-letter", "2.5"),
            parsed_class_css_rule("r08", 8, "text", "-webkit-text-stroke", "1px currentcolor"),
            parsed_class_css_rule("r09", 9, "panel", "color", "#445566"),
            parsed_class_css_rule("r10", 10, "text", "font-synthesis", "none"),
        ],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let panel = nested_target(&expanded.model, &[0]);
    let text = nested_target(&expanded.model, &[0, 0]);
    let keyword = |element: &sm::Element, property| match paint_style(element, property) {
        Some(sm::StyleValue::Keyword { value }) => Some(value.clone()),
        _ => None,
    };
    use sm::StyleProperty as P;
    assert_length_px(&panel, P::ColumnDividerWidth, 3.0);
    assert_eq!(
        keyword(&panel, P::ColumnDividerStyle).as_deref(),
        Some("dashed")
    );
    assert_eq!(keyword(&panel, P::BlendMode).as_deref(), Some("multiply"));
    assert_eq!(
        keyword(&panel, P::Containment).as_deref(),
        Some("layout style paint")
    );
    assert_length_px(&panel, P::PerspectiveOriginY, 20.0);
    assert!(paint_style(&text, P::BlendMode).is_none());
    assert_eq!(keyword(&text, P::Hyphenation).as_deref(), Some("auto"));
    assert_eq!(
        keyword(&text, P::FontSynthesisStyle).as_deref(),
        Some("none")
    );
    assert!(matches!(
        paint_style(&text, P::InitialLetterSink),
        Some(sm::StyleValue::Number { value }) if *value == 2.0
    ));
    assert_length_px(&text, P::TextStrokeWidth, 1.0);
    assert!(matches!(
        paint_style(&text, P::TextStrokeColor),
        Some(sm::StyleValue::Color { value, .. }) if value == "#445566"
    ));
    for element in [&panel, &text] {
        assert!(element.unmodeled_style.is_empty(), "{element:#?}");
    }
}

#[test]
fn length_math_computes_to_absolute_px_across_length_properties() {
    // CSS Values and Units 4 §10.11: a calculation computes as far as possible at
    // computed-value time. At the 390px viewport with the proven 16px root font,
    // 1.375rem is 22px and 1.5vw is 5.85px, so the sum is 27.85px wherever the
    // calculation appears — font-size is not a special case.
    for (css_property, model_property, property) in [
        ("font-size", "fontSize", sm::StyleProperty::FontSize),
        ("width", "width", sm::StyleProperty::Width),
        ("min-height", "minHeight", sm::StyleProperty::MinHeight),
    ] {
        let target = math_eval_case(css_property, model_property, "calc(1.375rem + 1.5vw)");
        assert_length_px(&target, property, 27.85);
        let target = math_eval_case(css_property, model_property, "min(1rem, 3.8vw)");
        assert_length_px(&target, property, 14.82);
    }
}

#[test]
fn width_math_with_containing_block_percentage_stays_a_length_expression() {
    // A width percentage resolves against the containing block, which is layout
    // information. The rem term still computes to absolute px; only the
    // percentage stays symbolic per CSS Values and Units 4 §10.11.
    let target = math_eval_case("width", "width", "calc(100% - 2rem)");
    let value = style_value(&target, sm::StyleProperty::Width);
    let Some(sm::StyleValue::LengthExpression { expression }) = value else {
        panic!("calc(100% - 2rem) must stay a length expression: {target:#?}");
    };
    let sm::LengthExpressionNode::Sum { terms } = expression else {
        panic!("the calculation must keep its sum shape: {expression:?}");
    };
    assert!(
        terms.iter().any(|term| matches!(
            term,
            sm::LengthExpressionNode::Dimension {
                value,
                unit: sm::LengthUnit::Percent,
            } if (*value - 100.0).abs() < 0.000001
        )),
        "the percentage term must stay symbolic: {terms:?}"
    );
    assert!(
        terms.iter().any(|term| matches!(
            term,
            sm::LengthExpressionNode::Dimension {
                value,
                unit: sm::LengthUnit::Px,
            } if (*value + 32.0).abs() < 0.000001
        )),
        "the rem term must compute to -32px at the proven 16px root font: {terms:?}"
    );
}

#[test]
fn svg_fill_currentcolor_resolves_against_the_elements_own_color() {
    // color is #123456 on the group, inherited by the path; the path fill is
    // currentColor, so the used paint is exactly that color.
    let mut group = element("group@0", "g", "icon-part", vec![], vec![]);
    group["props"]["fill"] = json!({"kind":"literal","value":"currentColor"});
    let path = element("path@0", "path", "icon-stroke", vec![], vec![]);
    let mut grouped = group;
    grouped["children"] = json!([path]);
    let image = element("image@0", "svg", "icon", vec![grouped], vec![]);
    let mut root = element("root@0", "section", "shell", vec![image], vec![]);
    root["style"] = json!([direct_declaration(
        "color",
        json!({"kind":"color","value":"#123456"}),
        "color:#123456;",
    )]);
    let expanded = expand(&model(root, vec![unused_width_rule()], vec![]), Some(800.0));
    let path = nested_target(&expanded.model, &[0, 0, 0]);
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::FillPaint),
            Some(sm::StyleValue::Color { value, .. }) if value == "#123456"
        ),
        "currentColor inherits as the keyword and resolves against the element's own color: {path:#?}"
    );
}

#[test]
fn integer_math_on_z_index_computes_and_rounds() {
    // CSS Values and Units 4 §10.9: a calculation resolving to <number> is valid
    // where <integer> is expected; the result rounds to the nearest integer at
    // the end of the conversion.
    let target = math_eval_case("z-index", "zIndex", "calc(10 + 5)");
    let value = style_value(&target, sm::StyleProperty::ZIndex);
    assert!(
        matches!(value, Some(sm::StyleValue::Number { value }) if (*value - 15.0).abs() < 0.000001),
        "calc(10 + 5) must compute to 15: {target:#?}"
    );
    let target = math_eval_case("z-index", "zIndex", "calc(10 + 1.4)");
    let value = style_value(&target, sm::StyleProperty::ZIndex);
    assert!(
        matches!(value, Some(sm::StyleValue::Number { value }) if (*value - 11.0).abs() < 0.000001),
        "calc(10 + 1.4) must round to 11: {target:#?}"
    );
}

#[test]
fn svg_fill_opacity_clamps_to_the_zero_one_range() {
    let path = svg_paint_case(&[("fill-opacity", "1.5")], vec![]);
    assert!(
        matches!(
            paint_style(&path, sm::StyleProperty::FillOpacity),
            Some(sm::StyleValue::Number { value }) if *value == 1.0
        ),
        "fill-opacity clamps at computed-value time: {path:#?}"
    );
}

#[test]
fn length_math_on_z_index_reports_a_number_type_error() {
    let target = math_eval_case("z-index", "zIndex", "calc(10px + 5px)");
    let value = style_value(&target, sm::StyleProperty::ZIndex);
    assert!(
        !matches!(value, Some(sm::StyleValue::Number { .. })),
        "length math is invalid on z-index: {target:#?}"
    );
    if let Some(sm::StyleValue::Unresolved { reason, .. }) = value {
        assert!(
            !reason.contains("expected a length"),
            "the reason must not claim a length was expected on an <integer> property: {reason}"
        );
    }
}

#[test]
fn container_name_does_not_block_compile_time_container_width_proof() {
    // CSS Containment 3 §4.1: `container-name` assigns query container names and has no
    // layout effect of its own, so it must not invalidate compile-time width proofs for
    // named query containers.
    let css = r#"
        .panel { container-type: inline-size; container-name: panel; width: 400px; }
        @container panel (width > 200px) { .glyph { width: 120px; } }
    "#;
    let mut source = generated_source(css);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let glyph = target(&expanded.model);
    assert!(
        matches!(
            style_value(&glyph, sm::StyleProperty::Width),
            Some(sm::StyleValue::Length {
                value,
                unit: sm::LengthUnit::Px
            }) if (*value - 120.0).abs() < 0.000001
        ),
        "container-name must not block compile-time named container width proof: {glyph:#?}"
    );
}

#[test]
fn hr_and_mark_use_html_user_agent_color_instead_of_inheriting_parent_color() {
    let inline_declaration = |property: &str, value: Value, text: &str| {
        json!({
            "property": property,
            "value": value,
            "from": {"syntax": "inline", "text": text, "location": location()},
        })
    };
    let parent_color = dui_css::value::color("rgb(0 0 0 / 0.87)").expect("rgb(0 0 0 / 0.87)");
    assert!(
        matches!(&parent_color, sm::StyleValue::Color { value, .. } if value == "#000000de"),
        "fixture parent color must canonicalize to #000000de: {parent_color:?}"
    );
    let parent_color_json = serde_json::to_value(&parent_color).expect("color json");
    let author_color_rule = rule(
        "r-author-color",
        ".authored",
        json!({"compounds":[class(&["authored"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#123456"}})],
        json!(null),
    );
    let border_current_color_rule = rule(
        "r-border-current",
        ".current-border",
        json!({"compounds":[class(&["current-border"])]}),
        ([0, 1, 0], None, 2, false),
        "border-top-color",
        vec![
            json!({"cssProperty":"border-top-color","value":{"kind":"keyword","value":"currentcolor"}}),
        ],
        json!(null),
    );

    let hr_default = element("hr-default@0", "hr", "current-border", vec![], vec![]);
    let mark_child = element("mark-child@0", "span", "", vec![], vec![]);
    let mark_default = element(
        "mark-default@0",
        "mark",
        "current-border",
        vec![mark_child],
        vec![],
    );
    let hr_authored = element("hr-authored@0", "hr", "authored", vec![], vec![]);
    let mark_authored = element("mark-authored@0", "mark", "authored", vec![], vec![]);
    let hr_inherit = element(
        "hr-inherit@0",
        "hr",
        "",
        vec![],
        vec![inline_declaration(
            "color",
            json!({"kind":"keyword","value":"inherit"}),
            "color:inherit;",
        )],
    );
    let mark_inherit = element(
        "mark-inherit@0",
        "mark",
        "",
        vec![],
        vec![inline_declaration(
            "color",
            json!({"kind":"keyword","value":"inherit"}),
            "color:inherit;",
        )],
    );
    let mut dialog_open = element("dialog-open@0", "dialog", "", vec![], vec![]);
    dialog_open["props"]["open"] = json!({"kind":"literal","value":""});
    let root = element(
        "root@0",
        "div",
        "",
        vec![
            hr_default,
            mark_default,
            hr_authored,
            mark_authored,
            hr_inherit,
            mark_inherit,
            dialog_open,
        ],
        vec![inline_declaration(
            "color",
            parent_color_json,
            "color:rgb(0 0 0 / 0.87);",
        )],
    );

    let mut source = model(
        root,
        vec![author_color_rule, border_current_color_rule],
        vec![],
    );
    source.extractor.name = "dui-lang-html".into();

    let expanded = expand_with_media(
        &source,
        Some(1440.0),
        false,
        MediaEnvironment {
            prefers_color_scheme: Some(sm::ColorScheme::Light),
            ..MediaEnvironment::default()
        },
    );
    let hr = nested_target(&expanded.model, &[0]);
    let mark = nested_target(&expanded.model, &[1]);
    let mark_child = nested_target(&expanded.model, &[1, 0]);
    let hr_authored = nested_target(&expanded.model, &[2]);
    let mark_authored = nested_target(&expanded.model, &[3]);
    let hr_inherit = nested_target(&expanded.model, &[4]);
    let mark_inherit = nested_target(&expanded.model, &[5]);
    let dialog_light = nested_target(&expanded.model, &[6]);

    assert!(
        matches!(
            style_value(&hr, sm::StyleProperty::Color),
            Some(sm::StyleValue::Color { value, .. }) if value == "#808080"
        ),
        "hr must resolve to HTML UA color gray (#808080), never parent #000000de: {hr:#?}"
    );
    assert!(
        matches!(
            style_value(&hr, sm::StyleProperty::BorderTopColor),
            Some(sm::StyleValue::Color { value, .. }) if value == "#eeeeee"
        ),
        "Chrome shades an inset line in currentcolor from a light gray: {hr:#?}"
    );
    assert!(
        matches!(
            style_value(&mark, sm::StyleProperty::Color),
            Some(sm::StyleValue::Color { value, .. }) if value == "#000000"
        ),
        "mark must resolve to HTML UA color black (#000000), never parent #000000de: {mark:#?}"
    );
    assert!(
        matches!(
            style_value(&mark, sm::StyleProperty::Background),
            Some(sm::StyleValue::Color { value, .. }) if value == "#ffff00"
        ),
        "mark must resolve to HTML UA background yellow (#ffff00): {mark:#?}"
    );
    assert!(
        matches!(
            style_value(&mark, sm::StyleProperty::BorderTopColor),
            Some(sm::StyleValue::Color { value, .. }) if value == "#000000"
        ),
        "mark currentcolor must resolve against UA black (#000000): {mark:#?}"
    );
    assert!(
        matches!(
            style_value(&mark_child, sm::StyleProperty::Color),
            Some(sm::StyleValue::Color { value, .. }) if value == "#000000"
        ),
        "mark descendants must inherit mark's UA color (#000000), never outer #000000de: {mark_child:#?}"
    );
    assert!(
        matches!(
            style_value(&hr_authored, sm::StyleProperty::Color),
            Some(sm::StyleValue::Color { value, .. }) if value == "#123456"
        ),
        "explicit author color rule on hr must beat the UA rule: {hr_authored:#?}"
    );
    assert!(
        matches!(
            style_value(&mark_authored, sm::StyleProperty::Color),
            Some(sm::StyleValue::Color { value, .. }) if value == "#123456"
        ),
        "explicit author color rule on mark must beat the UA rule: {mark_authored:#?}"
    );
    assert!(
        matches!(
            style_value(&hr_inherit, sm::StyleProperty::Color),
            Some(sm::StyleValue::Color { value, .. }) if value == "#000000de"
        ),
        "explicit author color: inherit on hr must inherit parent #000000de: {hr_inherit:#?}"
    );
    assert!(
        matches!(
            style_value(&mark_inherit, sm::StyleProperty::Color),
            Some(sm::StyleValue::Color { value, .. }) if value == "#000000de"
        ),
        "explicit author color: inherit on mark must inherit parent #000000de: {mark_inherit:#?}"
    );
    assert!(
        matches!(
            style_value(&dialog_light, sm::StyleProperty::Color),
            Some(sm::StyleValue::Color { value, .. }) if value == "#000000"
        ),
        "dialog must resolve to CanvasText (#000000 in light), never parent #000000de: {dialog_light:#?}"
    );

    let expanded_dark = expand_with_media(
        &source,
        Some(1440.0),
        false,
        MediaEnvironment {
            prefers_color_scheme: Some(sm::ColorScheme::Dark),
            ..MediaEnvironment::default()
        },
    );
    let dialog_dark = nested_target(&expanded_dark.model, &[6]);
    assert!(
        matches!(
            style_value(&dialog_dark, sm::StyleProperty::Color),
            Some(sm::StyleValue::Color { value, .. }) if value == "#ffffff"
        ),
        "dialog must resolve to CanvasText (#ffffff in dark): {dialog_dark:#?}"
    );
}

#[test]
fn quote_content_evidence_resolves_var_on_pseudo_elements_and_keeps_quote_values_blocking() {
    // Tailwind-style reset sets `--tw-content: ""` on `*, ::before, ::after` and uses
    // `content: var(--tw-content)` on pseudo-elements. When the winning value contains no
    // quote keyword, `quotes` is provably inert for the element.
    let inert_reset = expand(
        &generated_source(
            r#"
            *, ::before, ::after { --tw-content: ""; }
            .glyph::before { content: var(--tw-content); }
        "#,
        ),
        Some(800.0),
    );
    assert!(!inert_reset.report.built_css_cascade.quote_content_unknown);
    assert!(
        inert_reset
            .report
            .built_css_cascade
            .possible_quote_content_elements
            .is_empty(),
        "empty --tw-content must not mark quote content possible: {:?}",
        inert_reset
            .report
            .built_css_cascade
            .possible_quote_content_elements
    );

    // Positive control: a quote keyword carried through `--tw-content` keeps `quotes` blocking.
    let quote_via_var = expand(
        &generated_source(
            r#"
            *, ::before, ::after { --tw-content: ""; }
            .glyph::before { --tw-content: open-quote; content: var(--tw-content); }
        "#,
        ),
        Some(800.0),
    );
    let glyph_id = target(&quote_via_var.model).id;
    assert!(
        quote_via_var
            .report
            .built_css_cascade
            .possible_quote_content_elements
            .contains(&glyph_id),
        "quote keyword in pseudo custom property must stay blocking: {:?}",
        quote_via_var
            .report
            .built_css_cascade
            .possible_quote_content_elements
    );

    // Inherited custom property from an ancestor when no pseudo rules declare custom properties.
    let inherited_inert = expand(
        &generated_source(
            r#"
            .panel { --label: "ok"; }
            .glyph::before { content: var(--label); }
        "#,
        ),
        Some(800.0),
    );
    assert!(
        !inherited_inert
            .report
            .built_css_cascade
            .quote_content_unknown
    );
    assert!(
        inherited_inert
            .report
            .built_css_cascade
            .possible_quote_content_elements
            .is_empty()
    );

    let inherited_quote = expand(
        &generated_source(
            r#"
            .panel { --label: close-quote; }
            .glyph::before { content: var(--label); }
        "#,
        ),
        Some(800.0),
    );
    let glyph_id = target(&inherited_quote.model).id;
    assert!(
        inherited_quote
            .report
            .built_css_cascade
            .possible_quote_content_elements
            .contains(&glyph_id)
    );

    // Missing custom property: non-quote fallback is inert, quote fallback and absent fallback stay blocking.
    let fallback_inert = expand(
        &generated_source(r#".glyph::before { content: var(--missing, "x"); }"#),
        Some(800.0),
    );
    assert!(
        fallback_inert
            .report
            .built_css_cascade
            .possible_quote_content_elements
            .is_empty()
    );

    let fallback_quote = expand(
        &generated_source(r#".glyph::before { content: var(--missing, no-close-quote); }"#),
        Some(800.0),
    );
    let glyph_id = target(&fallback_quote.model).id;
    assert!(
        fallback_quote
            .report
            .built_css_cascade
            .possible_quote_content_elements
            .contains(&glyph_id)
    );

    let missing_no_fallback = expand(
        &generated_source(r#".glyph::before { content: var(--missing); }"#),
        Some(800.0),
    );
    let glyph_id = target(&missing_no_fallback.model).id;
    assert!(
        missing_no_fallback
            .report
            .built_css_cascade
            .possible_quote_content_elements
            .contains(&glyph_id)
    );

    // Animated custom property stays conservatively blocking.
    let animated_var = expand(
        &generated_source(
            r#"
            *, ::before, ::after { --tw-content: ""; }
            @keyframes flip { to { --tw-content: open-quote; } }
            .glyph::before { content: var(--tw-content); }
        "#,
        ),
        Some(800.0),
    );
    let glyph_id = target(&animated_var.model).id;
    assert!(
        animated_var
            .report
            .built_css_cascade
            .possible_quote_content_elements
            .contains(&glyph_id)
    );
}

#[test]
fn ua_inherited_uncertainty_blocks_false_color_inheritance_without_ua_sheet() {
    let border_current_color_rule = rule(
        "r-border-current",
        ".current-border",
        json!({"compounds":[class(&["current-border"])]}),
        ([0, 1, 0], None, 1, false),
        "border-top-color",
        vec![
            json!({"cssProperty":"border-top-color","value":{"kind":"keyword","value":"currentcolor"}}),
        ],
        json!(null),
    );
    let hr = element("hr@0", "hr", "current-border", vec![], vec![]);
    let mark_child = element("mark-child@0", "span", "", vec![], vec![]);
    let mark = element("mark@0", "mark", "current-border", vec![mark_child], vec![]);
    let dialog = element("dialog@0", "dialog", "", vec![], vec![]);
    let root = element(
        "root@0",
        "div",
        "",
        vec![hr, mark, dialog],
        vec![direct_declaration(
            "color",
            json!({"kind":"color","value":"#000000de"}),
            "color:rgb(0 0 0 / 0.87);",
        )],
    );

    // Non-web test extractor skips merging html-user-agent.v1.css; uncertainty must still
    // prevent hr, mark, mark descendants, and dialog from inheriting the parent color.
    let expanded = expand(
        &model(root, vec![border_current_color_rule], vec![]),
        Some(1440.0),
    );
    let hr = nested_target(&expanded.model, &[0]);
    let mark = nested_target(&expanded.model, &[1]);
    let mark_child = nested_target(&expanded.model, &[1, 0]);
    let dialog = nested_target(&expanded.model, &[2]);

    for (label, target) in [
        ("hr", &hr),
        ("mark", &mark),
        ("mark child", &mark_child),
        ("dialog", &dialog),
    ] {
        assert!(
            style_value(target, sm::StyleProperty::Color).is_none(),
            "{label} must never inherit parent #000000de without a proven color: {target:#?}"
        );
    }
    for (label, target) in [("hr", &hr), ("mark", &mark)] {
        assert!(
            matches!(
                style_value(target, sm::StyleProperty::BorderTopColor),
                Some(sm::StyleValue::Unresolved { .. })
            ),
            "{label} currentcolor must stay unresolved without a proven color: {target:#?}"
        );
    }
}

#[test]
fn html_rendering_ua_inherited_resets_stop_parent_bleed_through() {
    let table_cell = element("td@0", "td", "", vec![], vec![]);
    let table_row = element("tr@0", "tr", "", vec![table_cell], vec![]);
    let table = element("table@0", "table", "", vec![table_row], vec![]);
    let button = element("button@0", "button", "", vec![], vec![]);
    let mut submit = element("submit@0", "input", "", vec![], vec![]);
    submit["props"]["type"] = json!({"kind":"literal","value":"submit"});
    let listing = element("listing@0", "listing", "", vec![], vec![]);
    let wbr = element("wbr@0", "wbr", "", vec![], vec![]);
    let nobr = element("nobr@0", "nobr", "", vec![wbr], vec![]);
    let marquee = element("marquee@0", "marquee", "", vec![], vec![]);
    let summary = element("summary@0", "summary", "", vec![], vec![]);
    let details = element("details@0", "details", "", vec![summary], vec![]);
    let root = element(
        "root@0",
        "div",
        "",
        vec![table, button, submit, listing, nobr, marquee, details],
        vec![
            direct_declaration(
                "textIndent",
                json!({"kind":"length","value":24,"unit":"px"}),
                "text-indent:24px;",
            ),
            direct_declaration(
                "fontFamily",
                json!({"kind":"keyword","value":"Georgia"}),
                "font-family:Georgia;",
            ),
            direct_declaration(
                "whiteSpace",
                json!({"kind":"keyword","value":"pre-line"}),
                "white-space:pre-line;",
            ),
            direct_declaration(
                "textAlign",
                json!({"kind":"keyword","value":"right"}),
                "text-align:right;",
            ),
            direct_declaration(
                "listStyleType",
                json!({"kind":"keyword","value":"square"}),
                "list-style-type:square;",
            ),
            direct_declaration(
                "listStylePosition",
                json!({"kind":"keyword","value":"inside"}),
                "list-style-position:inside;",
            ),
        ],
    );

    let mut source = model(root, vec![unused_width_rule()], vec![]);
    source.extractor.name = "dui-lang-html".into();
    let expanded = expand(&source, Some(1440.0));

    let table = nested_target(&expanded.model, &[0]);
    let td = nested_target(&expanded.model, &[0, 0, 0]);
    let button = nested_target(&expanded.model, &[1]);
    let submit = nested_target(&expanded.model, &[2]);
    let listing = nested_target(&expanded.model, &[3]);
    let nobr = nested_target(&expanded.model, &[4]);
    let wbr = nested_target(&expanded.model, &[4, 0]);
    let marquee = nested_target(&expanded.model, &[5]);
    let summary = nested_target(&expanded.model, &[6, 0]);

    for (label, target) in [
        ("table", &table),
        ("td inside table", &td),
        ("button", &button),
        ("input[type=submit]", &submit),
    ] {
        assert!(
            matches!(
                style_value(target, sm::StyleProperty::TextIndent),
                Some(sm::StyleValue::Length { value, unit: sm::LengthUnit::Px }) if *value == 0.0
            ),
            "{label} must reset text-indent to 0px instead of inheriting 24px: {target:#?}"
        );
    }
    assert!(
        matches!(
            style_value(&submit, sm::StyleProperty::TextAlign),
            Some(sm::StyleValue::Keyword { value }) if value == "center"
        ),
        "input[type=submit] must default to text-align: center: {submit:#?}"
    );
    assert!(
        matches!(
            style_value(&listing, sm::StyleProperty::FontFamily),
            Some(sm::StyleValue::Keyword { value }) if value == "monospace"
        ),
        "listing must default to font-family: monospace: {listing:#?}"
    );
    assert!(
        matches!(
            style_value(&listing, sm::StyleProperty::WhiteSpace),
            Some(sm::StyleValue::Keyword { value }) if value == "pre"
        ),
        "listing must default to white-space: pre: {listing:#?}"
    );
    assert!(
        matches!(
            style_value(&nobr, sm::StyleProperty::WhiteSpace),
            Some(sm::StyleValue::Keyword { value }) if value == "nowrap"
        ),
        "nobr must default to white-space: nowrap: {nobr:#?}"
    );
    assert!(
        matches!(
            style_value(&wbr, sm::StyleProperty::WhiteSpace),
            Some(sm::StyleValue::Keyword { value }) if value == "normal"
        ),
        "nobr wbr must reset to white-space: normal: {wbr:#?}"
    );
    assert!(
        matches!(
            style_value(&marquee, sm::StyleProperty::TextAlign),
            Some(sm::StyleValue::Keyword { value }) if value == "start"
        ),
        "marquee must reset text-align to start: {marquee:#?}"
    );
    assert!(
        matches!(
            style_value(&summary, sm::StyleProperty::ListStyleType),
            Some(sm::StyleValue::Keyword { value }) if value == "disclosure-closed"
        ),
        "summary must not falsely inherit parent list-style-type square: {summary:#?}"
    );
    assert!(
        matches!(
            style_value(&summary, sm::StyleProperty::ListStylePosition),
            Some(sm::StyleValue::Keyword { value }) if value == "inside"
        ),
        "the marker of a summary stands inside: {summary:#?}"
    );
}

#[test]
fn named_container_uses_evaluated_spread_evidence() {
    for (spread, closed) in [
        (json!({"kind":"literal","value":{"title":"example"}}), true),
        (
            json!({"kind":"literal","value":{"style":{"--gap":"2px"}}}),
            true,
        ),
        (
            json!({"kind":"literal","value":{"style":{"writingMode":"vertical-rl"}}}),
            false,
        ),
        (
            json!({"kind":"object","properties":{"style":{"kind":"object","properties":{"direction":{"kind":"opaque","text":"unknown"}}}}}),
            false,
        ),
        (json!({"kind":"opaque","text":"unknown"}), false),
        (
            json!({"kind":"literal","value":{"style":{"containerType":"normal"}}}),
            false,
        ),
    ] {
        let mut source = generated_source(
            "
            .panel { container-type: inline-size; container-name: outer; }
            .glyph { display: none; }
            @container outer (width >= 540px) { .glyph { display: block; } }
        ",
        );
        close_static_document(&mut source);
        let sm::Node::Element(panel) = &mut source.components[0].root else {
            panic!("panel")
        };
        panel.prop_sources = vec![serde_json::from_value(spread).expect("spread")];
        for (size, expected) in [(539., "none"), (540., "block")] {
            let expanded = expand_with_container_sizes(
                &source,
                Some(900.),
                BTreeMap::from([("dui-expand/root/0".into(), size)]),
            );
            let glyph = target(&expanded.model);
            let display = style_value(&glyph, sm::StyleProperty::Display);
            if closed {
                assert!(
                    matches!(display, Some(sm::StyleValue::Keyword { value }) if value == expected),
                    "{display:?}"
                );
            } else {
                assert!(
                    matches!(display, Some(sm::StyleValue::Unresolved { .. })),
                    "{display:?}"
                );
            }
        }
    }
}

#[test]
fn unknown_ancestor_animation_cannot_change_container_writing_axes() {
    for (axis, proven) in [("", true), ("writing-mode: vertical-rl;", false)] {
        let mut source = generated_source(&format!(
            "
            body {{ animation: var(--effect); {axis} }}
            .panel {{ container-type: inline-size; container-name: outer; }}
            @container outer (width >= 540px) {{ .glyph {{ display: block; }} }}
        "
        ));
        close_static_document(&mut source);
        let expanded = expand_with_container_sizes(
            &source,
            Some(900.),
            BTreeMap::from([("dui-expand/root/0".into(), 540.)]),
        );
        let glyph = target(&expanded.model);
        let display = style_value(&glyph, sm::StyleProperty::Display);
        if proven {
            assert!(
                matches!(display, Some(sm::StyleValue::Keyword {value}) if value == "block"),
                "{display:?}"
            );
        } else {
            assert!(
                matches!(display, Some(sm::StyleValue::Unresolved { .. })),
                "{display:?}"
            );
        }
    }
}

#[test]
fn conditional_border_style_requires_proven_equal_substitution() {
    for (initial, equal) in [
        (Some("solid"), true),
        (Some("dashed"), false),
        (Some("solid dashed"), false),
        (None, false),
    ] {
        let mut conditional = parsed_css_rule("r2", 2, "border-style", "var(--edge)");
        conditional["matchLimits"] = json!(["@supports"]);
        let (_, target) = custom_width_case_with_registrations(
            vec![parsed_css_rule("r1", 1, "border", "0 solid"), conditional],
            initial
                .map(|value| registered_property("--edge", "*", false, Some(value)))
                .into_iter()
                .collect(),
        );
        let style = style_value(&target, sm::StyleProperty::BorderStyle);
        if equal {
            assert!(
                matches!(style, Some(sm::StyleValue::Keyword { value }) if value=="solid"),
                "{initial:?}: {style:?}"
            );
        } else {
            assert!(
                matches!(style, Some(sm::StyleValue::Unresolved { .. })),
                "{initial:?}: {style:?}"
            );
        }
    }
}

#[test]
fn svg_stop_color_substitutes_only_a_proven_presentation_winner() {
    for (attr, extra, expected) in [
        ("stop-color", "", "#123456"),
        ("stopColor", "stop { --ink: #abcdef }", "#abcdef"),
        ("stop-color", "stop { stop-color: #ffffff }", "var(--ink)"),
        (
            "stop-color",
            "@supports (unknown: value) { stop { stop-color: #ffffff } }",
            "var(--ink)",
        ),
        ("stop-color", "stop { --ink: var(--missing) }", "var(--ink)"),
        ("stop-color", "stop { --ink: 2px }", "var(--ink)"),
        ("stop-color", "stop { --ink: var(--ink) }", "var(--ink)"),
    ] {
        let mut stop = element("stop@0", "stop", "sample", vec![], vec![]);
        stop["props"][attr] = json!({"kind":"literal","value":"var(--ink)"});
        let gradient = element("gradient@0", "linearGradient", "ramp", vec![stop], vec![]);
        let svg = element("svg@0", "svg", "art", vec![gradient], vec![]);
        let root = element("root@0", "div", "scope", vec![svg], vec![]);
        let mut source = model(root, vec![], vec![]);
        let sheet = dui_css::StylesheetFile::parse(
            "styles/app.css",
            format!(".scope {{ --base:#123456 }} .art {{ --ink:var(--base) }} {extra}"),
        )
        .expect("sheet");
        source.files.push(sm::SourceFile {
            path: "styles/app.css".into(),
            language: sm::Language::Css,
            sha256: "0".repeat(64),
            imports: vec![],
        });
        source.files.sort_by(|a, b| a.path.cmp(&b.path));
        source.built_css_cascade = Some(dui_css::parse_file(&sheet).model);
        let result = expand_with_execution(&source, Some(390.), true);
        let output = nested_target(&result.model, &[0, 0, 0]);
        assert!(
            matches!(&output.props[attr],sm::Expr::Literal{value} if value==expected),
            "{extra}: {:?}",
            output.props[attr]
        );
        assert!(
            matches!(&nested_target(&source,&[0,0,0]).props[attr],sm::Expr::Literal{value} if value=="var(--ink)")
        );
    }
}

#[test]
fn inline_background_color_requires_a_proven_variable_and_winning_longhand() {
    for (name, rules, expected) in [
        (
            "background-color",
            ".card{background-color:#ffffff}",
            Some("#123456"),
        ),
        (
            "background-color",
            ".card{background-color:#abcdef!important}",
            Some("#abcdef"),
        ),
        ("background-color", ".card{--ink:2px}", None),
        ("background-color", ".card{--ink:var(--missing)}", None),
        ("background-color", ".card{--ink:var(--ink)}", None),
        ("background-color", ".card{animation:change 1s}", None),
        (
            "background-color",
            "@supports (unknown:value){.card{background-color:#abcdef!important}}",
            None,
        ),
        ("background", "", None),
    ] {
        let css = format!(
            "@keyframes change{{to{{background-color:#ffffff}}}}.root{{--base:#123456}}.panel{{--ink:var(--base)}}{rules}"
        );
        let inline = json!({"property":"background","value":{"kind":"unresolved","text":"var(--ink)","reason":"CSS custom property depends on the element cascade environment"},
            "from":{"syntax":"inline","text":format!("{name}: var(--ink);"),"location":location()}});
        let card = compiled_variable_case(&css, false, vec![inline]);
        let winner = card
            .style
            .iter()
            .rfind(|d| d.property == sm::StyleProperty::Background && d.when.is_none())
            .expect("background");
        match &winner.value {
            sm::StyleValue::Color { value, .. } => {
                assert_eq!(Some(value.as_str()), expected, "{name} {rules}")
            }
            sm::StyleValue::Unresolved { .. } => assert_eq!(expected, None, "{name} {rules}"),
            other => panic!("unexpected {other:?}"),
        }
    }
}

fn border_image_of(css: &str) -> Option<sm::StyleValue> {
    let panel = keyframe_var_panel(&keyframe_var_source(css));
    panel
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::BorderImage)
        .map(|declaration| declaration.value.clone())
}

#[test]
fn border_image_longhands_compose_into_the_source_winner() {
    // CSS Backgrounds 3 §6: each longhand cascades on its own; a later longhand
    // overrides the shorthand's part and omitted parts reset to their initial values.
    let value = border_image_of(
        ".panel { border-image: linear-gradient(red, blue) 10 fill / 4px / 2px round; \
         border-image-repeat: space }",
    );
    let Some(sm::StyleValue::NineSlice {
        source,
        slice,
        fill,
        width,
        outset,
        repeat,
    }) = value
    else {
        panic!("nine slice: {value:#?}");
    };
    assert!(
        matches!(source, sm::FillPaint::LinearGradient { .. }),
        "{source:#?}"
    );
    assert!(fill);
    assert_eq!(slice.top, sm::NineSliceAmount::Number(10.0));
    let px = |value| {
        sm::NineSliceAmount::Length(sm::Length {
            value,
            unit: sm::LengthUnit::Px,
        })
    };
    assert_eq!(width.left, px(4.0));
    assert_eq!(outset.bottom, px(2.0));
    assert_eq!(
        (repeat.x, repeat.y),
        (sm::NineSliceRepeat::Space, sm::NineSliceRepeat::Space)
    );
}

#[test]
fn a_border_image_source_alone_keeps_initial_parts_and_none_stays_a_keyword() {
    let value =
        border_image_of(".panel { border-image-source: url(frame.png); border-image-slice: 30% }");
    let Some(sm::StyleValue::NineSlice { slice, width, .. }) = value else {
        panic!("nine slice: {value:#?}");
    };
    assert_eq!(
        slice.left,
        sm::NineSliceAmount::Length(sm::Length {
            value: 30.0,
            unit: sm::LengthUnit::Percent
        })
    );
    assert_eq!(width.top, sm::NineSliceAmount::Number(1.0));
    assert!(matches!(
        border_image_of(".panel { border-image: none 10 }"),
        Some(sm::StyleValue::Keyword { value }) if value == "none"
    ));
    // Parts without a source draw nothing and add no value.
    assert_eq!(border_image_of(".panel { border-image-width: 3px }"), None);
}

fn corner_shape_of(css: &str, property: sm::StyleProperty) -> Option<sm::StyleValue> {
    let panel = keyframe_var_panel(&keyframe_var_source(css));
    style_value(&panel, property).cloned()
}

#[test]
fn logical_corner_shapes_name_physical_corners_in_a_proven_writing_mode() {
    // CSS Borders 4: in horizontal-tb, left-to-right, start-start is the top left.
    assert_eq!(
        corner_shape_of(
            ".panel { corner-start-start-shape: bevel }",
            sm::StyleProperty::CornerTopLeftShape
        ),
        Some(sm::StyleValue::Number { value: 0.0 })
    );
    assert_eq!(
        corner_shape_of(
            ".panel { corner-block-end-shape: scoop notch }",
            sm::StyleProperty::CornerBottomRightShape
        ),
        Some(sm::StyleValue::Keyword {
            value: "notch".into()
        })
    );
    // The later declaration wins whichever name it uses.
    assert_eq!(
        corner_shape_of(
            ".panel { corner-start-start-shape: bevel; corner-top-left-shape: squircle }",
            sm::StyleProperty::CornerTopLeftShape
        ),
        Some(sm::StyleValue::Number { value: 2.0 })
    );
}

fn panel_value(css: &str, property: sm::StyleProperty) -> Option<sm::StyleValue> {
    let panel = keyframe_var_panel(&keyframe_var_source(css));
    style_value(&panel, property).cloned()
}

#[test]
fn mask_box_image_longhands_compose_into_the_mask_border() {
    // The shorthand keeps the middle slice; a later longhand replaces its part.
    let value = panel_value(
        ".panel { -webkit-mask-box-image: url(frame.svg) 10 / 4px round; \
         -webkit-mask-box-image-outset: 2px }",
        sm::StyleProperty::MaskBorder,
    );
    let Some(sm::StyleValue::NineSlice {
        slice,
        fill,
        width,
        outset,
        repeat,
        ..
    }) = value
    else {
        panic!("nine slice: {value:#?}");
    };
    assert!(fill);
    assert_eq!(slice.top, sm::NineSliceAmount::Number(10.0));
    let px = |value| {
        sm::NineSliceAmount::Length(sm::Length {
            value,
            unit: sm::LengthUnit::Px,
        })
    };
    assert_eq!(width.left, px(4.0));
    assert_eq!(outset.top, px(2.0));
    assert_eq!(repeat.x, sm::NineSliceRepeat::Round);
    // A source alone takes the reference engine's initials: `0 fill`, width `auto`.
    let value = panel_value(
        ".panel { -webkit-mask-box-image-source: url(frame.svg) }",
        sm::StyleProperty::MaskBorder,
    );
    let Some(sm::StyleValue::NineSlice { fill, width, .. }) = value else {
        panic!("nine slice: {value:#?}");
    };
    assert!(fill);
    assert_eq!(
        width.top,
        sm::NineSliceAmount::Keyword(sm::NineSliceKeyword::Auto)
    );
    // The unprefixed name is not parsed by the reference engine and adds no value.
    assert_eq!(
        panel_value(
            ".panel { mask-border: url(frame.svg) 10 }",
            sm::StyleProperty::MaskBorder
        ),
        None
    );
}

#[test]
fn box_reflect_reaches_the_reflection() {
    let value = panel_value(
        ".panel { -webkit-box-reflect: below 4px linear-gradient(transparent, #000) }",
        sm::StyleProperty::Reflection,
    );
    let Some(sm::StyleValue::Reflection {
        direction,
        offset,
        mask: Some(mask),
    }) = value
    else {
        panic!("reflection: {value:#?}");
    };
    assert_eq!(direction, sm::ReflectionDirection::Below);
    assert_eq!(
        offset,
        sm::Length {
            value: 4.0,
            unit: sm::LengthUnit::Px
        }
    );
    assert!(matches!(
        *mask,
        sm::StyleValue::NineSlice { fill: true, .. }
    ));
}

#[test]
fn an_invalid_box_reflect_leaves_the_earlier_declaration() {
    let below = |css: &str| {
        matches!(
            panel_value(css, sm::StyleProperty::Reflection),
            Some(sm::StyleValue::Reflection {
                direction: sm::ReflectionDirection::Left,
                ..
            })
        )
    };
    for invalid in [
        "none",
        "below 10",
        "below none",
        "below linear-gradient(red, blue)",
    ] {
        assert!(
            below(&format!(
                ".panel {{ -webkit-box-reflect: left 7px }} .panel {{ -webkit-box-reflect: {invalid} }}"
            )),
            "{invalid}"
        );
    }
    assert!(!below(
        ".panel { -webkit-box-reflect: left 7px } .panel { -webkit-box-reflect: right 3px }"
    ));
}

#[test]
fn corner_shorthands_set_the_radius_and_the_shape_of_their_corners() {
    let length = |value| {
        let unit = sm::LengthUnit::Px;
        Some(sm::StyleValue::Length { value, unit })
    };
    let css = ".panel { border-radius: 2px; corner-top: 8px bevel }";
    assert_eq!(
        corner_shape_of(css, sm::StyleProperty::BorderTopRightRadius),
        length(8.0)
    );
    assert_eq!(
        corner_shape_of(css, sm::StyleProperty::BorderBottomRightRadius),
        length(2.0)
    );
    assert_eq!(
        corner_shape_of(css, sm::StyleProperty::CornerTopRightShape),
        Some(sm::StyleValue::Number { value: 0.0 })
    );
    // A shorthand without a shape resets it, and a logical corner names a physical one.
    let css = ".panel { corner-shape: bevel; corner-start-start: 6px }";
    assert_eq!(
        corner_shape_of(css, sm::StyleProperty::BorderTopLeftRadius),
        length(6.0)
    );
    assert_ne!(
        corner_shape_of(css, sm::StyleProperty::CornerTopLeftShape),
        Some(sm::StyleValue::Number { value: 0.0 })
    );
    // In a right-to-left box the start is the right edge (CSS Writing Modes 4 §6).
    let css = "main { direction: rtl } .panel { corner-start-start: 6px bevel }";
    assert_eq!(
        corner_shape_of(css, sm::StyleProperty::BorderTopRightRadius),
        length(6.0)
    );
    assert_eq!(
        corner_shape_of(css, sm::StyleProperty::CornerTopRightShape),
        Some(sm::StyleValue::Number { value: 0.0 })
    );
    assert_eq!(
        corner_shape_of(css, sm::StyleProperty::BorderTopLeftRadius),
        None
    );
}

#[test]
fn a_corner_keeps_the_two_radii_of_its_winning_declaration() {
    let radii = |css: &str| {
        [
            sm::StyleProperty::BorderTopLeftRadius,
            sm::StyleProperty::BorderTopLeftRadiusY,
        ]
        .map(|property| corner_shape_of(css, property))
    };
    let px = |value| {
        let unit = sm::LengthUnit::Px;
        Some(sm::StyleValue::Length { value, unit })
    };
    let two = [px(30.0), px(10.0)];
    assert_eq!(
        radii(".panel { border-radius: 30px 0 / 10px 20px }"),
        two.clone()
    );
    assert_eq!(radii(".panel { border-radius: 30px / 10px }"), two.clone());
    assert_eq!(
        radii(".panel { border-top-left-radius: 30px calc(4px + 6px) }"),
        two
    );
    // A later corner with one radius has it in both directions.
    assert_eq!(
        radii(".panel { border-radius: 30px / 10px; border-top-left-radius: 5px }"),
        [px(5.0), None]
    );
    assert_eq!(
        radii(".panel { border-radius: 5px / 5px }"),
        [px(5.0), None]
    );
}

#[test]
fn the_border_shorthand_resets_the_border_image() {
    // CSS Backgrounds 3 §4.4: `border` resets all five border-image longhands.
    assert!(matches!(
        border_image_of(
            ".panel { border-image: url(f.png) 30 } .panel[data-state=closed] { border: 1px solid red }"
        ),
        Some(sm::StyleValue::Keyword { value }) if value == "none"
    ));
    // A side shorthand does not.
    assert!(matches!(
        border_image_of(
            ".panel { border-image: url(f.png) 30 } .panel[data-state=closed] { border-top: 1px solid red }"
        ),
        Some(sm::StyleValue::NineSlice { .. })
    ));
}

#[test]
fn substituted_border_image_parts_keep_their_values() {
    // A part that comes through var() is typed against its own grammar, never dropped.
    let value = border_image_of(
        ".panel { --a: red; --b: blue; --s: 30; --w: 4px; \
         border-image: linear-gradient(var(--a), var(--b)) 1; \
         border-image-width: var(--w) }",
    );
    let Some(sm::StyleValue::NineSlice { slice, width, .. }) = &value else {
        panic!("nine slice: {value:#?}");
    };
    assert_eq!(slice.top, sm::NineSliceAmount::Number(1.0));
    assert_eq!(
        width.top,
        sm::NineSliceAmount::Length(sm::Length {
            value: 4.0,
            unit: sm::LengthUnit::Px
        })
    );
    let value = border_image_of(
        ".panel { --s: 30; border-image: url(f.png); border-image-slice: var(--s) }",
    );
    let Some(sm::StyleValue::NineSlice { slice, .. }) = &value else {
        panic!("nine slice: {value:#?}");
    };
    assert_eq!(slice.left, sm::NineSliceAmount::Number(30.0));
    // An invalid substitution leaves the whole value unresolved with a reason.
    assert!(matches!(
        border_image_of(
            ".panel { --s: -3; border-image: url(f.png); border-image-slice: var(--s) }"
        ),
        Some(sm::StyleValue::Unresolved { .. })
    ));
}

#[test]
fn an_inherited_border_image_source_never_inherits_the_other_parts() {
    // CSS Backgrounds 3 §6: only the source is inherited; the parts are the child's own.
    let value = border_image_of(
        "main { border-image: url(f.png) 30 / 10px round } \
         .panel { border-image-source: inherit; border-image-slice: 5 }",
    );
    match &value {
        Some(sm::StyleValue::NineSlice {
            slice,
            width,
            repeat,
            ..
        }) => {
            assert_eq!(slice.top, sm::NineSliceAmount::Number(5.0));
            assert_eq!(width.top, sm::NineSliceAmount::Number(1.0));
            assert_eq!(repeat.x, sm::NineSliceRepeat::Stretch);
        }
        Some(sm::StyleValue::Unresolved { .. }) => {}
        other => panic!("the parent's parts leaked: {other:#?}"),
    }
    // `border-image: inherit` inherits the whole value.
    let whole = border_image_of(
        "main { border-image: url(f.png) 30 / 10px round } .panel { border-image: inherit }",
    );
    let Some(sm::StyleValue::NineSlice { slice, .. }) = &whole else {
        panic!("inherited nine slice: {whole:#?}");
    };
    assert_eq!(slice.top, sm::NineSliceAmount::Number(30.0));
}

#[test]
fn an_animated_border_image_part_invalidates_the_composed_value() {
    let value = border_image_of(
        "@keyframes grow { to { border-image-width: 20px } } \
         .panel { border-image: url(f.png) 30 / 4px; animation: grow 1s forwards }",
    );
    assert!(
        matches!(&value, Some(sm::StyleValue::Unresolved { reason, .. })
            if reason == "CSS animation keyframe effects are not part of the cascade proof"),
        "{value:#?}"
    );
}

#[test]
fn a_physical_corner_shape_needs_no_writing_mode_without_logical_competitors() {
    assert_eq!(
        corner_shape_of(
            "main { direction: rtl } .panel { corner-top-left-shape: bevel }",
            sm::StyleProperty::CornerTopLeftShape
        ),
        Some(sm::StyleValue::Number { value: 0.0 })
    );
    // The proven right-to-left mode maps the logical competitor to the top right.
    // Chrome: corner-top-left-shape superellipse(0), corner-top-right-shape superellipse(-1).
    let competing = "main { direction: rtl } .panel { corner-top-left-shape: bevel; corner-start-start-shape: scoop }";
    assert_eq!(
        corner_shape_of(competing, sm::StyleProperty::CornerTopLeftShape),
        Some(sm::StyleValue::Number { value: 0.0 })
    );
    assert_eq!(
        corner_shape_of(competing, sm::StyleProperty::CornerTopRightShape),
        Some(sm::StyleValue::Number { value: -1.0 })
    );
}

#[test]
fn a_substituted_box_reflect_without_its_shape_computes_to_none() {
    assert_eq!(
        panel_value(
            ":root { --r: below 10 } .panel { -webkit-box-reflect: var(--r) }",
            sm::StyleProperty::Reflection
        ),
        Some(sm::StyleValue::Keyword {
            value: "none".into()
        })
    );
    assert!(matches!(
        panel_value(
            ":root { --r: right 3px } .panel { -webkit-box-reflect: var(--r) }",
            sm::StyleProperty::Reflection
        ),
        Some(sm::StyleValue::Reflection {
            direction: sm::ReflectionDirection::Right,
            ..
        })
    ));
}

#[test]
fn substituted_nine_slice_parts_keep_their_slice_width_and_repeat() {
    for (css, property) in [
        (
            ":root { --img: linear-gradient(red, blue) } .panel { -webkit-mask-box-image: var(--img) 10 / 4px round }",
            sm::StyleProperty::MaskBorder,
        ),
        (
            ":root { --img: linear-gradient(red, blue) } .panel { border-image: var(--img) 10 / 4px round }",
            sm::StyleProperty::BorderImage,
        ),
    ] {
        let value = panel_value(css, property);
        let Some(sm::StyleValue::NineSlice {
            slice,
            width,
            repeat,
            ..
        }) = &value
        else {
            panic!("nine slice for {css}: {value:#?}");
        };
        assert_eq!(slice.top, sm::NineSliceAmount::Number(10.0), "{css}");
        assert_eq!(
            width.top,
            sm::NineSliceAmount::Length(sm::Length {
                value: 4.0,
                unit: sm::LengthUnit::Px
            }),
            "{css}"
        );
        assert_eq!(repeat.x, sm::NineSliceRepeat::Round, "{css}");
    }
    for (css, property) in [
        (
            ":root { --s: 10 } .panel { -webkit-mask-box-image: url(f.png); -webkit-mask-box-image-slice: var(--s) }",
            sm::StyleProperty::MaskBorder,
        ),
        (
            ":root { --s: 10 } .panel { border-image: url(f.png); border-image-slice: var(--s) }",
            sm::StyleProperty::BorderImage,
        ),
    ] {
        let value = panel_value(css, property);
        let Some(sm::StyleValue::NineSlice { slice, .. }) = &value else {
            panic!("nine slice for {css}: {value:#?}");
        };
        assert_eq!(slice.top, sm::NineSliceAmount::Number(10.0), "{css}");
    }
}

/// The panel with an inline style, as a style object without an order, or as an executed
/// element, which also keeps its style text.
fn inline_panel(css: &str, inline: &str, executed: bool) -> sm::Element {
    let mut source = keyframe_var_source(css);
    let sm::Node::Element(root) = &mut source.components[0].root else {
        panic!("root");
    };
    let sm::Node::Element(panel) = &mut root.children[0] else {
        panic!("panel");
    };
    let properties: serde_json::Map<String, Value> = dui_css::split_declarations(inline)
        .into_iter()
        .filter_map(|piece| piece.split_once(':'))
        .map(|(name, value)| {
            let mut upper = false;
            let mut key = String::new();
            for c in name.trim().chars() {
                match (c, upper) {
                    ('-', _) => upper = true,
                    (c, true) => {
                        key.push(c.to_ascii_uppercase());
                        upper = false;
                    }
                    (c, false) => key.push(c),
                }
            }
            (key, json!({"kind":"literal","value":value.trim()}))
        })
        .collect();
    let style = json!({"kind":"object","properties":properties});
    panel.props.insert(
        "style".into(),
        serde_json::from_value(style).expect("style object"),
    );
    if executed {
        panel.props.insert(
            "data-dui-execution-inline-style".into(),
            serde_json::from_value(json!({"kind":"literal","value":inline})).expect("style text"),
        );
    }
    keyframe_var_panel(&source)
}

#[test]
fn an_inline_transform_property_leaves_the_others_to_the_stylesheet() {
    // Chrome 161: each of the four properties cascades on its own. Paint order is the
    // reverse of `translate rotate scale transform`.
    let css = ".panel { transform: translate(7px, 3px); scale: 2 }";
    let important = ".panel { transform: translate(7px, 3px); scale: 3 !important }";
    let translate = |x: i32, y: i32| json!({"translate":{"x":{"value":x,"unit":"px"},"y":{"value":y,"unit":"px"}}});
    let scale = |value: i32| json!({"scale":{"x":value,"y":value}});
    for (css, inline, expected) in [
        (
            css,
            "rotate: 30deg",
            vec![translate(7, 3), scale(2), json!({"rotate":{"degrees":30}})],
        ),
        (css, "transform: none", vec![scale(2)]),
        (css, "scale: none", vec![translate(7, 3)]),
        (css, "transform: none; scale: none", vec![]),
        // Unitless lengths are invalid in CSS, so the rule applies.
        (
            css,
            "transform: translate(10, 20)",
            vec![translate(7, 3), scale(2)],
        ),
        (
            css,
            "transform: translateX(4px)",
            vec![translate(4, 0), scale(2)],
        ),
        (important, "scale: 1.5", vec![translate(7, 3), scale(3)]),
        (
            css,
            "transform: revert-layer",
            vec![translate(7, 3), scale(2)],
        ),
        (css, "transform: initial", vec![scale(2)]),
        ("", "transform: none", vec![]),
        (
            "",
            "transform: rotate(45deg)",
            vec![json!({"rotate":{"degrees":45}})],
        ),
        (
            "",
            "transform: translate(-50%, 10px)",
            vec![
                json!({"translate":{"x":{"value":-50,"unit":"percent"},"y":{"value":10,"unit":"px"}}}),
            ],
        ),
        ("", "translate: 5px 6px", vec![translate(5, 6)]),
    ] {
        for executed in [false, true] {
            let panel = inline_panel(css, inline, executed);
            let value = style_value(&panel, sm::StyleProperty::Transform)
                .map(|value| serde_json::to_value(value).expect("json"));
            let expected = (!expected.is_empty())
                .then(|| json!({"kind":"transforms","operations":expected.clone()}));
            assert_eq!(value, expected, "{css} | {inline} | {executed}");
            assert_eq!(
                panel
                    .style
                    .iter()
                    .filter(|d| d.property == sm::StyleProperty::Transform)
                    .count(),
                usize::from(expected.is_some())
            );
        }
    }
    // The style text of an executed element is CSS, so its importance counts.
    let panel = inline_panel(
        css,
        "transform: translateX(4px) !important; transform: translateX(9px); scale: none",
        true,
    );
    let Some(sm::StyleValue::Transforms { operations }) =
        style_value(&panel, sm::StyleProperty::Transform)
    else {
        panic!("{panel:#?}");
    };
    assert_eq!(
        serde_json::to_value(operations).expect("json"),
        json!([translate(4, 0)])
    );
    // A keyframe effect on the rule's part is not proven.
    let panel = inline_panel(
        "@keyframes k { to { transform: none } } \
         .panel { transform: translate(7px, 3px); animation: k 1s forwards }",
        "rotate: 30deg",
        true,
    );
    assert!(matches!(
        style_value(&panel, sm::StyleProperty::Transform),
        Some(sm::StyleValue::Unresolved { .. })
    ));
}

/// Slice top, width top and horizontal repeat of the border image; `none` as `None`.
fn inline_border_image(css: &str, inline: &str, executed: bool) -> Option<Value> {
    let panel = inline_panel(css, inline, executed);
    let values: Vec<_> = panel
        .style
        .iter()
        .filter(|d| d.property == sm::StyleProperty::BorderImage)
        .collect();
    assert!(values.len() < 2, "{css} | {inline}: {values:#?}");
    if values.is_empty() {
        return None;
    }
    let mut value = serde_json::to_value(&values[0].value).expect("json");
    match value["kind"].as_str() {
        Some("nineSlice") => Some(json!([
            value["source"]["stops"][0]["color"].take(),
            value["slice"]["top"].take(),
            value["width"]["top"].take(),
            value["repeat"]["x"].take()
        ])),
        Some("keyword") => None,
        _ => Some(value["reason"].take()),
    }
}

#[test]
fn an_inline_border_image_part_leaves_the_others_to_the_stylesheet() {
    // Chrome 161 computed values.
    let class = ".panel { border: 10px solid gray; \
                 border-image: linear-gradient(red, blue) 30 / 5px round }";
    let important = ".panel { border-image-slice: 5 !important }";
    let px = json!({"value":5,"unit":"px"});
    for (css, inline, expected) in [
        (
            class,
            "border-image-slice: 10",
            Some(json!(["#ff0000", 10, px, "round"])),
        ),
        (
            class,
            "border-image-source: linear-gradient(green, green)",
            Some(json!(["#008000", 30, px, "round"])),
        ),
        (
            important,
            "border-image: linear-gradient(red, blue) 1",
            Some(json!(["#ff0000", 5, 1, "stretch"])),
        ),
        (class, "border: 4px solid red", None),
        (
            class,
            "border-image-width: initial",
            Some(json!(["#ff0000", 30, 1, "round"])),
        ),
        (
            class,
            "border-image-slice: -3",
            Some(json!(["#ff0000", 30, px, "round"])),
        ),
    ] {
        for executed in [false, true] {
            assert_eq!(
                inline_border_image(css, inline, executed),
                expected,
                "{css} | {inline} | {executed}"
            );
        }
    }
    // A keyframe can still replace a part.
    assert_eq!(
        inline_border_image(
            "@keyframes g { to { border-image-width: 20px } } .panel { animation: g 1s forwards }",
            "border-image: linear-gradient(red, blue) 1",
            true
        ),
        Some(json!(
            "CSS animation keyframe effects are not part of the cascade proof"
        ))
    );
}

#[test]
fn inline_border_and_border_image_need_their_order() {
    // CSS Backgrounds 3 §4.4: `border` resets a border image that comes before it.
    let image_first = "border-image: linear-gradient(red, blue) 1; border: 4px solid red";
    let border_first = "border: 4px solid red; border-image: linear-gradient(red, blue) 1";
    let image = Some(json!(["#ff0000", 1, 1, "stretch"]));
    assert_eq!(inline_border_image("", image_first, true), None);
    assert_eq!(inline_border_image("", border_first, true), image);
    for inline in [image_first, border_first] {
        assert_eq!(
            inline_border_image("", inline, false),
            Some(json!(dui_css::border_image::UNORDERED_SHORTHAND))
        );
    }
    // An object literal tells the order through its source positions.
    for (image_at, border_at, expected) in [(1, 9, None), (9, 1, image)] {
        let mut source = keyframe_var_source("");
        let sm::Node::Element(root) = &mut source.components[0].root else {
            panic!("root");
        };
        let sm::Node::Element(panel) = &mut root.children[0] else {
            panic!("panel");
        };
        panel.props.insert(
            "style".into(),
            serde_json::from_value(json!({"kind":"object","properties":{
                "border":{"kind":"literal","value":"4px solid red"},
                "borderImage":{"kind":"literal","value":"linear-gradient(red, blue) 1"}
            }}))
            .expect("style"),
        );
        for (text, start) in [
            ("borderImage: 'linear-gradient(red, blue) 1'", image_at),
            ("border: '4px solid red'", border_at),
        ] {
            let mut at: sm::Location = serde_json::from_value(location()).expect("location");
            (at.start, at.end) = (start, start + 1);
            panel.unresolved_style.push(sm::UnresolvedStyle {
                css_property: None,
                syntax: sm::StyleSyntax::Inline,
                text: text.into(),
                reason: "Unsupported style syntax".into(),
                location: at,
            });
        }
        let panel = keyframe_var_panel(&source);
        let value = style_value(&panel, sm::StyleProperty::BorderImage);
        assert_eq!(
            matches!(value, Some(sm::StyleValue::NineSlice { .. })),
            expected.is_some(),
            "{value:#?}"
        );
        assert!(!matches!(value, Some(sm::StyleValue::Unresolved { .. })));
    }
}

#[test]
fn an_animated_part_invalidates_an_inherited_border_image() {
    // Chrome 161 computes a width of 20px here, not the 4px of the parent.
    let value = border_image_of(
        "@keyframes grow { to { border-image-width: 20px } } \
         main { border-image: linear-gradient(red, blue) 30 / 4px round } \
         .panel { border-image: inherit; animation: grow 1ms forwards }",
    );
    assert!(
        matches!(&value, Some(sm::StyleValue::Unresolved { reason, .. })
            if reason == "CSS animation keyframe effects are not part of the cascade proof"),
        "{value:#?}"
    );
}

#[test]
fn a_logical_corner_in_an_unordered_object_leaves_every_corner_open() {
    // Chrome 161: the later of the two wins, scoop or bevel.
    let logical_last = "corner-top-left-shape: bevel; corner-start-start-shape: scoop";
    let logical_first = "corner-start-start-shape: scoop; corner-top-left-shape: bevel";
    let corner = |inline, executed| {
        style_value(
            &inline_panel("", inline, executed),
            sm::StyleProperty::CornerTopLeftShape,
        )
        .cloned()
    };
    for (inline, executed) in [
        (logical_last, false),
        (logical_first, false),
        (logical_last, true),
    ] {
        let value = corner(inline, executed);
        assert!(
            matches!(&value, Some(sm::StyleValue::Unresolved { reason, .. })
                if reason.contains("writing mode")),
            "{inline} {executed}: {value:#?}"
        );
    }
    assert_eq!(
        corner(logical_first, true),
        Some(sm::StyleValue::Number { value: 0.0 })
    );
}

/// The path text and distance the panel ends with, and whether its transform has a slot for
/// the offset transform.
fn motion_of(panel: &sm::Element) -> (Option<String>, Option<f64>, bool) {
    let path = style_value(panel, sm::StyleProperty::OffsetPath)
        .map(|value| serde_json::to_string(value).expect("json"));
    let distance = match style_value(panel, sm::StyleProperty::OffsetDistance) {
        Some(sm::StyleValue::Length { value, .. }) => Some(*value),
        _ => None,
    };
    let slot = matches!(
        style_value(panel, sm::StyleProperty::Transform),
        Some(sm::StyleValue::Transforms { operations })
            if operations
                .iter()
                .any(|operation| matches!(operation, sm::TransformOperation::Offset(_)))
    );
    (path, distance, slot)
}

#[test]
fn the_offset_shorthand_sets_and_resets_its_longhands() {
    // Chrome 161 computed values (Motion Path 1 §2.6).
    let no_path = |path: &Option<String>| path.as_deref().is_none_or(|path| path.contains("none"));
    let old = "offset-path: path(\"M0 0 L100 0\"); offset-distance: 40%";
    let transform = "transform: translateX(4px)";
    let as_rule = |css: &str| keyframe_var_panel(&keyframe_var_source(css));
    for panel in [
        as_rule(&format!(".panel {{ {transform}; {old}; offset: none }}")),
        inline_panel("", &format!("{transform}; {old}; offset: none"), true),
        inline_panel(
            &format!(".panel {{ {transform}; {old} }}"),
            "offset: none",
            true,
        ),
    ] {
        let (path, distance, slot) = motion_of(&panel);
        assert!(no_path(&path), "{path:?}");
        assert_eq!((distance.unwrap_or(0.0), slot), (0.0, false), "{panel:#?}");
        assert!(
            !panel.unresolved_style.iter().any(|issue| {
                issue
                    .css_property
                    .as_deref()
                    .is_some_and(|name| name.starts_with("offset"))
            }),
            "{:#?}",
            panel.unresolved_style
        );
    }
    let new = "offset: path(\"M0 0 L50 0\") 10%";
    for panel in [
        as_rule(&format!(".panel {{ {transform}; {old}; {new} }}")),
        inline_panel("", &format!("{transform}; {old}; {new}"), true),
        inline_panel(&format!(".panel {{ {transform}; {old} }}"), new, true),
        inline_panel(&format!(".panel {{ {transform} }}"), new, false),
    ] {
        let (path, distance, slot) = motion_of(&panel);
        let path = path.expect("path");
        assert!(path.contains("50") && !path.contains("100"), "{path}");
        assert_eq!((distance, slot), (Some(10.0), true));
    }
    // A shorthand without a distance resets it.
    let (path, distance, _) = motion_of(&as_rule(&format!(
        ".panel {{ {old}; offset: path(\"M0 0 L50 0\") }}"
    )));
    assert!(path.is_some());
    assert_eq!(distance.unwrap_or(0.0), 0.0);
}

#[test]
fn an_invalid_svg_transform_attribute_is_no_declaration() {
    // Chrome 161: `translate(10px, 5px)` is not in the attribute grammar, and CSS syntax is
    // the only one of the property. The rule applies, or nothing does.
    let transform = |css: &str, attribute: &str| {
        let mut source = keyframe_var_source(css);
        let sm::Node::Element(root) = &mut source.components[0].root else {
            panic!("root");
        };
        let sm::Node::Element(panel) = &mut root.children[0] else {
            panic!("panel");
        };
        let mut shape = panel.clone();
        shape.id = "shape@0".into();
        shape.tag = "rect".into();
        shape.props.insert(
            "transform".into(),
            serde_json::from_value(json!({"kind":"literal","value":attribute})).expect("attribute"),
        );
        panel.tag = "svg".into();
        panel.props.remove("className");
        panel.children = vec![sm::Node::Element(shape)];
        let svg = keyframe_var_panel(&source);
        let sm::Node::Element(shape) = &svg.children[0] else {
            panic!("shape");
        };
        style_value(shape, sm::StyleProperty::Transform)
            .map(|value| serde_json::to_value(value).expect("json")["operations"].clone())
    };
    let translate = |x: i32, y: i32| json!([{"translate":{"x":{"value":x,"unit":"px"},"y":{"value":y,"unit":"px"}}}]);
    for invalid in ["translate(10px, 5px)", "rotate(45deg)", "bogus", "none"] {
        assert_eq!(transform("", invalid), None, "{invalid}");
        assert_eq!(
            transform(".panel { transform: translate(7px, 3px) }", invalid),
            Some(translate(7, 3)),
            "{invalid}"
        );
    }
    assert_eq!(transform("", "translate(10 5)"), Some(translate(10, 5)));
}

#[test]
fn a_keyframe_endpoint_with_depth_is_not_a_valid_model() {
    // A z offset needs the perspective of an ancestor, so it is no flat endpoint.
    let mut source = keyframe_var_source(
        "@keyframes k { from { transform: translate(1px, 2px) } to { transform: translate(3px, 4px) } }",
    );
    sm::validate(&source).expect("flat endpoints");
    let depth = Some(sm::Length {
        value: 5.0,
        unit: sm::LengthUnit::Px,
    });
    for start in [true, false] {
        let saved = source.clone();
        let frames = &mut source
            .built_css_cascade
            .as_mut()
            .expect("cascade")
            .keyframes[0];
        let axes = if start {
            &mut frames.unconditional_start_translation
        } else {
            &mut frames.unconditional_end_translation
        };
        axes.as_mut().expect("endpoint").z = depth.clone();
        assert!(sm::validate(&source).is_err(), "start: {start}");
        source = saved;
    }
}

#[test]
fn first_letter_and_first_line_rules_become_style_boxes_with_only_the_properties_that_apply() {
    let css = r#"
      .glyph::first-letter { font-size: 20px; color: red; padding: 2px; width: 50px; position: absolute }
      .glyph::first-line { color: blue; margin-left: 4px }"#;
    let host = generated_panel(&css.replace(".glyph", ".panel"));
    let boxes = host.generated_boxes.expect("typographic boxes");
    assert!(boxes.before.is_none() && boxes.after.is_none());
    let Some(sm::Node::Element(letter)) = boxes.first_letter else {
        panic!("first letter box");
    };
    assert_eq!(letter.tag, sm::GENERATED_FIRST_LETTER_TAG);
    assert_eq!(letter.id, format!("{}::first-letter", host.id));
    assert!(letter.children.is_empty());
    assert_eq!(
        px(style_value(&letter, sm::StyleProperty::FontSize).cloned()),
        Some(20.)
    );
    assert!(style_value(&letter, sm::StyleProperty::PaddingTop).is_some());
    // CSS Pseudo-Elements 4 §2.3.2: sizing and positioning do not apply.
    assert!(style_value(&letter, sm::StyleProperty::Width).is_none());
    assert!(style_value(&letter, sm::StyleProperty::Position).is_none());
    let Some(sm::Node::Element(line)) = boxes.first_line else {
        panic!("first line box");
    };
    assert_eq!(line.tag, sm::GENERATED_FIRST_LINE_TAG);
    assert!(style_value(&line, sm::StyleProperty::Color).is_some());
    // Box edges apply to the first letter only.
    assert!(style_value(&line, sm::StyleProperty::MarginStart).is_none());
    // Without a rule there is no box.
    assert!(
        generated_panel(".panel { color: red }")
            .generated_boxes
            .is_none()
    );
}

#[test]
fn a_text_clipped_drop_cap_keeps_its_clip_and_visibility() {
    // Chrome 160: getComputedStyle(p, '::first-letter') reports backgroundClip `text` and
    // the gradient fills the letter H; visibility: hidden hides it.
    let css = ".panel::first-letter { font-size: 30px; background: linear-gradient(red, blue); \
        -webkit-background-clip: text; color: transparent; visibility: hidden }";
    let host = generated_panel(css);
    let Some(sm::Node::Element(letter)) = host.generated_boxes.and_then(|boxes| boxes.first_letter)
    else {
        panic!("first letter box");
    };
    assert!(style_value(&letter, sm::StyleProperty::BackgroundClip).is_some());
    assert!(style_value(&letter, sm::StyleProperty::Visibility).is_some());
    assert!(style_value(&letter, sm::StyleProperty::FillLayers).is_some());
}

#[test]
fn a_first_line_keeps_only_the_unresolved_values_that_apply_to_it() {
    let host = generated_panel(
        ".panel::first-line { color: env(project-color); width: env(project-width) }",
    );
    let Some(sm::Node::Element(line)) = host.generated_boxes.and_then(|boxes| boxes.first_line)
    else {
        panic!("first line box");
    };
    let unresolved = |name: &str, property: sm::StyleProperty| {
        line.unresolved_style
            .iter()
            .any(|style| style.css_property.as_deref() == Some(name))
            || line.style.iter().any(|declaration| {
                declaration.property == property
                    && matches!(declaration.value, sm::StyleValue::Unresolved { .. })
            })
    };
    assert!(unresolved("color", sm::StyleProperty::Color), "{line:#?}");
    assert!(!unresolved("width", sm::StyleProperty::Width), "{line:#?}");
}

#[test]
fn url_content_becomes_an_image_box_inside_the_generated_box() {
    let css = r#".glyph::before { content: url(images/dot.png) " x" }"#;
    let before = generated_side(css, true).expect("before box");
    let [sm::Node::Element(image), sm::Node::Text(_)] = before.children.as_slice() else {
        panic!("image then text: {:?}", before.children);
    };
    assert_eq!(image.tag, "img");
    assert_eq!(image.id, format!("{}/image-0", before.id));
    let Some(sm::Expr::Literal { value }) = image.props.get("src") else {
        panic!("src: {:?}", image.props);
    };
    assert!(
        value
            .as_str()
            .is_some_and(|src| src.ends_with("images/dot.png")),
        "{value}"
    );
    assert_eq!(generated_box_text(&before), " x");
    // A gradient is valid content the model cannot carry: the box is left out.
    let host = generated_icon(
        ".glyph::before { content: linear-gradient(red, blue) }",
        390.,
    );
    assert!(host.generated_boxes.is_none());
    assert!(
        host.unresolved_style
            .iter()
            .any(|style| style.css_property.as_deref() == Some("content"))
    );
}

/// The `div.panel` host of `generated_source`, after expansion.
fn generated_panel(css: &str) -> sm::Element {
    let expanded = expand(&generated_source(css), Some(390.)).model;
    let sm::Node::Element(root) = &expanded.components[0].root else {
        panic!("root");
    };
    root.clone()
}

#[test]
fn first_letters_and_first_lines_exist_only_on_block_containers() {
    // Chrome 160 enlarges the first letter of a block, a floated span and a flex item, and
    // leaves an inline span and a flex or grid host alone.
    let letter = ".glyph::first-letter { font-size: 30px } .glyph::first-line { color: red }";
    let boxes = |host: &sm::Element| {
        host.generated_boxes
            .as_ref()
            .map(|boxes| (boxes.first_letter.is_some(), boxes.first_line.is_some()))
    };
    let inline = generated_icon(letter, 390.);
    assert_eq!(boxes(&inline), None);
    let floated = generated_icon(&format!("{letter} .glyph {{ float: left }}"), 390.);
    assert_eq!(boxes(&floated), Some((true, true)));
    let item = generated_icon(&format!("{letter} .panel {{ display: flex }}"), 390.);
    assert_eq!(boxes(&item), Some((true, true)));
    let block = generated_icon(
        &format!("{letter} .glyph {{ display: inline-block }}"),
        390.,
    );
    assert_eq!(boxes(&block), Some((true, true)));
    let host = letter.replace(".glyph", ".panel");
    assert_eq!(boxes(&generated_panel(&host)), Some((true, true)));
    for display in ["flex", "grid", "inline", "contents"] {
        let panel = generated_panel(&format!("{host} .panel {{ display: {display} }}"));
        assert_eq!(boxes(&panel), None, "{display}");
    }
    // A display the model cannot carry is reported, not guessed.
    let unknown = generated_panel(&format!("{host} .panel {{ display: -webkit-box }}"));
    assert_eq!(boxes(&unknown), None);
    assert!(
        unknown
            .unresolved_style
            .iter()
            .any(|style| style.reason.contains("block container")),
        "{:#?}",
        unknown.unresolved_style
    );
}

/// An inherited copy of a vector style records that it is inherited, so a drawing can leave
/// it to the instance a `use` makes (SVG 2 §5.6.2). Other inherited copies stay unmarked.
#[test]
fn inherited_vector_styles_record_their_inheritance() {
    let inline = |property: &str, value: Value| {
        json!({"property": property, "value": value,
               "from": {"syntax": "inline", "text": property, "location": location()}})
    };
    let path = element("path", "path", "", vec![], vec![]);
    let root = element(
        "svg",
        "svg",
        "",
        vec![path],
        vec![
            inline("fillPaint", json!({"kind": "keyword", "value": "none"})),
            inline("color", json!({"kind": "color", "value": "#ff0000"})),
        ],
    );
    let unrelated = width_rule("r1", json!({"compounds":[class(&["unrelated"])]}), 1, 10.0);
    let expanded = expand(&model(root, vec![unrelated], vec![]), Some(390.0));
    let path = target(&expanded.model);
    let provenance = |property| {
        path.style
            .iter()
            .find(|declaration| declaration.property == property)
            .map(|declaration| declaration.provenance)
    };
    assert_eq!(
        provenance(sm::StyleProperty::FillPaint),
        Some(Some(sm::StyleDeclarationProvenance::Inherited))
    );
    assert_eq!(provenance(sm::StyleProperty::Color), Some(None));
}

#[test]
fn an_inline_mask_box_image_part_leaves_the_others_to_the_stylesheet() {
    // Each -webkit-mask-box-image longhand cascades on its own (CSS Cascade 5 §6).
    let class = ".panel { -webkit-mask-box-image: linear-gradient(red, blue) 30 / 5px round }";
    let part = |inline: &str, executed: bool| {
        let panel = inline_panel(class, inline, executed);
        let values: Vec<_> = panel
            .style
            .iter()
            .filter(|d| d.property == sm::StyleProperty::MaskBorder)
            .collect();
        assert_eq!(values.len(), 1, "{inline}: {values:#?}");
        let sm::StyleValue::NineSlice {
            slice,
            width,
            repeat,
            ..
        } = &values[0].value
        else {
            panic!("{inline}: {:#?}", values[0].value);
        };
        (slice.top.clone(), width.top.clone(), repeat.x)
    };
    let px = sm::NineSliceAmount::Length(sm::Length {
        value: 5.0,
        unit: sm::LengthUnit::Px,
    });
    for executed in [false, true] {
        assert_eq!(
            part("-webkit-mask-box-image-slice: 10", executed),
            (
                sm::NineSliceAmount::Number(10.0),
                px.clone(),
                sm::NineSliceRepeat::Round
            )
        );
        assert_eq!(
            part("-webkit-mask-box-image-repeat: space", executed),
            (
                sm::NineSliceAmount::Number(30.0),
                px.clone(),
                sm::NineSliceRepeat::Space
            )
        );
    }
}
