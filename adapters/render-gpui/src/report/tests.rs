use super::*;
use crate::test_support::*;
use crate::*;
use serde_json::{Value, json};

fn marker_report_model(marker: Value) -> Value {
    json!({
        "documentStyle":{
            "rootFontSize":{"value":16,"unit":"px"},
            "colorScheme":"light"
        },
        "components":[{"root":{
            "kind":"element",
            "id":"item",
            "tag":"li",
            "style":[],
            "marker":marker,
            "children":[]
        }}]
    })
}

fn resolved_marker_font(letter_spacing: Value) -> Value {
    json!({
        "kind":"resolved",
        "family":{"kind":"keyword","value":"Arial"},
        "size":{"kind":"length","value":16,"unit":"px"},
        "weight":{"kind":"number","value":400},
        "style":{"kind":"keyword","value":"normal"},
        "letterSpacing":letter_spacing,
        "lineHeight":{"kind":"keyword","value":"normal"},
        "whiteSpace":{"kind":"keyword","value":"pre"},
        "textTransform":{"kind":"keyword","value":"none"},
        "variantNumeric":{"kind":"keyword","value":"tabular-nums"}
    })
}

#[test]
fn an_unresolved_first_line_colour_is_reported() {
    // `p::first-line{color:var(--c)}` with an unproven `--c`: Chrome draws the line in
    // the declared colour, dui in the element's own, so the report must say so.
    let model = json!({
        "documentStyle":{"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"light"},
        "components":[{"root":{"kind":"element","id":"p","tag":"p","style":[],"children":[],
            "generatedBoxes":{"firstLine":{"kind":"element","id":"p::first-line",
                "tag":dui_core::source_model::GENERATED_FIRST_LINE_TAG,"children":[],
                "style":[{"property":"color","value":{"kind":"unresolved","text":"var(--c)",
                    "reason":"custom property --c is not proven"}}]}}}}]
    });
    let report = analyze_model(&model, &env());
    assert!(
        report
            .unresolved
            .iter()
            .chain(report.unrenderable.iter())
            .any(|item| item.property == "color"),
        "{report:?}"
    );
}

#[test]
fn resolved_text_list_marker_is_not_reported() {
    let model = marker_report_model(json!({
        "position":{"kind":"outside"},
        "content":{"kind":"text","text":"1. ","counterStyle":"decimal"},
        "font":resolved_marker_font(json!({"kind":"keyword","value":"normal"}))
    }));
    let report = analyze_model(&model, &env());
    assert!(
        report
            .unresolved
            .iter()
            .chain(report.unrenderable.iter())
            .all(|item| !item.property.starts_with("listMarker")),
        "unexpected marker issues: {report:?}"
    );
}

#[test]
fn a_gradient_list_marker_image_is_drawn_and_not_reported() {
    let model = marker_report_model(json!({
        "position":{"kind":"outside"},
        "content":{"kind":"image","image":{"kind":"image","paint":{
            "kind":"linearGradient","angle":90,
            "stops":[{"color":"#ff0000"},{"color":"#0000ff"}]
        }}},
        "font":resolved_marker_font(json!({"kind":"keyword","value":"normal"}))
    }));
    let report = analyze_model(&model, &env());
    assert!(
        report
            .unresolved
            .iter()
            .chain(report.unrenderable.iter())
            .all(|item| !item.property.starts_with("listMarker")),
        "unexpected marker issues: {report:?}"
    );
}

#[test]
fn image_and_nonzero_letter_spacing_list_markers_are_reported_unrenderable() {
    let image_model = marker_report_model(json!({
        "position":{"kind":"outside"},
        "content":{"kind":"image","image":{"kind":"image","paint":{"kind":"solid"}}},
        "font":resolved_marker_font(json!({"kind":"keyword","value":"normal"}))
    }));
    let report = analyze_model(&image_model, &env());
    assert!(
        report
            .unrenderable
            .iter()
            .any(|item| item.property == "listMarkerContent"),
        "image marker must be unrenderable: {report:?}"
    );

    let spaced_model = marker_report_model(json!({
        "position":{"kind":"outside"},
        "content":{"kind":"text","text":"1. ","counterStyle":"decimal"},
        "font":resolved_marker_font(json!({"kind":"length","value":1,"unit":"px"}))
    }));
    let report = analyze_model(&spaced_model, &env());
    assert!(
        report
            .unrenderable
            .iter()
            .any(|item| item.property == "listMarkerLetterSpacing"),
        "nonzero marker letter-spacing must be unrenderable: {report:?}"
    );
}

#[test]
fn unresolved_list_marker_facets_are_reported_unresolved() {
    let model = marker_report_model(json!({
        "position":{"kind":"unresolved","reason":"position test"},
        "content":{"kind":"text","text":"1. "},
        "font":{"kind":"unresolved","reason":"font test"},
        "color":{"kind":"unresolved","text":"var(--marker)","reason":"color test"}
    }));
    let report = analyze_model(&model, &env());
    for (property, reason) in [
        ("listMarkerPosition", "position test"),
        ("listMarkerFont", "font test"),
        ("listMarkerColor", "color test"),
    ] {
        assert!(
            report
                .unresolved
                .iter()
                .any(|item| { item.property == property && item.reason.contains(reason) }),
            "missing {property} issue: {report:?}"
        );
    }
}

#[test]
fn decoration_details_report_only_when_relevant_to_active_lines() {
    fn values_for_line(line: &str) -> BTreeMap<String, RValue> {
        let mut values = BTreeMap::new();
        values.insert(
            "textDecorationLine".to_owned(),
            RValue::Keyword(line.to_owned()),
        );
        values.insert("textDecorationColor".to_owned(), RValue::Color(0xff0000ff));
        values.insert(
            "textDecorationStyle".to_owned(),
            RValue::Keyword("wavy".to_owned()),
        );
        values.insert(
            "textDecorationThickness".to_owned(),
            RValue::Length(LengthValue::Px(2.0)),
        );
        values.insert(
            "textUnderlineOffset".to_owned(),
            RValue::Length(LengthValue::Px(1.0)),
        );
        values.insert(
            "textUnderlinePosition".to_owned(),
            RValue::Keyword("under right".to_owned()),
        );
        values.insert(
            "textDecorationSkipInk".to_owned(),
            RValue::Keyword("all".to_owned()),
        );
        values
    }
    fn detail_issues(line: &str) -> BTreeSet<String> {
        let values = values_for_line(line);
        let issues = style_issues::style_issues(&values, &env());
        issues
            .into_iter()
            .filter(|item| item.unrenderable && item.property.starts_with("text"))
            .map(|item| item.property)
            .collect()
    }

    let underline = detail_issues("underline overline");
    for property in [
        "textDecorationColor",
        "textDecorationStyle",
        "textDecorationThickness",
        "textUnderlineOffset",
        "textUnderlinePosition",
        "textDecorationSkipInk",
    ] {
        assert!(
            underline.contains(property),
            "missing {property}: {underline:?}"
        );
    }

    let line_through = detail_issues("line-through");
    for property in [
        "textDecorationColor",
        "textDecorationStyle",
        "textDecorationThickness",
    ] {
        assert!(line_through.contains(property), "missing {property}");
    }
    for property in [
        "textUnderlineOffset",
        "textUnderlinePosition",
        "textDecorationSkipInk",
    ] {
        assert!(
            !line_through.contains(property),
            "inert {property} reported"
        );
    }
    assert!(detail_issues("none").is_empty());
}

#[test]
fn unproven_root_font_size_is_reported() {
    let model = json!({
        "components":[{"root":{"kind":"element","id":"root","tag":"main","style":[]}}]
    });
    let report = analyze_model(&model, &env());
    assert!(
        report
            .unresolved
            .iter()
            .any(|item| item.property == "rootFontSize")
    );
}
#[test]
fn vector_styles_are_reported_only_where_the_rasterizer_cannot_draw_them() {
    let report = |scaling: &str| {
        let model = json!({"documentStyle":{"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"light"},
            "components":[{"id":"C","root":svg_el("div", json!({}), json!({
                "fillRule":{"kind":"keyword","value":"evenodd"}
            }), json!([svg_el("svg", json!({}), json!({
                "fillPaint":{"kind":"keyword","value":"none"}
            }), json!([svg_el("path", json!({"d":"M0 0H4"}), json!({
                "strokeLineCap":{"kind":"keyword","value":"round"},
                "strokeScaling":{"kind":"keyword","value":scaling}
            }), json!([]))]))]))}]});
        let mut report = RenderReport::default();
        let root = &model["components"][0]["root"];
        collect_report_node(
            true,
            false,
            root,
            &BTreeMap::new(),
            &BTreeMap::new(),
            &env(),
            &mut report,
        );
        serde_json::to_string(&report).expect("report")
    };
    let clean = report("scaled");
    for property in ["fillRule", "fillPaint", "strokeLineCap", "strokeScaling"] {
        assert!(!clean.contains(property), "{clean}");
    }
    // A fixed stroke is drawn apart from its fill (SVG 2 §13.1).
    let fixed = report("fixed");
    assert!(!fixed.contains("strokeScaling"), "{fixed}");
}

#[test]
fn css_initial_values_produce_no_unrenderable_issues() {
    let report = analyze_model(&proven_model(initial_style()), &env());
    assert!(
        report.unrenderable.is_empty(),
        "initial values must not warn on the shared inspector: {report:?}"
    );

    let mut zero_spacing = initial_style();
    zero_spacing.as_array_mut().expect("style")[1]["value"] =
        json!({"kind": "length", "value": 0, "unit": "px"});
    let report = analyze_model(&proven_model(zero_spacing), &env());
    assert!(
        report.unrenderable.is_empty(),
        "0px letter-spacing must not warn: {report:?}"
    );

    // GPUI's own text-style default is phi, not CSS normal, so the legacy
    // div path still reports line-height. The other initials match both paths.
    let legacy = analyze_for_layout(&proven_model(initial_style()), &env(), false);
    assert_eq!(
        unrenderable_properties(&legacy),
        vec!["lineHeight".to_owned()],
        "legacy report: {legacy:?}"
    );
}

#[test]
fn group_effects_report_what_the_shared_painter_draws() {
    let reasons = |style: Value, children: bool| {
        let mut model = proven_model(style);
        if !children {
            model["components"][0]["root"]["children"] = json!([]);
        }
        analyze_model(&model, &env())
            .unrenderable
            .into_iter()
            .map(|item| (item.property, item.reason))
            .collect::<Vec<_>>()
    };
    let blur =
        json!({"kind":"filters","operations":[{"kind":"blur","radius":{"value":2,"unit":"px"}}]});
    let grey = json!({"kind":"filters","operations":[{"kind":"grayscale","amount":1}]});
    let mask =
        json!({"kind":"fillLayers","layers":[{"paint":{"kind":"solid","color":"#000000ff"}}]});
    // A box whose only paint is its background is drawn whole on the CPU.
    assert!(
        reasons(
            json!([
                decl("filter", blur.clone()),
                decl("maskLayers", mask.clone())
            ]),
            false
        )
        .is_empty()
    );
    // Exact colour filters need no group.
    assert!(reasons(json!([decl("filter", grey)]), true).is_empty());
    // Content the CPU group raster draws is filtered and masked as one group.
    let with_text = reasons(
        json!([
            decl("filter", blur.clone()),
            decl("maskLayers", mask.clone())
        ]),
        true,
    );
    assert!(with_text.is_empty(), "{with_text:?}");
    let mut with_control = proven_model(json!([decl("filter", blur), decl("maskLayers", mask)]));
    with_control["components"][0]["root"]["children"] =
        json!([{"kind":"element","tag":"input","children":[]}]);
    let with_control = analyze_model(&with_control, &env())
        .unrenderable
        .into_iter()
        .map(|item| (item.property, item.reason))
        .collect::<Vec<_>>();
    assert_eq!(with_control.len(), 2, "{with_control:?}");
    assert!(
        with_control
            .iter()
            .all(|(_, reason)| reason.contains("offscreen group"))
    );
    assert!(
        reasons(
            json!([
                decl("backgroundClip", keyword_value("text")),
                decl(
                    "textStrokeWidth",
                    json!({"kind":"length","value":1,"unit":"px"})
                ),
                decl("isolation", keyword_value("isolate"))
            ]),
            true
        )
        .is_empty()
    );
    // Blend modes are drawn by the isolated ancestor's CPU group; the painter reports
    // an ancestor it cannot draw.
    let blended = reasons(json!([decl("blendMode", keyword_value("multiply"))]), true);
    assert!(blended.is_empty(), "{blended:?}");
}

#[test]
fn non_default_unsupported_values_stay_unrenderable() {
    let cases = [
        (
            "lineHeight",
            keyword_value("large"),
            "expected a length or number",
        ),
        (
            "backgroundClip",
            keyword_value("padding-box"),
            "no native GPUI API",
        ),
        (
            "backgroundClip",
            keyword_value("content-box"),
            "no native GPUI API",
        ),
        (
            "textTransform",
            keyword_value("full-width"),
            "text-transform",
        ),
    ];
    for (property, value, reason) in cases {
        let report = analyze_model(&proven_model(json!([decl(property, value)])), &env());
        assert!(
            report.unrenderable.iter().any(|item| {
                item.property == property && item.unrenderable && item.reason.contains(reason)
            }),
            "{property} must stay unrenderable: {report:?}"
        );
    }
    // The legacy Div path draws no list-marker image. The shared layout draws it through
    // the item's model marker, which reports its own content (`listMarkerContent`).
    let image = proven_model(json!([decl(
        "listStyleImage",
        json!({"kind": "image", "paint": {"kind": "image",
            "reference": {"kind": "project", "path": "x.png"}}})
    )]));
    let legacy = analyze_for_layout(&image, &env(), false);
    assert!(
        legacy
            .unrenderable
            .iter()
            .any(|item| item.property == "listStyleImage" && item.unrenderable),
        "{legacy:?}"
    );
    let shared = analyze_model(&image, &env());
    assert!(
        shared
            .unrenderable
            .iter()
            .all(|item| item.property != "listStyleImage"),
        "{shared:?}"
    );
    // The shared painter tracks shaped glyphs; only the legacy Div path lacks the field.
    let spaced = proven_model(json!([decl(
        "letterSpacing",
        json!({"kind": "length", "value": 2, "unit": "px"})
    )]));
    let shared = analyze_model(&spaced, &env());
    assert!(
        !shared
            .unrenderable
            .iter()
            .any(|item| item.property == "letterSpacing"),
        "{shared:?}"
    );
    let legacy = analyze_for_layout(&spaced, &env(), false);
    assert!(
        legacy
            .unrenderable
            .iter()
            .any(|item| item.property == "letterSpacing" && item.reason.contains("letter-spacing")),
        "{legacy:?}"
    );

    let mut style = initial_style();
    style.as_array_mut().expect("style").push(decl(
        "letterSpacing",
        json!({"kind": "length", "value": 2, "unit": "px"}),
    ));
    let report = analyze_for_layout(&proven_model(style), &env(), false);
    assert!(
        unrenderable_properties(&report).contains(&"letterSpacing".to_owned()),
        "a real spacing must survive beside initials: {report:?}"
    );
}

#[test]
fn text_styles_the_layout_applies_are_not_false_unrenderable() {
    let px = |value: i32| json!({"kind": "length", "value": value, "unit": "px"});
    let model = proven_model(json!([
        decl("bidiMode", keyword_value("isolate")),
        decl("firstBaselineOffset", px(30)),
        decl("lastBaselineOffset", px(20)),
        decl("tabSize", px(20)),
        decl("textIndent", px(20)),
        decl("truncationPosition", keyword_value("middle")),
        decl("whiteSpace", keyword_value("pre")),
        decl("writingDirection", keyword_value("rtl")),
    ]));
    let shared = analyze_model(&model, &env());
    assert!(unrenderable_properties(&shared).is_empty(), "{shared:?}");

    let model = proven_model(json!([decl("bidiMode", keyword_value("isolate-override"))]));
    let shared = analyze_model(&model, &env());
    assert_eq!(unrenderable_properties(&shared), ["bidiMode"]);
    assert!(shared.unrenderable[0].reason.contains("natural order"));
}

#[test]
fn a_line_thickness_from_the_font_is_resolved_by_the_painter() {
    let thickness = |keyword: &str| {
        json!({
            "kind": "unresolved", "text": keyword, "reason": "requires font metrics",
            "refinement": {"kind": "keyword", "value": keyword}
        })
    };
    for keyword in ["auto", "from-font"] {
        let model = proven_model(json!([
            decl("textDecorationLine", keyword_value("underline")),
            decl("textDecorationThickness", thickness(keyword)),
        ]));
        let shared = analyze_model(&model, &env());
        assert!(
            shared.unresolved.is_empty() && shared.unrenderable.is_empty(),
            "{shared:?}"
        );
    }
    // Another unresolved thickness stays one.
    let model = proven_model(json!([
        decl("textDecorationLine", keyword_value("underline")),
        decl(
            "textDecorationThickness",
            json!({
                "kind": "unresolved", "text": "var(--x)", "reason": "unknown variable"
            })
        ),
    ]));
    assert_eq!(analyze_model(&model, &env()).unresolved.len(), 1);
}

#[test]
fn a_password_that_should_show_in_clear_is_reported() {
    let mask = json!([decl("textMask", keyword_value("none"))]);
    let mut model = proven_model(mask);
    let shared = analyze_model(&model, &env());
    assert!(unrenderable_properties(&shared).is_empty(), "{shared:?}");
    let root = &mut model["components"][0]["root"];
    root["tag"] = json!("input");
    root["props"] = json!({"type": {"kind": "literal", "value": "password"}});
    root["children"] = json!([]);
    let shared = analyze_model(&model, &env());
    assert!(
        shared
            .unrenderable
            .iter()
            .any(|item| item.property == "textMask"
                && item.reason.ends_with(text_limits::PASSWORD)),
        "{shared:?}"
    );
}

#[test]
fn shared_text_transform_keywords_are_not_false_unrenderable() {
    for value in ["uppercase", "lowercase", "capitalize", "none"] {
        let model = proven_model(json!([decl("textTransform", keyword_value(value))]));
        let shared = analyze_model(&model, &env());
        assert!(
            shared
                .unrenderable
                .iter()
                .all(|item| item.property != "textTransform"),
            "{value} is already in laid-out text: {shared:?}"
        );
        if value == "none" {
            continue;
        }
        let legacy = analyze_for_layout(&model, &env(), false);
        assert!(
            legacy
                .unrenderable
                .iter()
                .any(|item| item.property == "textTransform"),
            "legacy divs do not transform text ({value}): {legacy:?}"
        );
    }
}

fn workspace_orders_model() -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/showcase/workspace/source-model.json");
    let mut model: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("workspace source model"))
            .expect("workspace source model json");
    let orders = model["components"]
        .as_array()
        .and_then(|components| {
            components
                .iter()
                .find(|component| component["id"] == "App.tsx#Orders")
                .cloned()
        })
        .expect("Orders component");
    model["components"] = json!([orders]);
    model
}

fn stamp_missing_initials(node: &mut Value) {
    let initials = [
        ("lineHeight", keyword_value("normal")),
        ("letterSpacing", keyword_value("normal")),
        ("textTransform", keyword_value("none")),
        ("backgroundClip", keyword_value("border-box")),
        ("captionSide", keyword_value("top")),
        ("listStyleImage", keyword_value("none")),
    ];
    if node.get("kind").and_then(Value::as_str) == Some("element") {
        let style = node
            .as_object_mut()
            .expect("element")
            .entry("style")
            .or_insert_with(|| json!([]));
        let entries = style.as_array_mut().expect("style array");
        for (property, value) in initials {
            let present = entries
                .iter()
                .any(|entry| entry.get("property").and_then(Value::as_str) == Some(property));
            if !present {
                entries.push(decl(property, value));
            }
        }
    }
    if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            stamp_missing_initials(child);
        }
    }
}

#[test]
fn orders_root_drops_initial_style_false_warnings() {
    let mut model = workspace_orders_model();
    assert_eq!(model["components"][0]["root"]["id"], "App.tsx#Orders@0");
    assert_eq!(model["components"][0]["root"]["tag"], "main");
    let before = analyze_model(&model, &env());
    let root = model["components"][0].get_mut("root").expect("Orders root");
    stamp_missing_initials(root);
    let style = model["components"][0]["root"]["style"]
        .as_array()
        .expect("Orders root style");
    for property in [
        "lineHeight",
        "letterSpacing",
        "textTransform",
        "backgroundClip",
        "captionSide",
        "listStyleImage",
    ] {
        assert!(
            style.iter().any(|entry| entry["property"] == property),
            "Orders root is missing stamped {property}"
        );
    }
    let after = analyze_model(&model, &env());
    for property in [
        "lineHeight",
        "letterSpacing",
        "textTransform",
        "backgroundClip",
        "captionSide",
        "listStyleImage",
    ] {
        let before_count = before
            .unrenderable
            .iter()
            .filter(|item| item.property == property)
            .count();
        let after_count = after
            .unrenderable
            .iter()
            .filter(|item| item.property == property)
            .count();
        assert_eq!(
            before_count, 0,
            "{property} already warned on the Orders tree: {before:?}"
        );
        assert_eq!(
            after_count, 0,
            "{property} stayed a false positive after stamping CSS initials: {after:?}"
        );
    }
}

fn justify_model(container_value: Value, child_value: Option<Value>) -> Value {
    let mut child_style = vec![
        decl(
            "width",
            json!({"kind": "length", "value": 40, "unit": "px"}),
        ),
        decl(
            "height",
            json!({"kind": "length", "value": 20, "unit": "px"}),
        ),
    ];
    if let Some(value) = child_value {
        child_style.push(decl("justifySelf", value));
    }
    json!({
        "schemaVersion": 1,
        "documentStyle": {
            "rootFontSize": {"value": 16, "unit": "px"}
        },
        "components": [{
            "id": "comp:justify",
            "name": "Justify",
            "root": {
                "kind": "element",
                "id": "node:root",
                "tag": "div",
                "style": [
                    decl("display", keyword_value("grid")),
                    decl("width", json!({"kind": "length", "value": 240, "unit": "px"})),
                    decl("height", json!({"kind": "length", "value": 100, "unit": "px"})),
                    decl("justifyItems", container_value)
                ],
                "children": [{
                    "kind": "element",
                    "id": "node:child",
                    "tag": "div",
                    "style": child_style,
                    "children": []
                }]
            }
        }]
    })
}

#[test]
fn shared_mode_accepts_proven_justify_items_and_self_while_legacy_reports_fallback() {
    for container_keyword in ["start", "center", "end", "stretch"] {
        for child_keyword in ["auto", "start", "center", "end", "stretch"] {
            let model = justify_model(
                keyword_value(container_keyword),
                Some(keyword_value(child_keyword)),
            );
            let shared_report = analyze_model(&model, &env());
            assert!(
                shared_report.unrenderable.is_empty(),
                "shared mode unexpectedly rejected justifyItems:{container_keyword} justifySelf:{child_keyword}: {shared_report:?}"
            );
            assert!(
                shared_report.unresolved.is_empty(),
                "shared mode unexpectedly reported unresolved for justifyItems:{container_keyword} justifySelf:{child_keyword}: {shared_report:?}"
            );

            let legacy_report = analyze_for_layout(&model, &env(), false);
            let justify_items = legacy_report
                .unrenderable
                .iter()
                .find(|item| item.property == "justifyItems")
                .expect("legacy mode must report justifyItems fallback marker");
            assert!(
                justify_items.reason.contains("justify_items"),
                "{justify_items:?}"
            );
            let justify_self = legacy_report
                .unrenderable
                .iter()
                .find(|item| item.property == "justifySelf")
                .expect("legacy mode must report justifySelf fallback marker");
            assert!(
                justify_self.reason.contains("justify_self"),
                "{justify_self:?}"
            );
        }
    }
}

#[test]
fn justify_items_and_self_baseline_unknown_and_unresolved_stay_explicitly_reported() {
    let baseline_model = justify_model(keyword_value("baseline"), Some(keyword_value("baseline")));
    for shared in [true, false] {
        let report = analyze_for_layout(&baseline_model, &env(), shared);
        for property in ["justifyItems", "justifySelf"] {
            let issue = report
                .unrenderable
                .iter()
                .find(|item| item.property == property)
                .unwrap_or_else(|| {
                    panic!("shared={shared} must report {property}:baseline as unrenderable")
                });
            assert!(
                issue.reason.contains("baseline"),
                "shared={shared} {property}: {issue:?}"
            );
        }
    }

    let unknown_model = justify_model(keyword_value("left"), Some(keyword_value("self-end")));
    let unknown_report = analyze_model(&unknown_model, &env());
    for property in ["justifyItems", "justifySelf"] {
        assert!(
            unknown_report
                .unrenderable
                .iter()
                .any(|item| item.property == property),
            "shared mode must report unknown {property} keyword: {unknown_report:?}"
        );
    }

    let unresolved_model = justify_model(
        json!({"kind": "unresolved", "raw": "safe center"}),
        Some(json!({"kind": "unresolved", "raw": "legacy right"})),
    );
    let unresolved_report = analyze_model(&unresolved_model, &env());
    for property in ["justifyItems", "justifySelf"] {
        assert!(
            unresolved_report
                .unresolved
                .iter()
                .any(|item| item.property == property),
            "shared mode must preserve unresolved {property}: {unresolved_report:?}"
        );
    }
}
