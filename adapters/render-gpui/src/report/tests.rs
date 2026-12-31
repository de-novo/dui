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
        dui_layout::turns::finish(collect_report_node(
            false,
            root,
            &BTreeMap::new(),
            &BTreeMap::new(),
            &env(),
            &mut report,
            &BTreeMap::new(),
        ));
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
}

#[test]
fn bounded_opacity_reports_refused_content_even_at_full_opacity() {
    let paint = decl("background", json!({"kind":"color", "value":"#ff0000"}));
    for alpha in [0.5, 1.0] {
        let mut model = proven_model(json!([
            decl("opacity", json!({"kind":"number","value":alpha})),
            decl("opacityCompositing", keyword_value("bounded-group")),
            paint,
        ]));
        model["components"][0]["root"]["children"] = json!([
            {"kind":"element","id":"box","tag":"div","style":[paint],"children":[]}
        ]);
        let supported = analyze_model(&model, &env());
        assert!(supported.unresolved.is_empty(), "{supported:?}");
        assert!(supported.unrenderable.is_empty(), "{supported:?}");

        model["components"][0]["root"]["children"][0]["tag"] = json!("video");
        let refused = analyze_model(&model, &env());
        assert!(
            refused
                .unrenderable
                .iter()
                .any(|issue| issue.property == "opacityCompositing"
                    && issue.reason.contains("CPU group raster")),
            "{refused:?}"
        );
    }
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
fn a_ratio_that_layout_follows_is_no_issue() {
    let ratio = json!([decl(
        "aspectRatio",
        json!({ "kind": "number", "value": 1.5 })
    )]);
    let report = analyze_model(&proven_model(ratio), &env());
    assert!(report.unrenderable.is_empty(), "{:?}", report.unrenderable);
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
    // The shared layout draws a list-marker image through the item's model marker, which
    // reports its own content (`listMarkerContent`).
    let image = proven_model(json!([decl(
        "listStyleImage",
        json!({"kind": "image", "paint": {"kind": "image",
            "reference": {"kind": "project", "path": "x.png"}}})
    )]));
    let shared = analyze_model(&image, &env());
    assert!(
        shared
            .unrenderable
            .iter()
            .all(|item| item.property != "listStyleImage"),
        "{shared:?}"
    );
    // The shared painter tracks shaped glyphs.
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
}

#[test]
fn text_styles_the_layout_applies_are_not_false_unrenderable() {
    let px = |value: i32| json!({"kind": "length", "value": value, "unit": "px"});
    let model = proven_model(json!([
        decl("bidiMode", keyword_value("isolate")),
        decl("contentLanguage", keyword_value("\"en\"")),
        decl("shadowX", px(20)),
        decl("shadowBlur", px(20)),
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
fn only_a_shadow_chrome_draws_unevenly_is_named() {
    let named = |shadow: &str| {
        let model = proven_model(json!([decl("boxShadow", keyword_value(shadow))]));
        unrenderable_properties(&analyze_model(&model, &env())).len()
    };
    assert_eq!(named("5px 2.5px 2.5px 1.25px #bf0040ff"), 1);
    assert_eq!(named("10px 5px 5px 2.5px #800080ff"), 0);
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
    // Unresolved source text is never a declaration, even when it looks like a keyword.
    for text in ["var(--x)", "from-font", "auto"] {
        let model = proven_model(json!([
            decl("textDecorationLine", keyword_value("underline")),
            decl(
                "textDecorationThickness",
                json!({"kind": "unresolved", "text": text, "reason": "unknown input"}),
            ),
        ]));
        assert_eq!(analyze_model(&model, &env()).unresolved.len(), 1);
    }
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
fn shared_mode_accepts_proven_justify_items_and_self() {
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
        }
    }
}

#[test]
fn justify_items_and_self_baseline_unknown_and_unresolved_stay_explicitly_reported() {
    let baseline_model = justify_model(keyword_value("baseline"), Some(keyword_value("baseline")));
    let report = analyze_model(&baseline_model, &env());
    for property in ["justifyItems", "justifySelf"] {
        let issue = report
            .unrenderable
            .iter()
            .find(|item| item.property == property)
            .unwrap_or_else(|| panic!("the report must name {property}:baseline as unrenderable"));
        assert!(issue.reason.contains("baseline"), "{property}: {issue:?}");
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

#[test]
fn a_page_that_asks_for_no_text_inflation_has_no_limit() {
    // Regression: `text-size-adjust: 100%`, which many style resets set, was called
    // unrenderable, though a browser draws the same page without it.
    let wide = RenderEnv {
        width: 1440.0,
        height: 920.0,
        ..env()
    };
    let limits = |value: Value, env: &RenderEnv| {
        analyze_model(&proven_model(json!([decl("textSizeAdjust", value)])), env).unrenderable
    };
    let percentage = |factor: f64| json!({"kind":"number","value":factor});
    for size in [&env(), &wide] {
        for value in [
            percentage(1.0),
            keyword_value("none"),
            keyword_value("auto"),
        ] {
            assert_eq!(limits(value.clone(), size), [], "{value}");
        }
    }
    // Only a phone changes the text by another percentage.
    assert_eq!(limits(percentage(0.8), &wide), []);
    let phone = limits(percentage(0.8), &env());
    assert_eq!(phone.len(), 1, "{phone:?}");
}

#[test]
fn a_reason_says_unrenderable_only_by_its_kind() {
    let report = analyze_model(
        &proven_model(json!([decl("textTransform", keyword_value("full-width"))])),
        &env(),
    );
    assert_eq!(report.unrenderable.len(), 1, "{report:?}");
    let issue = &report.unrenderable[0];
    assert!(issue.unrenderable && !issue.reason.contains("unrenderable"));
}

#[test]
fn an_element_reports_the_same_reason_once() {
    // The number of issues with one reason is the number of elements it concerns.
    let mut report = RenderReport::default();
    let same = || unsupported("width", "no native GPUI API");
    report.push(same());
    let (start, other) = (report.mark(), "a second element");
    for item in [same(), unsupported("width", other), same()] {
        report.push(item);
    }
    report.settle_element(start);
    let reasons: Vec<_> = report.unrenderable.iter().map(|i| &*i.reason).collect();
    assert_eq!(reasons, ["no native GPUI API", "no native GPUI API", other]);
}

/// A red line in a drawing, whose element has the copies of inherited styles that an executed
/// page gives it, and `more` styles of its own.
fn line_in_a_drawing(more: Value) -> Value {
    let stroke = |copied: bool| {
        let mut width = decl(
            "strokeWidth",
            json!({"kind":"length","value":2,"unit":"px"}),
        );
        let mut paint = decl("strokePaint", json!({"kind":"color","value":"#ff0000"}));
        if copied {
            width["provenance"] = json!("inherited");
            paint["provenance"] = json!("inherited");
        }
        vec![width, paint]
    };
    let mut own = stroke(true);
    own.extend(more.as_array().expect("styles").iter().cloned());
    json!({
        "documentStyle":{"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"light"},
        "components":[{"root":{"kind":"element","id":"svg","tag":"svg","style":stroke(false),
            "props":{"width":{"kind":"literal","value":32},"height":{"kind":"literal","value":16}},
            "children":[{"kind":"element","id":"line","tag":"path","children":[],"style":own,
                "props":{"d":{"kind":"literal","value":"m9 18 6-6-6-6"}}}]}}]
    })
}

fn reported(model: &Value) -> Vec<(String, String)> {
    let report = analyze_model(model, &env());
    let issues = report.unrenderable.into_iter().chain(report.unresolved);
    issues.map(|item| (item.property, item.reason)).collect()
}

#[test]
fn a_copy_of_an_inherited_stroke_is_drawn_and_not_reported() {
    // Regression: every line of an icon was called unrenderable, though it was drawn.
    assert_eq!(reported(&line_in_a_drawing(json!([]))), []);
}

#[test]
fn an_outline_drawn_from_its_attribute_is_not_unresolved() {
    let untyped = |text: &str| {
        let value = json!({"kind":"unresolved","text":text,"reason":"Unsupported d value"});
        line_in_a_drawing(json!([decl("pathData", value)]))
    };
    assert_eq!(reported(&untyped("m9 18 6-6-6-6")), []);
    // Another outline than that of the attribute is not drawn.
    let other = reported(&untyped("var(--outline)"));
    assert_eq!(other.len(), 1, "{other:?}");
    assert_eq!(other[0].0, "pathData");
}

#[test]
fn styles_that_only_the_layout_reads_are_not_unresolved() {
    let px = json!({"kind":"dimension","unit":"px","value":0});
    let spacing = json!({"kind":"borderSpacing","horizontal":px,"vertical":px});
    let axes = json!({"kind":"fontVariationAxes",
        "axes":[{"tag":"opsz","value":16,"origin":"optical-sizing"}]});
    let model = proven_model(json!([
        decl("borderSpacing", spacing),
        decl("fontVariationAxes", axes),
    ]));
    assert_eq!(reported(&model), []);
}

/// What the report says about an element with only this style.
fn retired_reasons(property: &str, value: Value) -> Vec<(String, String)> {
    let model = json!({
        "documentStyle":{"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"light"},
        "components":[{"root":{"kind":"element","id":"a","tag":"div","children":[],
            "style":[{"property":property,"value":value}]}}]
    });
    let report = analyze_model(&model, &env());
    let issues = report.unresolved.into_iter().chain(report.unrenderable);
    issues.map(|item| (item.property, item.reason)).collect()
}

#[test]
fn a_float_shape_of_a_saved_map_is_reported_unless_it_is_none() {
    let none = json!({"kind":"keyword","value":"none"});
    assert!(retired_reasons("wrapShape", none).is_empty());
    let circle = json!({"kind":"clipShape","clips":[
        {"shape":{"circle":{"radius":{"value":50,"unit":"percent"}}}}]});
    assert_eq!(
        retired_reasons("wrapShape", circle),
        [(
            "wrapShape".to_owned(),
            "dui no longer applies this style".to_owned()
        )]
    );
}

#[test]
fn a_retired_style_of_a_saved_map_is_reported_unless_it_is_initial() {
    use dui_core::source_model::{RETIRED_STYLES, SimpleInitial, StyleProperty, style_keywords};
    for property in RETIRED_STYLES {
        let Some(style) = property.simple() else {
            assert_eq!(*property, StyleProperty::WrapShape);
            continue;
        };
        let (initial, other) = match style.initial {
            SimpleInitial::Keyword("currentcolor") => (
                json!({"kind":"keyword","value":"currentcolor"}),
                json!({"kind":"color","value":"#ff0000"}),
            ),
            SimpleInitial::Keyword(initial) => {
                let other = style_keywords(*property)
                    .into_iter()
                    .find(|word| *word != initial)
                    .expect("another value");
                (
                    json!({"kind":"keyword","value":initial}),
                    json!({"kind":"keyword","value":other}),
                )
            }
            SimpleInitial::Px(initial) => (
                json!({"kind":"length","value":initial,"unit":"px"}),
                json!({"kind":"length","value":initial + 1.0,"unit":"px"}),
            ),
            SimpleInitial::Number(initial) => (
                json!({"kind":"number","value":initial}),
                json!({"kind":"number","value":initial + 1.0}),
            ),
            SimpleInitial::Px(initial) => {
                let px = |value: f64| json!({"kind":"length","value":value,"unit":"px"});
                (px(initial), px(initial + 1.0))
            }
            other => panic!("{}: no sample for {other:?}", style.name),
        };
        assert!(
            retired_reasons(style.name, initial).is_empty(),
            "{}",
            style.name
        );
        assert_eq!(
            retired_reasons(style.name, other),
            [(
                style.name.to_owned(),
                "dui no longer applies this style".to_owned()
            )]
        );
    }
}

#[test]
fn an_unknown_position_or_inset_of_a_sticky_or_fixed_box_is_reported() {
    // #1017: dui draws such a box by what is known, so the report has to name what is not.
    let open = json!({"kind":"unresolved","text":"var(--place)","reason":"not proven"});
    let zero = json!({"kind":"length","value":0,"unit":"px"});
    let word = |value: &str| json!({"kind":"keyword","value":value});
    let names = |position: &Value, top: &Value| {
        let model = json!({
            "documentStyle":{"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"light"},
            "components":[{"root":{"kind":"element","id":"box","tag":"div","children":[],"style":[
                {"property":"position","value":position},
                {"property":"top","value":top}
            ]}}]
        });
        let found = reported(&model).into_iter();
        found
            .filter(|(name, _)| name == "position" || name == "top")
            .map(|(name, reason)| (name, reason.contains("not proven")))
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&open, &zero), [("position".to_owned(), true)]);
    for scheme in ["sticky", "fixed"] {
        assert_eq!(names(&word(scheme), &open), [("top".to_owned(), true)]);
        assert_eq!(names(&word(scheme), &zero), []);
    }
}

#[test]
fn an_unknown_value_is_reported_by_its_name_and_reason() {
    // dui draws the element without the value, so the picture alone does not say what is missing.
    let missing = |tag: &str, property: &str| {
        let open = json!({"kind":"unresolved","text":"var(--open)","reason":"not proven"});
        let model = json!({
            "documentStyle":{"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"light"},
            "components":[{"root":{"kind":"element","id":"box","tag":tag,
                "style":[{"property":property,"value":open}],
                "children":[{"kind":"text","id":"words","value":"Words"}]}}]
        });
        !reported(&model)
            .iter()
            .any(|(name, reason)| name == property && reason.contains("not proven"))
    };
    let of_a_box = [
        "background",
        "color",
        "width",
        "display",
        "visibility",
        "outlineStyle",
        "outlineColor",
        "overflowWrap",
        "transform",
        "transformOriginX",
        "gridAutoFlow",
        "columnCount",
        "fontSize",
        "lineHeight",
        "opacity",
    ];
    let silent = |tag: &'static str, all: &[&'static str]| {
        let left = all.iter().copied().filter(|name| missing(tag, name));
        left.collect::<Vec<_>>()
    };
    assert_eq!(silent("div", &of_a_box), Vec::<&str>::new());
    let of_an_image = ["replacedContentFit", "replacedContentPosition", "height"];
    assert_eq!(silent("img", &of_an_image), Vec::<&str>::new());
    assert_eq!(silent("a", &["color"]), Vec::<&str>::new());
    assert_eq!(silent("li", &["listStyleType"]), Vec::<&str>::new());
}
