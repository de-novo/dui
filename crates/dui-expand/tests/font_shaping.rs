use dui_core::source_model as sm;
use dui_expand::{ExpandOptions, InputValues, MediaEnvironment, Viewport, expand_model};
use serde_json::{Value, json};

fn location() -> Value {
    json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1})
}

fn source_location() -> sm::Location {
    sm::Location {
        file: "src/test.tsx".into(),
        line: 1,
        column: 1,
        start: 0,
        end: 1,
    }
}

fn style_source(text: &str) -> sm::StyleSource {
    sm::StyleSource {
        syntax: sm::StyleSyntax::Stylesheet,
        text: text.into(),
        location: source_location(),
    }
}

fn element(id: &str, tag: &str, class: &str, children: Vec<Value>) -> Value {
    json!({
        "kind":"element","id":id,"tag":tag,
        "props":{"className":{"kind":"literal","value":class}},
        "style":[],"children":children,"location":location(),
    })
}

fn text(id: &str, value: &str) -> Value {
    json!({"kind":"text","id":id,"parts":[{"kind":"literal","value":value}],"location":location()})
}

fn class(classes: &[&str]) -> Value {
    json!({"classes":classes})
}

fn declaration_json(name: &str, raw: &str, important: bool) -> Value {
    let expanded = dui_css::expand_declaration(name, raw, important, style_source(raw));
    let longhands: Vec<Value> = expanded
        .longhands
        .iter()
        .map(|longhand| {
            json!({
                "cssProperty": longhand.css_property,
                "value": serde_json::to_value(&longhand.value).expect("longhand value"),
            })
        })
        .collect();
    let resets: Vec<Value> = expanded
        .omitted_longhand_resets
        .iter()
        .map(|longhand| {
            json!({
                "cssProperty": longhand.css_property,
                "value": serde_json::to_value(&longhand.value).expect("reset value"),
            })
        })
        .collect();
    json!({
        "cssProperty": name,
        "important": important,
        "longhands": longhands,
        "omittedLonghandResets": resets,
        "from": {"syntax":"stylesheet","text":format!("{name}: {raw}"),"location":location()},
    })
}

fn rule(id: &str, class_name: &str, order: u32, declarations: &[(&str, &str)]) -> Value {
    json!({
        "id":id,
        "selector":format!(".{class_name}"),
        "selectorAst":{"compounds":[class(&[class_name])]},
        "specificity":[0,1,0],
        "sourceOrder":order,
        "important":false,
        "declarations":declarations.iter().map(|(name, raw)| declaration_json(name, raw, false)).collect::<Vec<_>>(),
    })
}

fn model(root: Value, rules: Vec<Value>) -> sm::SourceModel {
    let rule_ids: Vec<Value> = rules.iter().map(|rule| rule["id"].clone()).collect();
    serde_json::from_value(json!({
        "schemaVersion":1,"extractor":{"name":"dui-lang-typescript","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "components":[{"id":"root","name":"root","location":location(),"root":root}],
        "builtCssCascade":{"version":1,"layers":[],"rules":rules,"keyframes":[],
            "candidateSets":[{"id":"c000001","ruleIds":rule_ids}],
            "matchLimits":[]},
    }))
    .expect("test model")
}

fn expand(source: &sm::SourceModel) -> dui_expand::ExpandedModel {
    expand_model(
        source,
        &ExpandOptions {
            component: "root".into(),
            values: InputValues::default(),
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
    .expect("expansion")
}

fn find_element<'a>(node: &'a sm::Node, tag: &str) -> Option<&'a sm::Element> {
    if let sm::Node::Element(element) = node
        && element.tag == tag
    {
        return Some(element);
    }
    node.children()
        .iter()
        .find_map(|child| find_element(child, tag))
}

fn features(element: &sm::Element) -> Option<Vec<(String, u32)>> {
    element
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FontFeatures)
        .map(|declaration| match &declaration.value {
            sm::StyleValue::FontFeatures { settings } => settings
                .iter()
                .map(|setting| (setting.tag.clone(), setting.value))
                .collect(),
            other => panic!("expected typed font features, got {other:?}"),
        })
}

type UnresolvedFeatures = (String, Option<Vec<(String, u32)>>);

fn unresolved_features(element: &sm::Element) -> Option<UnresolvedFeatures> {
    element
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FontFeatures)
        .and_then(|declaration| match &declaration.value {
            sm::StyleValue::Unresolved {
                reason, refinement, ..
            } => Some((
                reason.clone(),
                refinement.as_deref().map(|value| match value {
                    sm::StyleValue::FontFeatures { settings } => settings
                        .iter()
                        .map(|setting| (setting.tag.clone(), setting.value))
                        .collect(),
                    other => panic!("expected feature refinement, got {other:?}"),
                }),
            )),
            _ => None,
        })
}

fn axes(element: &sm::Element) -> Option<Vec<(String, f64, sm::FontVariationAxisOrigin)>> {
    element
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FontVariationAxes)
        .map(|declaration| match &declaration.value {
            sm::StyleValue::FontVariationAxes { axes } => axes
                .iter()
                .map(|axis| (axis.tag.clone(), axis.value, axis.origin))
                .collect(),
            other => panic!("expected typed variation axes, got {other:?}"),
        })
}

fn axis(element: &sm::Element, tag: &str) -> Option<(f64, sm::FontVariationAxisOrigin)> {
    axes(element).and_then(|axes| {
        axes.into_iter()
            .find(|(axis_tag, _, _)| axis_tag == tag)
            .map(|(_, value, origin)| (value, origin))
    })
}

fn expanded_target(root: Value, rules: Vec<Value>, tag: &str) -> sm::Element {
    let source = model(root, rules);
    let expanded = expand(&source);
    find_element(&expanded.model.components[0].root, tag)
        .unwrap_or_else(|| {
            panic!(
                "element {tag}; tree: {}",
                serde_json::to_string_pretty(&expanded.model.components[0].root)
                    .unwrap_or_default()
                    .chars()
                    .take(2000)
                    .collect::<String>()
            )
        })
        .clone()
}

#[test]
fn feature_settings_rule_produces_typed_feature_map() {
    let target = expanded_target(
        element(
            "root@0",
            "section",
            "shell",
            vec![element("n@0", "span", "nums", vec![])],
        ),
        vec![rule(
            "r1",
            "nums",
            1,
            &[("font-feature-settings", "\"tnum\"")],
        )],
        "span",
    );
    assert_eq!(
        features(&target),
        Some(vec![("tnum".to_owned(), 1)]),
        "font-feature-settings must compose into the union feature map"
    );
    assert!(
        target
            .unmodeled_style
            .iter()
            .all(|style| style.css_property != "font-feature-settings"),
        "modeled inputs must not stay in unmodeledStyle"
    );
}

#[test]
fn variant_numeric_maps_to_spec_feature_tags() {
    let target = expanded_target(
        element(
            "root@0",
            "section",
            "shell",
            vec![element("n@0", "span", "nums", vec![])],
        ),
        vec![rule(
            "r1",
            "nums",
            1,
            &[("font-variant-numeric", "tabular-nums lining-nums")],
        )],
        "span",
    );
    let settings = features(&target).expect("features");
    assert!(settings.contains(&("tnum".to_owned(), 1)));
    assert!(settings.contains(&("lnum".to_owned(), 1)));
}

#[test]
fn low_level_feature_settings_override_high_level_variant() {
    let target = expanded_target(
        element(
            "root@0",
            "section",
            "shell",
            vec![element("n@0", "span", "nums", vec![])],
        ),
        vec![rule(
            "r1",
            "nums",
            1,
            &[
                ("font-variant-numeric", "tabular-nums"),
                ("font-feature-settings", "\"tnum\" 0"),
            ],
        )],
        "span",
    );
    assert_eq!(features(&target), Some(vec![("tnum".to_owned(), 0)]));
}

#[test]
fn font_variant_shorthand_expands_into_feature_inputs() {
    let target = expanded_target(
        element(
            "root@0",
            "section",
            "shell",
            vec![element("n@0", "span", "nums", vec![])],
        ),
        vec![rule("r1", "nums", 1, &[("font-variant", "tabular-nums")])],
        "span",
    );
    let settings = features(&target).expect("features");
    assert!(settings.contains(&("tnum".to_owned(), 1)));
}

#[test]
fn variant_inputs_inherit_to_descendants() {
    let target = expanded_target(
        element(
            "root@0",
            "section",
            "shell",
            vec![element(
                "p@0",
                "div",
                "nums",
                vec![element("c@0", "span", "plain", vec![])],
            )],
        ),
        vec![rule(
            "r1",
            "nums",
            1,
            &[("font-variant-numeric", "tabular-nums")],
        )],
        "span",
    );
    let settings = features(&target).expect("inherited features");
    assert!(settings.contains(&("tnum".to_owned(), 1)));
}

#[test]
fn font_shorthand_resets_inherited_feature_inputs() {
    let target = expanded_target(
        element(
            "root@0",
            "section",
            "shell",
            vec![element(
                "p@0",
                "div",
                "nums",
                vec![element("c@0", "span", "reset", vec![])],
            )],
        ),
        vec![
            rule("r1", "nums", 1, &[("font-variant-numeric", "tabular-nums")]),
            rule("r2", "reset", 2, &[("font", "16px serif")]),
        ],
        "span",
    );
    let settings = features(&target).unwrap_or_default();
    assert!(
        !settings.iter().any(|(tag, _)| tag == "tnum"),
        "the font shorthand resets inherited variant inputs, got {settings:?}"
    );
}

#[test]
fn kerning_none_disables_kern_feature() {
    let target = expanded_target(
        element(
            "root@0",
            "section",
            "shell",
            vec![element("n@0", "span", "kern", vec![])],
        ),
        vec![rule("r1", "kern", 1, &[("font-kerning", "none")])],
        "span",
    );
    assert_eq!(features(&target), Some(vec![("kern".to_owned(), 0)]));
}

#[test]
fn nonzero_letter_spacing_disables_ligatures() {
    let target = expanded_target(
        element(
            "root@0",
            "section",
            "shell",
            vec![element("n@0", "span", "tracked", vec![])],
        ),
        vec![rule("r1", "tracked", 1, &[("letter-spacing", "2px")])],
        "span",
    );
    let settings = features(&target).expect("ligature disabling");
    assert!(settings.contains(&("liga".to_owned(), 0)));
    assert!(settings.contains(&("clig".to_owned(), 0)));
}

#[test]
fn zero_letter_spacing_keeps_ligatures() {
    let target = expanded_target(
        element(
            "root@0",
            "section",
            "shell",
            vec![element("n@0", "span", "tracked", vec![])],
        ),
        vec![rule("r1", "tracked", 1, &[("letter-spacing", "0px")])],
        "span",
    );
    assert!(
        features(&target).is_none()
            || !features(&target)
                .unwrap_or_default()
                .iter()
                .any(|(tag, _)| tag == "liga"),
        "zero letter-spacing must not disable ligatures"
    );
}

#[test]
fn font_weight_maps_to_wght_axis() {
    let target = expanded_target(
        element(
            "root@0",
            "section",
            "shell",
            vec![element("n@0", "span", "bold", vec![])],
        ),
        vec![rule("r1", "bold", 1, &[("font-weight", "700")])],
        "span",
    );
    assert_eq!(
        axis(&target, "wght"),
        Some((700.0, sm::FontVariationAxisOrigin::FontMatching))
    );
}

#[test]
fn font_weight_inherits_into_axis_map() {
    let target = expanded_target(
        element(
            "root@0",
            "section",
            "shell",
            vec![element(
                "p@0",
                "div",
                "bold",
                vec![element("c@0", "span", "plain", vec![])],
            )],
        ),
        vec![rule("r1", "bold", 1, &[("font-weight", "700")])],
        "span",
    );
    assert_eq!(
        axis(&target, "wght"),
        Some((700.0, sm::FontVariationAxisOrigin::FontMatching)),
        "inherited font-weight must still reach the axis map"
    );
}

#[test]
fn explicit_variation_settings_override_font_matching_axes() {
    let target = expanded_target(
        element(
            "root@0",
            "section",
            "shell",
            vec![element("n@0", "span", "var", vec![])],
        ),
        vec![rule(
            "r1",
            "var",
            1,
            &[
                ("font-weight", "700"),
                ("font-variation-settings", "\"wght\" 650"),
            ],
        )],
        "span",
    );
    assert_eq!(
        axis(&target, "wght"),
        Some((650.0, sm::FontVariationAxisOrigin::Explicit))
    );
}

#[test]
fn optical_sizing_auto_uses_computed_font_size() {
    let target = expanded_target(
        element(
            "root@0",
            "section",
            "shell",
            vec![element("n@0", "span", "sized", vec![])],
        ),
        vec![rule("r1", "sized", 1, &[("font-size", "20px")])],
        "span",
    );
    assert_eq!(
        axis(&target, "opsz"),
        Some((20.0, sm::FontVariationAxisOrigin::OpticalSizing))
    );
}

#[test]
fn optical_sizing_none_drops_opsz_axis() {
    let target = expanded_target(
        element(
            "root@0",
            "section",
            "shell",
            vec![element("n@0", "span", "noopsz", vec![])],
        ),
        vec![rule("r1", "noopsz", 1, &[("font-optical-sizing", "none")])],
        "span",
    );
    assert_eq!(axis(&target, "opsz"), None);
}

#[test]
fn font_stretch_alias_maps_to_width_axis() {
    let target = expanded_target(
        element(
            "root@0",
            "section",
            "shell",
            vec![element("n@0", "span", "cond", vec![])],
        ),
        vec![rule("r1", "cond", 1, &[("font-stretch", "condensed")])],
        "span",
    );
    assert_eq!(
        axis(&target, "wdth"),
        Some((75.0, sm::FontVariationAxisOrigin::FontMatching)),
        "the font-stretch legacy alias must cascade as font-width"
    );
}

#[test]
fn italic_style_maps_to_ital_axis() {
    let target = expanded_target(
        element(
            "root@0",
            "section",
            "shell",
            vec![element("n@0", "span", "it", vec![])],
        ),
        vec![rule("r1", "it", 1, &[("font-style", "italic")])],
        "span",
    );
    assert_eq!(
        axis(&target, "ital"),
        Some((1.0, sm::FontVariationAxisOrigin::FontMatching))
    );
}

#[test]
fn unsupported_alternates_stay_unresolved_with_refinement() {
    let target = expanded_target(
        element(
            "root@0",
            "section",
            "shell",
            vec![element("n@0", "span", "alt", vec![text("t@0", "012")])],
        ),
        vec![rule(
            "r1",
            "alt",
            1,
            &[
                ("font-variant-alternates", "styleset(alt-g)"),
                ("font-variant-numeric", "tabular-nums"),
            ],
        )],
        "span",
    );
    let Some((reason, refinement)) = unresolved_features(&target) else {
        panic!(
            "styleset() must stay unresolved, got {:?}",
            features(&target)
        );
    };
    assert!(
        reason.contains("@font-feature-values"),
        "the reason must name the missing resolution input, got {reason}"
    );
    // Expansion strips unresolved-value refinements from the artifact so renderers
    // never paint an unproven partial map.
    assert_eq!(refinement, None);
}

#[test]
fn default_element_has_font_matching_and_optical_axes() {
    let target = expanded_target(
        element(
            "root@0",
            "section",
            "shell",
            vec![element("n@0", "span", "plain", vec![])],
        ),
        vec![rule("r0", "unused", 1, &[("color", "red")])],
        "span",
    );
    assert_eq!(
        axis(&target, "wght"),
        Some((400.0, sm::FontVariationAxisOrigin::FontMatching))
    );
    assert_eq!(
        axis(&target, "opsz"),
        Some((16.0, sm::FontVariationAxisOrigin::OpticalSizing))
    );
    assert!(features(&target).is_none() || features(&target) == Some(vec![]));
}

fn has_declaration(element: &sm::Element, property: sm::StyleProperty) -> bool {
    element
        .style
        .iter()
        .any(|declaration| declaration.property == property)
}

fn unresolved_declaration_reason(
    element: &sm::Element,
    property: sm::StyleProperty,
) -> Option<String> {
    element
        .style
        .iter()
        .find(|declaration| declaration.property == property)
        .and_then(|declaration| match &declaration.value {
            sm::StyleValue::Unresolved { reason, .. } => Some(reason.clone()),
            _ => None,
        })
}

/// A candidate rule whose winning longhand is unresolved, exactly what the real
/// pipeline emits when a scalar depends on a custom property the built cascade
/// cannot resolve.
/// A style declaration whose value stayed unresolved in extraction — exactly what
/// the real pipeline emits when a scalar depends on evidence the built cascade
/// cannot prove (custom properties, undecided selectors or at-rules).
fn unresolved_scalar_declaration(model_property: &str, css_property: &str) -> Value {
    json!({
        "property": model_property,
        "value": {"kind":"unresolved","text":format!("{css_property}: var(--unproven)"),"reason":"Cannot prove the winning built CSS cascade"},
        "from": {"syntax":"stylesheet","text":format!("{css_property}: var(--unproven)"),"location":location()},
    })
}

fn scalar_element(
    id: &str,
    tag: &str,
    class: &str,
    style: Vec<Value>,
    children: Vec<Value>,
) -> Value {
    json!({
        "kind":"element","id":id,"tag":tag,
        "props":{"className":{"kind":"literal","value":class}},
        "style":style,"children":children,"location":location(),
    })
}

/// Regression: an unresolved font-weight scalar must not fabricate a
/// `fontVariationAxes` error. The weight axis is only a projection of the scalar,
/// whose own declaration already records the unresolved state; doubling it on every
/// inheriting element destroyed container layout evidence that shaping never input to.
#[test]
fn unresolved_font_weight_does_not_fabricate_axes_error() {
    let root = element(
        "root@0",
        "section",
        "shell",
        vec![scalar_element(
            "c@0",
            "div",
            "weightless",
            vec![unresolved_scalar_declaration("fontWeight", "font-weight")],
            vec![element("n@0", "span", "plain", vec![text("t@0", "abc")])],
        )],
    );
    let source = model(root, vec![rule("r0", "unused", 1, &[("color", "red")])]);
    let expanded = expand(&source);
    let container = find_element(&expanded.model.components[0].root, "div")
        .expect("container")
        .clone();
    let span = find_element(&expanded.model.components[0].root, "span")
        .expect("span")
        .clone();
    for (tag, target) in [("div", &container), ("span", &span)] {
        assert!(
            unresolved_declaration_reason(target, sm::StyleProperty::FontVariationAxes).is_none(),
            "{tag} must not carry a fabricated fontVariationAxes error: {:?}",
            target.style
        );
    }
    // The scalar channel keeps its own unresolved state, and the resolved axes map
    // simply omits the unproven wght projection while keeping the opsz projection.
    assert!(
        unresolved_declaration_reason(&container, sm::StyleProperty::FontWeight).is_some(),
        "the fontWeight declaration itself must keep the unresolved evidence: {:?}",
        container.style
    );
    assert_eq!(axis(&span, "wght"), None, "no wght without a proven weight");
    assert!(
        axis(&span, "opsz").is_some(),
        "opsz still composes from the proven font size"
    );
}

/// Regression: an unresolved computed font size must not fabricate a
/// `fontVariationAxes` error through the opsz projection either.
#[test]
fn unresolved_font_size_does_not_fabricate_axes_error() {
    let root = element(
        "root@0",
        "section",
        "shell",
        vec![scalar_element(
            "c@0",
            "div",
            "sizeless",
            vec![unresolved_scalar_declaration("fontSize", "font-size")],
            vec![element("n@0", "span", "plain", vec![text("t@0", "abc")])],
        )],
    );
    let source = model(root, vec![rule("r0", "unused", 1, &[("color", "red")])]);
    let expanded = expand(&source);
    let span = find_element(&expanded.model.components[0].root, "span")
        .expect("span")
        .clone();
    assert!(
        unresolved_declaration_reason(&span, sm::StyleProperty::FontVariationAxes).is_none(),
        "span must not carry a fabricated fontVariationAxes error: {:?}",
        span.style
    );
    assert_eq!(
        axis(&span, "opsz"),
        None,
        "no opsz without a proven font size"
    );
    assert!(
        axis(&span, "wght").is_some(),
        "wght still composes from the proven weight"
    );
}

/// Regression: undecided feature evidence is genuine union-only information, so the
/// unresolved `fontFeatures` declaration survives on text-bearing elements whose
/// measurement it can change, but never on containers that shape no text themselves.
#[test]
fn undecided_feature_input_is_unresolved_only_where_text_is_shaped() {
    let root = element(
        "root@0",
        "section",
        "shell",
        vec![element(
            "c@0",
            "div",
            "feat",
            vec![element("n@0", "span", "plain", vec![text("t@0", "abc")])],
        )],
    );
    // `styleset()` cannot resolve without the @font-feature-values table, so the
    // input reaches composition as genuinely undecided evidence.
    let rules = vec![rule(
        "r1",
        "feat",
        1,
        &[("font-variant-alternates", "styleset(alt-g)")],
    )];
    let source = model(root, rules);
    let expanded = expand(&source);
    let container = find_element(&expanded.model.components[0].root, "div")
        .expect("container")
        .clone();
    let span = find_element(&expanded.model.components[0].root, "span")
        .expect("span")
        .clone();
    assert!(
        !has_declaration(&container, sm::StyleProperty::FontFeatures),
        "the container shapes no text itself and must not be poisoned: {:?}",
        container.style
    );
    assert!(
        unresolved_declaration_reason(&span, sm::StyleProperty::FontFeatures).is_some(),
        "the text-bearing span keeps the honest unresolved union: {:?}",
        span.style
    );
}

/// Regression: an undecomposable `font` shorthand must not emit evidence for
/// `font-language-override` or `font-size-adjust` at all. No part of the pipeline
/// consumes those properties at any value, so the entries only degraded every
/// element whose shorthand uses a custom property.
#[test]
fn opaque_font_shorthand_emits_no_unconsumable_longhands() {
    let root = element(
        "root@0",
        "section",
        "shell",
        vec![element("n@0", "span", "sh", vec![text("t@0", "abc")])],
    );
    let rules = vec![rule("r1", "sh", 1, &[("font", "var(--missing-font)")])];
    let source = model(root, rules);
    let expanded = expand(&source);
    let span = find_element(&expanded.model.components[0].root, "span")
        .expect("span")
        .clone();
    let serialized = serde_json::to_string(&span).expect("span json");
    for unconsumable in ["font-language-override", "font-size-adjust"] {
        assert!(
            !serialized.contains(unconsumable),
            "{unconsumable} must not surface from an opaque font shorthand: {serialized}"
        );
    }
}
