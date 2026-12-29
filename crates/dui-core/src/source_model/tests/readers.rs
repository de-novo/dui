//! Which reader a document needs for what it uses.

use super::super::*;
use super::{Mutation, reference, rust_errors};
use serde_json::{Value, json};

pub(super) fn additive_v1_document() -> Value {
    let mut document = reference();
    let location = document["components"][0]["root"]["location"].clone();
    let target = document["components"][0]["root"]["id"]
        .as_str()
        .expect("root id")
        .to_owned();
    let declaration = |property: &str, value: Value| {
        json!({
            "property": property,
            "value": value,
            "from": {"syntax": "modifier", "text": property, "location": location.clone()}
        })
    };
    let length = |value: f64, unit: &str| json!({"kind": "length", "value": value, "unit": unit});
    let additions = [
        declaration("overflowY", json!({"kind": "keyword", "value": "scroll"})),
        declaration(
            "writingDirection",
            json!({"kind": "keyword", "value": "rtl"}),
        ),
        declaration(
            "boxSizing",
            json!({"kind": "keyword", "value": "border-box"}),
        ),
        declaration("gridAutoFlow", json!({"kind":"keyword","value":"column"})),
        declaration(
            "gridAutoRows",
            json!({"kind":"tracks","tracks":["min-content"]}),
        ),
        declaration(
            "gridAutoColumns",
            json!({"kind":"tracks","tracks":[{"value":12,"unit":"px"},"auto"]}),
        ),
        declaration(
            "gridTemplateColumns",
            json!({"kind": "tracks", "tracks": [
                {"value": 120, "unit": "px"},
                {"fr": 1},
                "auto",
                "min-content",
                "max-content",
                {"min": {"value": 10, "unit": "sp"}, "max": {"fr": 2}}
            ]}),
        ),
        declaration(
            "gridTemplateRows",
            json!({"kind": "tracks", "tracks": [
                {"min": "auto", "max": {"value": 20, "unit": "sp"}}
            ]}),
        ),
        declaration("gridColumnStart", json!({"kind": "number", "value": 1})),
        declaration("gridColumnEnd", json!({"kind": "number", "value": -1})),
        declaration("gridColumnSpan", json!({"kind": "number", "value": 2})),
        declaration("gridRowStart", json!({"kind": "keyword", "value": "auto"})),
        declaration("gridRowEnd", json!({"kind": "keyword", "value": "auto"})),
        declaration("gridRowSpan", json!({"kind": "number", "value": 1})),
        declaration(
            "transform",
            json!({"kind": "transforms", "operations": [
                {"translate": {"x": {"value": 2, "unit": "sp"}, "y": {"value": 4, "unit": "px"}}},
                {"scale": {"x": 1, "y": 1.5}},
                {"rotate": {"degrees": 15}}
            ]}),
        ),
        declaration("transformOriginX", length(50.0, "percent")),
        declaration("transformOriginY", length(8.0, "sp")),
        declaration("isolation", json!({"kind": "keyword", "value": "isolate"})),
        declaration(
            "fontOpticalSize",
            json!({"kind": "keyword", "value": "auto"}),
        ),
        declaration("lineSpacing", length(1.5, "sp")),
        declaration("maxWidth", length(2.0, "ch")),
        declaration("tableLayout", json!({"kind": "keyword", "value": "fixed"})),
        declaration(
            "borderSpacing",
            json!({"kind": "borderSpacing",
                "horizontal": {"kind": "dimension", "value": 2, "unit": "px"},
                "vertical": {"kind": "dimension", "value": 4, "unit": "px"}
            }),
        ),
        declaration(
            "justifyItems",
            json!({"kind": "keyword", "value": "center"}),
        ),
        declaration("justifySelf", json!({"kind": "keyword", "value": "auto"})),
        declaration("alignSelf", json!({"kind": "keyword", "value": "end"})),
        declaration(
            "alignContent",
            json!({"kind": "keyword", "value": "spaceBetween"}),
        ),
    ];
    document["components"][0]["root"]["style"]
        .as_array_mut()
        .expect("style")
        .extend(additions);
    document["components"][0]["root"]["role"] = json!("container");
    document["components"][0]["root"]["children"]
        .as_array_mut()
        .expect("children")
        .push(json!({
            "kind": "layer",
            "id": format!("{target}/layer"),
            "style": [declaration("isolation", json!({"kind": "keyword", "value": "isolate"}))],
            "from": {"syntax": "modifier", "text": "padding(8)", "location": location.clone()},
            "children": [{
                "kind": "element",
                "id": format!("{target}/layer/box"),
                "tag": "div",
                "role": "button",
                "location": location.clone()
            }],
            "location": location.clone()
        }));
    let state = document["components"][0]["root"]["children"]
        .as_array()
        .expect("children")
        .iter()
        .find(|node| node["kind"] == "branch")
        .expect("branch")["on"]
        .clone();
    let motion_location = location.clone();
    let motion = |id: &str, trigger: Value| {
        json!({
            "id": id,
            "target": target,
            "property": "width",
            "trigger": trigger,
            "from": length(10.0, "px"),
            "to": length(20.0, "sp"),
            "durationMs": 300,
            "delayMs": 25,
            "easing": {"kind": "cubicBezier", "points": [0.2, 0, 0, 1]},
            "iterations": 2,
            "reducedMotion": {"kind": "replacement", "value": length(20.0, "px")},
            "location": motion_location.clone()
        })
    };
    document["motion"] = json!([
        motion("motion-01-gesture", json!({"kind": "gesture"})),
        motion(
            "motion-02-presence",
            json!({"kind": "presence", "phase": "enter"})
        ),
        motion("motion-03-scroll", json!({"kind": "scroll"})),
        motion(
            "motion-04-state",
            json!({"kind": "state", "condition": {"expr": state}})
        ),
    ]);
    document
}

#[test]
fn additive_v1_properties_layer_role_sp_motion_and_capabilities_round_trip() {
    let document = additive_v1_document();
    let text = document.to_string();
    let model = SourceModel::from_json(&text).expect("additive v1 model is valid");
    assert_eq!(model.motion.len(), 4);
    let required = model.required_features();
    for feature in [
        ReaderFeature::StyleProperty(StyleProperty::OverflowY),
        ReaderFeature::StyleProperty(StyleProperty::WritingDirection),
        ReaderFeature::StyleProperty(StyleProperty::BoxSizing),
        ReaderFeature::StyleProperty(StyleProperty::GridTemplateColumns),
        ReaderFeature::StyleProperty(StyleProperty::GridAutoFlow),
        ReaderFeature::StyleProperty(StyleProperty::GridAutoColumns),
        ReaderFeature::StyleProperty(StyleProperty::GridAutoRows),
        ReaderFeature::StyleProperty(StyleProperty::Transform),
        ReaderFeature::StyleProperty(StyleProperty::LineSpacing),
        ReaderFeature::StyleProperty(StyleProperty::JustifyItems),
        ReaderFeature::StyleProperty(StyleProperty::JustifySelf),
        ReaderFeature::StyleProperty(StyleProperty::AlignSelf),
        ReaderFeature::StyleProperty(StyleProperty::AlignContent),
        ReaderFeature::StyleProperty(StyleProperty::TableLayout),
        ReaderFeature::StyleProperty(StyleProperty::BorderSpacing),
        ReaderFeature::SpLength,
        ReaderFeature::FontRelativeLength,
        ReaderFeature::TracksValue,
        ReaderFeature::TransformsValue,
        ReaderFeature::LayerNode,
        ReaderFeature::ElementRole,
        ReaderFeature::Motion,
    ] {
        assert!(required.contains(&feature), "missing {feature:?}");
    }
    let serialized = model.to_json().expect("serializes");
    assert!(serialized.contains(r#""durationMs": 300"#));
    assert!(serialized.contains(r#""unit": "sp""#));
    let reparsed = SourceModel::from_json(&serialized).expect("round trip");
    assert_eq!(reparsed, model);
}

#[test]
fn background_clip_and_substituted_unmodeled_values_require_aware_readers() {
    let mut doc = reference();
    let root = &mut doc["components"][0]["root"];
    root["style"][0]["property"] = json!("backgroundClip");
    root["style"][0]["value"] = json!({"kind":"keyword","value":"padding-box"});
    root["unmodeledStyle"] = json!([{
        "cssProperty":"outline-width","text":"outline-width:var(--gap)",
        "syntax":"stylesheet","affectsPaint":true,"affectsLayout":true,
        "location":root["location"]
    }]);
    let legacy = SourceModel::from_json(&doc.to_string()).expect("no spacing substitution");
    assert!(
        !legacy
            .required_features()
            .contains(&ReaderFeature::SubstitutedStyleValue)
    );
    let field = &mut doc["components"][0]["root"]["unmodeledStyle"][0]["substitutedValue"];
    *field = json!("2px");
    let serialized = doc.to_string();
    let model = SourceModel::from_json(&serialized).expect("current reader");
    let features = model.required_features();
    assert!(features.contains(&ReaderFeature::StyleProperty(StyleProperty::BackgroundClip)));
    assert!(features.contains(&ReaderFeature::SubstitutedStyleValue));
    let errors = SourceModel::from_json_with_capabilities(&serialized, &ReaderCapabilities::base())
        .expect_err("base reader");
    assert!(errors.iter().any(|e| e.message.contains("BackgroundClip")));
    assert!(
        errors
            .iter()
            .any(|e| e.pointer.ends_with("/unmodeledStyle/0/substitutedValue"))
    );
    doc["components"][0]["root"]["unmodeledStyle"][0]["substitutedValue"] = json!("x".repeat(513));
    assert!(!rust_errors(&doc).is_empty());
}

#[test]
fn unresolved_style_property_requires_an_aware_reader() {
    let mut doc = reference();
    let location = doc["components"][0]["root"]["location"].clone();
    doc["components"][0]["root"]["unresolvedStyle"] = json!([{
        "syntax":"stylesheet",
        "text":"scrollbar-width: unproven cascade winner",
        "reason":"unsupported selector or at-rule evidence: @supports",
        "location":location
    }]);
    let legacy = SourceModel::from_json(&doc.to_string()).expect("no unresolved property");
    assert!(
        !legacy
            .required_features()
            .contains(&ReaderFeature::UnresolvedStyleProperty)
    );
    doc["components"][0]["root"]["unresolvedStyle"][0]["cssProperty"] = json!("scrollbar-width");
    let serialized = doc.to_string();
    let model = SourceModel::from_json(&serialized).expect("current reader");
    assert!(
        model
            .required_features()
            .contains(&ReaderFeature::UnresolvedStyleProperty)
    );
    let errors = SourceModel::from_json_with_capabilities(&serialized, &ReaderCapabilities::base())
        .expect_err("base reader");
    assert!(errors.iter().any(|e| {
        e.pointer.ends_with("/unresolvedStyle/0/cssProperty")
            && e.message.contains("UnresolvedStyleProperty")
    }));
}

#[test]
fn added_keywords_require_a_new_reader_only_on_their_own_property() {
    let mut doc = reference();
    let feature = ReaderFeature::JustifyContentStretch;
    for (property, value, required) in [
        ("justifyContent", "start", false),
        ("alignContent", "stretch", false),
        ("justifyContent", "stretch", true),
    ] {
        let style = &mut doc["components"][0]["root"]["style"][0];
        style["property"] = json!(property);
        style["value"] = json!({"kind":"keyword", "value":value});
        let serialized = doc.to_string();
        let model = SourceModel::from_json(&serialized).expect("current reader");
        assert_eq!(model.required_features().contains(&feature), required);
        if required {
            let errors =
                SourceModel::from_json_with_capabilities(&serialized, &ReaderCapabilities::base())
                    .expect_err("strict base reader");
            assert!(
                errors
                    .iter()
                    .any(|e| e.message.contains("JustifyContentStretch")
                        && e.pointer.ends_with("/style/0/value"))
            );
        }
    }
    doc["components"][0]["root"]["style"][0]["value"]["value"] = json!("baseline");
    assert!(!rust_errors(&doc).is_empty());
    for (value, required) in [("fixed", false), ("grow", true)] {
        let style = &mut doc["components"][0]["root"]["style"][0];
        style["property"] = json!("tableLayout");
        style["value"] = json!({"kind":"keyword", "value":value});
        let features = SourceModel::from_json(&doc.to_string())
            .expect("current reader")
            .required_features();
        assert_eq!(features.contains(&ReaderFeature::TableLayoutGrow), required);
    }
    for (property, value, required) in [
        ("replacedContentFit", "cover", false),
        ("replacedContentFit", "fit-width", true),
        ("verticalAlign", "text-middle", true),
        ("wordBreak", "auto-phrase", true),
        ("gridAutoFlow", "row-lanes", true),
    ] {
        let style = &mut doc["components"][0]["root"]["style"][0];
        style["property"] = json!(property);
        style["value"] = json!({"kind":"keyword", "value":value});
        let features = SourceModel::from_json(&doc.to_string())
            .expect("current reader")
            .required_features();
        let feature = ReaderFeature::NativeStyleKeyword;
        assert_eq!(features.contains(&feature), required);
    }
    for (value, required) in [("wrap", false), ("wrap-reverse", true)] {
        let style = &mut doc["components"][0]["root"]["style"][0];
        style["property"] = json!("wrap");
        style["value"] = json!({"kind":"keyword", "value":value});
        let model = SourceModel::from_json(&doc.to_string()).expect("current reader");
        assert_eq!(
            model
                .required_features()
                .contains(&ReaderFeature::FlexWrapReverse),
            required
        );
    }
    for value in ["balance", "balance-reverse"] {
        doc["components"][0]["root"]["style"][0]["value"]["value"] = json!(value);
        let model = SourceModel::from_json(&doc.to_string()).expect("current reader");
        assert!(
            model
                .required_features()
                .contains(&ReaderFeature::FlexWrapBalance)
        );
    }
}

#[test]
fn text_shadows_require_an_aware_reader_and_typed_non_percentage_layers() {
    let mut doc = reference();
    let style = &mut doc["components"][0]["root"]["style"][0];
    let layer = json!({"x":{"value":-1,"unit":"px"}, "y":{"value":3,"unit":"em"},
        "blur":{"value":0,"unit":"px"}, "color":"#10203040"});
    style["property"] = json!("textShadow");
    style["value"] = json!({"kind":"textShadows","layers":[layer]});
    let text = doc.to_string();
    let model = SourceModel::from_json(&text).expect("typed shadows");
    assert!(
        model
            .required_features()
            .contains(&ReaderFeature::StyleProperty(StyleProperty::TextShadow))
    );
    let errors = SourceModel::from_json_with_capabilities(&text, &ReaderCapabilities::base())
        .expect_err("old reader");
    assert!(errors.iter().any(|e| e.message.contains("TextShadow")));
    for (path, value) in [
        ("/value/layers/0/blur/value", json!(-1)),
        ("/value/layers/0/x/unit", json!("percent")),
        ("/value/layers/0/color", json!("red")),
        (
            "/value/layers",
            json!(vec![layer.clone(); MAX_TEXT_SHADOWS + 1]),
        ),
        ("/property", json!("color")),
        ("/value", json!({"kind":"keyword","value":"0 4px red"})),
    ] {
        let mut bad = doc.clone();
        *bad["components"][0]["root"]["style"][0]
            .pointer_mut(path)
            .expect("pointer") = value;
        assert!(!rust_errors(&bad).is_empty(), "{path}");
    }
}

#[test]
fn word_break_requires_an_aware_reader_and_its_own_keywords() {
    let mut doc = reference();
    let style = &mut doc["components"][0]["root"]["style"][0];
    style["property"] = json!("wordBreak");
    style["value"] = json!({"kind":"keyword", "value":"break-all"});
    let json = doc.to_string();
    SourceModel::from_json(&json).expect("current reader");
    let errors = SourceModel::from_json_with_capabilities(&json, &ReaderCapabilities::base())
        .expect_err("old reader");
    assert!(errors.iter().any(|e| e.message.contains("WordBreak")));
    doc["components"][0]["root"]["style"][0]["value"]["value"] = json!("anywhere");
    assert!(!rust_errors(&doc).is_empty());
}

#[test]
fn outline_properties_are_additive_reader_features() {
    let mut doc = reference();
    let style = doc["components"][0]["root"]["style"]
        .as_array_mut()
        .expect("root style");
    for (property, value) in [
        ("outlineColor", json!({"kind":"color","value":"#112233"})),
        ("outlineStyle", json!({"kind":"keyword","value":"solid"})),
        (
            "outlineWidth",
            json!({"kind":"length","value":3,"unit":"px"}),
        ),
        (
            "outlineOffset",
            json!({"kind":"length","value":-2,"unit":"px"}),
        ),
    ] {
        style.push(json!({
            "property": property,
            "value": value,
            "from": {
                "syntax": "inline",
                "text": format!("{property}: fixture"),
                "location": {"file":"src/App.tsx","line":1,"column":1,"start":0,"end":1}
            }
        }));
    }
    let serialized = doc.to_string();
    let model = SourceModel::from_json(&serialized).expect("current reader accepts outlines");
    for property in [
        StyleProperty::OutlineColor,
        StyleProperty::OutlineStyle,
        StyleProperty::OutlineWidth,
        StyleProperty::OutlineOffset,
    ] {
        assert!(
            model
                .required_features()
                .contains(&ReaderFeature::StyleProperty(property)),
            "{property:?} must be negotiated as additive"
        );
    }
    let errors = SourceModel::from_json_with_capabilities(&serialized, &ReaderCapabilities::base())
        .expect_err("strict base reader rejects additive outlines");
    for property in [
        "OutlineColor",
        "OutlineStyle",
        "OutlineWidth",
        "OutlineOffset",
    ] {
        assert!(
            errors.iter().any(|error| error.message.contains(property)),
            "base reader must name {property}: {errors:?}"
        );
    }
}

#[test]
fn replaced_content_properties_require_aware_readers() {
    let mut doc = reference();
    for (property, value, feature) in [
        (
            "replacedContentFit",
            json!({"kind":"keyword", "value":"cover"}),
            ReaderFeature::StyleProperty(StyleProperty::ReplacedContentFit),
        ),
        (
            "replacedContentPosition",
            json!({
                "kind":"position",
                "x":{"alignment":1.0,"offset":{"value":-10.0,"unit":"px"}},
                "y":{"alignment":0.5}
            }),
            ReaderFeature::StyleProperty(StyleProperty::ReplacedContentPosition),
        ),
    ] {
        let style = &mut doc["components"][0]["root"]["style"][0];
        style["property"] = json!(property);
        style["value"] = value;
        let serialized = doc.to_string();
        let model = SourceModel::from_json(&serialized).expect("current reader");
        assert!(model.required_features().contains(&feature));
        let errors =
            SourceModel::from_json_with_capabilities(&serialized, &ReaderCapabilities::base())
                .expect_err("strict base reader");
        assert!(
            errors
                .iter()
                .any(|error| error.message.contains("ReplacedContent")),
            "missing replaced-content feature error: {errors:?}"
        );
    }
}

#[test]
fn strict_base_reader_rejects_additive_features_cleanly() {
    let text = additive_v1_document().to_string();
    let errors = SourceModel::from_json_with_capabilities(&text, &ReaderCapabilities::base())
        .expect_err("base reader lacks additive features");
    assert!(
        errors
            .iter()
            .any(|error| error.message.contains("unsupported additive feature"))
    );
    assert!(
        errors
            .iter()
            .any(|error| error.pointer.starts_with("/motion/"))
    );

    let mut partial = ReaderCapabilities::base();
    for feature in [
        ReaderFeature::StyleProperty(StyleProperty::OverflowY),
        ReaderFeature::StyleProperty(StyleProperty::WritingDirection),
        ReaderFeature::StyleProperty(StyleProperty::BoxSizing),
        ReaderFeature::StyleProperty(StyleProperty::GridTemplateColumns),
        ReaderFeature::StyleProperty(StyleProperty::GridAutoFlow),
        ReaderFeature::StyleProperty(StyleProperty::GridAutoColumns),
        ReaderFeature::StyleProperty(StyleProperty::GridAutoRows),
        ReaderFeature::StyleProperty(StyleProperty::GridTemplateRows),
        ReaderFeature::StyleProperty(StyleProperty::GridColumnStart),
        ReaderFeature::StyleProperty(StyleProperty::GridColumnEnd),
        ReaderFeature::StyleProperty(StyleProperty::GridColumnSpan),
        ReaderFeature::StyleProperty(StyleProperty::GridRowStart),
        ReaderFeature::StyleProperty(StyleProperty::GridRowEnd),
        ReaderFeature::StyleProperty(StyleProperty::GridRowSpan),
        ReaderFeature::StyleProperty(StyleProperty::Transform),
        ReaderFeature::StyleProperty(StyleProperty::TransformOriginX),
        ReaderFeature::StyleProperty(StyleProperty::TransformOriginY),
        ReaderFeature::StyleProperty(StyleProperty::Isolation),
        ReaderFeature::StyleProperty(StyleProperty::FontOpticalSize),
        ReaderFeature::StyleProperty(StyleProperty::LineSpacing),
        ReaderFeature::StyleProperty(StyleProperty::JustifyItems),
        ReaderFeature::StyleProperty(StyleProperty::JustifySelf),
        ReaderFeature::StyleProperty(StyleProperty::AlignSelf),
        ReaderFeature::StyleProperty(StyleProperty::AlignContent),
        ReaderFeature::StyleProperty(StyleProperty::TableLayout),
        ReaderFeature::StyleProperty(StyleProperty::BorderSpacing),
        ReaderFeature::SpLength,
        ReaderFeature::FontRelativeLength,
        ReaderFeature::TracksValue,
        ReaderFeature::TransformsValue,
        ReaderFeature::LayerNode,
        ReaderFeature::ElementRole,
    ] {
        partial = partial.with_feature(feature);
    }
    let errors = SourceModel::from_json_with_capabilities(&text, &partial)
        .expect_err("motion was not declared");
    assert_eq!(errors.len(), 1);
    assert!(errors[0].message.contains("Motion"));
}

#[test]
fn reader_rejects_invalid_additive_values_and_references() {
    let cases: Vec<(&str, &str, Mutation)> = vec![
        (
            "grid span below one",
            "not a value for",
            Box::new(|d| {
                for style in d["components"][0]["root"]["style"]
                    .as_array_mut()
                    .expect("style")
                {
                    if style["property"] == "gridColumnSpan" {
                        style["value"] = json!({"kind": "number", "value": 0});
                    }
                }
            }),
        ),
        (
            "zero grid end",
            "not a value for",
            Box::new(|d| {
                for style in d["components"][0]["root"]["style"]
                    .as_array_mut()
                    .expect("style")
                {
                    if style["property"] == "gridColumnEnd" {
                        style["value"] = json!({"kind": "number", "value": 0});
                    }
                }
            }),
        ),
        (
            "fractional grid start",
            "not a value for",
            Box::new(|d| {
                for style in d["components"][0]["root"]["style"]
                    .as_array_mut()
                    .expect("style")
                {
                    if style["property"] == "gridColumnStart" {
                        style["value"] = json!({"kind": "number", "value": 1.5});
                    }
                }
            }),
        ),
        (
            "invalid self alignment",
            "not a value for",
            Box::new(|d| {
                for style in d["components"][0]["root"]["style"]
                    .as_array_mut()
                    .expect("style")
                {
                    if style["property"] == "alignSelf" {
                        style["value"] = json!({"kind": "keyword", "value": "spaceBetween"});
                    }
                }
            }),
        ),
        (
            "empty tracks",
            "must list at least one track",
            Box::new(|d| {
                for style in d["components"][0]["root"]["style"]
                    .as_array_mut()
                    .expect("style")
                {
                    if style["property"] == "gridTemplateColumns" {
                        style["value"]["tracks"] = json!([]);
                    }
                }
            }),
        ),
        (
            "transform on a length property",
            "not a value for",
            Box::new(|d| {
                for style in d["components"][0]["root"]["style"]
                    .as_array_mut()
                    .expect("style")
                {
                    if style["property"] == "transform" {
                        style["property"] = json!("width");
                    }
                }
            }),
        ),
        (
            "layer without a child",
            "exactly one child",
            Box::new(|d| {
                let layer = d["components"][0]["root"]["children"]
                    .as_array_mut()
                    .expect("children")
                    .iter_mut()
                    .find(|node| node["kind"] == "layer")
                    .expect("layer");
                layer["children"] = json!([]);
            }),
        ),
        (
            "motion target unknown",
            "unknown node",
            Box::new(|d| d["motion"][0]["target"] = json!("src/Orders.tsx#Missing")),
        ),
        (
            "motion value does not fit property",
            "not a value for",
            Box::new(|d| d["motion"][0]["property"] = json!("transform")),
        ),
        (
            "motion iterations not positive",
            "positive",
            Box::new(|d| d["motion"][0]["iterations"] = json!(0)),
        ),
        (
            "unsorted motion",
            "must sort after",
            Box::new(|d| {
                let motion = d["motion"].as_array_mut().expect("motion");
                motion.swap(0, 1);
            }),
        ),
    ];
    for (name, expected, mutate) in cases {
        let mut document = additive_v1_document();
        mutate(&mut document);
        let errors = rust_errors(&document);
        assert!(
            errors.iter().any(|error| error.contains(expected)),
            "{name}: expected {expected:?} in {errors:?}"
        );
    }
}

#[test]
fn reader_accepts_additive_document_context_and_length_refinement() {
    let mut document = reference();
    let location = document["components"][0]["root"]["location"].clone();
    document["documentStyle"] = json!({
        "root": {"style": [{
            "property": "fontSize",
            "value": {"kind": "length", "value": 62.5, "unit": "percent"},
            "from": {"syntax": "class", "text": "font-size: 62.5%;", "location": location}
        }]}
    });
    document["components"][0]["root"]["style"] = json!([{
        "property": "width",
        "value": {
            "kind": "unresolved",
            "text": "width: clamp(60px, 12vw, 150px);",
            "reason": "Viewport or clamp length is only available as a typed refinement",
            "refinement": {
                "kind": "clamp",
                "min": {"value": 60, "unit": "px"},
                "preferred": {"value": 12, "unit": "vw"},
                "max": {"value": 150, "unit": "px"}
            }
        },
        "from": {"syntax": "class", "text": "width: clamp(60px, 12vw, 150px);", "location": location}
    }]);
    let model = SourceModel::from_json(&document.to_string()).expect("additive model is valid");
    let Some(document_style) = model.document_style else {
        panic!("document style was not read");
    };
    assert_eq!(document_style.root.expect("root").style.len(), 1);
}

#[test]
fn decoration_thickness_accepts_keywords_and_legacy_refinements() {
    for keyword in ["auto", "from-font"] {
        assert!(accepts_style_value(
            StyleProperty::TextDecorationThickness,
            &StyleValue::Keyword {
                value: keyword.into()
            }
        ));

        let mut document = reference();
        let location = document["components"][0]["root"]["location"].clone();
        document["components"][0]["root"]["style"] = json!([{
            "property": "textDecorationThickness",
            "value": {
                "kind": "unresolved",
                "text": keyword,
                "reason": "font metrics are not proven",
                "refinement": {"kind": "keyword", "value": keyword}
            },
            "from": {"syntax": "stylesheet", "text": format!("text-decoration-thickness: {keyword}"), "location": location}
        }]);
        let errors = rust_errors(&document);
        assert!(errors.is_empty(), "{keyword} refinement: {errors:?}");

        document["components"][0]["root"]["style"][0]["value"] = json!({
            "kind": "keyword",
            "value": keyword
        });
        let errors = rust_errors(&document);
        assert!(errors.is_empty(), "{keyword}: {errors:?}");
        document["components"][0]["root"]["style"][0]["value"]["value"] = json!("font");
        assert!(
            rust_errors(&document)
                .iter()
                .any(|error| error.contains("not a value for"))
        );
    }
}
