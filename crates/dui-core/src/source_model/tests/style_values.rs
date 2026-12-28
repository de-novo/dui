//! The values of single style properties.

use super::super::*;
use super::readers::additive_v1_document;
use super::{reference, rust_errors};
use serde_json::{Value, json};

#[test]
fn image_urls_have_the_same_boundary_in_single_and_layered_paints() {
    for (url, accepted) in [
        ("data:image/svg+xml,%3Csvg%2F%3E", true),
        ("https://example.org/image.png", true),
        ("http://example.org/image.png", true),
        ("data:text/plain,example", false),
        ("file:///local", false),
    ] {
        let paint = json!({"kind":"image","reference":{"kind":"external","url":url}});
        for (property, value) in [
            ("listStyleImage", json!({"kind":"image","paint":paint})),
            (
                "fillLayers",
                json!({"kind":"fillLayers","layers":[{"paint":paint}]}),
            ),
        ] {
            let mut document = reference();
            let style = &mut document["components"][0]["root"]["style"][0];
            style["property"] = json!(property);
            style["value"] = value;
            let model = SourceModel::from_json(&document.to_string());
            assert_eq!(
                model.is_ok(),
                accepted,
                "{property} {url} {:?}",
                model.err()
            );
        }
    }
}

#[test]
fn border_spacing_rejects_percentage_axes() {
    let mut document = reference();
    let location = document["components"][0]["root"]["location"].clone();
    document["components"][0]["root"]["style"]
        .as_array_mut()
        .expect("style")
        .push(json!({
            "property": "borderSpacing",
            "value": {"kind": "borderSpacing",
                "horizontal": {"kind": "dimension", "value": 10, "unit": "percent"},
                "vertical": {"kind": "dimension", "value": 4, "unit": "px"}
            },
            "from": {"syntax": "modifier", "text": "border-spacing: 10% 4px", "location": location}
        }));
    let errors = rust_errors(&document);
    assert!(
        errors.iter().any(|error| error.contains("percentages")),
        "{errors:?}"
    );
}

#[test]
fn vertical_align_accepts_lengths_and_percentages() {
    for value in [
        StyleValue::Length {
            value: -2.0,
            unit: LengthUnit::Px,
        },
        StyleValue::Length {
            value: -0.125,
            unit: LengthUnit::Rem,
        },
        StyleValue::Length {
            value: 50.0,
            unit: LengthUnit::Percent,
        },
    ] {
        assert!(
            accepts_style_value(StyleProperty::VerticalAlign, &value),
            "expected vertical-align to accept {value:?}"
        );
    }
    assert!(!accepts_style_value(
        StyleProperty::VerticalAlign,
        &StyleValue::Number { value: 2.0 }
    ));
}

#[test]
fn direction_accepts_reversed_flex_keywords() {
    for keyword in ["row", "column", "row-reverse", "column-reverse", "overlay"] {
        assert!(
            accepts_style_value(
                StyleProperty::Direction,
                &StyleValue::Keyword {
                    value: keyword.into()
                }
            ),
            "expected direction to accept {keyword}"
        );
    }
    assert!(!accepts_style_value(
        StyleProperty::Direction,
        &StyleValue::Keyword {
            value: "diagonal".into()
        }
    ));
}

#[test]
fn only_maximum_sizes_accept_the_none_keyword() {
    let none = StyleValue::Keyword {
        value: "none".into(),
    };
    for property in [StyleProperty::MaxWidth, StyleProperty::MaxHeight] {
        assert!(validate::accepts(property, &none), "{property:?}");
    }
    for property in [
        StyleProperty::Width,
        StyleProperty::Height,
        StyleProperty::MinWidth,
        StyleProperty::MinHeight,
    ] {
        assert!(!validate::accepts(property, &none), "{property:?}");
    }
}

#[test]
fn multicol_properties_accept_spec_keywords_and_reject_invalid_counts() {
    let auto = StyleValue::Keyword {
        value: "auto".into(),
    };
    assert!(validate::accepts(StyleProperty::ColumnCount, &auto));
    assert!(validate::accepts(
        StyleProperty::ColumnCount,
        &StyleValue::Number { value: 3.0 }
    ));
    for invalid in [0.0, 0.5, 2.5] {
        assert!(!validate::accepts(
            StyleProperty::ColumnCount,
            &StyleValue::Number { value: invalid }
        ));
    }
    assert!(validate::accepts(StyleProperty::ColumnWidth, &auto));
    assert!(validate::accepts(
        StyleProperty::ColumnWidth,
        &StyleValue::Length {
            value: 12.0,
            unit: LengthUnit::Em,
        }
    ));
    for (property, keyword) in [
        (StyleProperty::ColumnFill, "balance"),
        (StyleProperty::ColumnFill, "auto"),
        (StyleProperty::ColumnSpan, "all"),
        (StyleProperty::BreakInside, "avoid-column"),
    ] {
        assert!(validate::accepts(
            property,
            &StyleValue::Keyword {
                value: keyword.into()
            }
        ));
    }
    assert!(!validate::accepts(
        StyleProperty::BreakInside,
        &StyleValue::Keyword {
            value: "sometimes".into()
        }
    ));
}

#[test]
fn scrollbar_properties_validate_roundtrip_and_negotiate() {
    let mut document = reference();
    let location = document["components"][0]["root"]["location"].clone();
    let style = document["components"][0]["root"]["style"]
        .as_array_mut()
        .expect("style");
    for declaration in [
        json!({
            "property":"scrollbarWidth",
            "value":{"kind":"keyword","value":"thin"},
            "from":{"syntax":"stylesheet","text":"scrollbar-width:thin","location":location}
        }),
        json!({
            "property":"scrollbarGutter",
            "value":{"kind":"keyword","value":"stable both-edges"},
            "from":{"syntax":"stylesheet","text":"scrollbar-gutter:stable both-edges","location":location}
        }),
        json!({
            "property":"scrollbarColor",
            "value":{
                "kind":"scrollbarColor",
                "thumb":"#112233",
                "thumbCss":"oklab(0.4 0.1 0.2)",
                "track":"#44556677"
            },
            "from":{"syntax":"stylesheet","text":"scrollbar-color:oklab(0.4 0.1 0.2) #44556677","location":location}
        }),
    ] {
        style.push(declaration);
    }
    let text = document.to_string();
    let model = SourceModel::from_json(&text).expect("scrollbar model is valid");
    let required = model.required_features();
    for property in [
        StyleProperty::ScrollbarWidth,
        StyleProperty::ScrollbarColor,
        StyleProperty::ScrollbarGutter,
    ] {
        assert!(
            required.contains(&ReaderFeature::StyleProperty(property)),
            "missing reader feature for {property:?}"
        );
    }
    let errors = SourceModel::from_json_with_capabilities(&text, &ReaderCapabilities::base())
        .expect_err("base reader must reject additive scrollbar properties");
    for name in ["ScrollbarWidth", "ScrollbarColor", "ScrollbarGutter"] {
        assert!(
            errors.iter().any(|error| error.message.contains(name)),
            "missing base-reader error for {name}: {errors:?}"
        );
    }
    let serialized = model.to_json().expect("serializes");
    assert!(serialized.contains(r#""kind": "scrollbarColor""#));
    assert!(serialized.contains(r#""thumbCss": "oklab(0.4 0.1 0.2)""#));
    let reparsed = SourceModel::from_json(&serialized).expect("round trip");
    assert_eq!(reparsed, model);

    assert!(validate::accepts(
        StyleProperty::ScrollbarColor,
        &StyleValue::Keyword {
            value: "auto".into()
        }
    ));
    assert!(!validate::accepts(
        StyleProperty::ScrollbarColor,
        &StyleValue::Color {
            value: "#112233".into(),
            css: None
        }
    ));
    assert!(!validate::accepts(
        StyleProperty::ScrollbarWidth,
        &StyleValue::Keyword {
            value: "wide".into()
        }
    ));
    assert!(!validate::accepts(
        StyleProperty::ScrollbarGutter,
        &StyleValue::Keyword {
            value: "both-edges".into()
        }
    ));

    let mut invalid = document.clone();
    invalid["components"][0]["root"]["style"]
        .as_array_mut()
        .expect("style")
        .last_mut()
        .expect("scrollbar-color declaration")["value"]["thumb"] = json!("red");
    let errors = rust_errors(&invalid);
    assert!(
        errors.iter().any(|error| error.contains("thumb")),
        "invalid thumb color must fail semantically: {errors:?}"
    );
}

#[test]
fn implicit_grid_requires_sparse_direction_and_nonempty_track_lists() {
    for (property, value) in [
        (
            "gridAutoFlow",
            json!({"kind":"keyword","value":"column dense"}),
        ),
        ("gridAutoFlow", json!({"kind":"number","value":2})),
        ("gridAutoColumns", json!({"kind":"keyword","value":"auto"})),
        ("gridAutoRows", json!({"kind":"tracks","tracks":[]})),
    ] {
        let mut document = additive_v1_document();
        let declarations = document["components"][0]["root"]["style"]
            .as_array_mut()
            .expect("style");
        let target = declarations
            .iter_mut()
            .find(|d| d["property"] == property)
            .expect("implicit grid");
        target["value"] = value;
        assert!(
            SourceModel::from_json(&document.to_string()).is_err(),
            "{property}"
        );
    }
}

#[test]
fn grid_template_areas_and_grid_line_round_trip_and_validate_rectangles() {
    let mut document = reference();
    let location = document["components"][0]["root"]["location"].clone();
    document["components"][0]["root"]["style"]
        .as_array_mut()
        .expect("style")
        .extend([
            json!({
                "property": "gridTemplateAreas",
                "value": {
                    "kind": "gridAreas",
                    "rows": [[null, "scrollbar-y"], ["scrollbar-x", null]]
                },
                "from": {"syntax": "stylesheet", "text": "grid-template-areas: \". scrollbar-y\" \"scrollbar-x .\"", "location": location}
            }),
            json!({
                "property": "gridColumnStart",
                "value": {"kind": "gridLine", "name": "scrollbar-y"},
                "from": {"syntax": "stylesheet", "text": "grid-column-start: scrollbar-y", "location": location}
            }),
            json!({
                "property": "gridColumnEnd",
                "value": {"kind": "gridLine", "name": "scrollbar-y", "index": -1},
                "from": {"syntax": "stylesheet", "text": "grid-column-end: -1 scrollbar-y", "location": location}
            }),
            json!({
                "property": "gridRowStart",
                "value": {"kind": "gridLine", "name": "scrollbar-y", "span": true, "index": 2},
                "from": {"syntax": "stylesheet", "text": "grid-row-start: span 2 scrollbar-y", "location": location}
            }),
            json!({
                "property": "gridRowEnd",
                "value": {"kind": "gridLine", "name": "scrollbar-y", "span": true},
                "from": {"syntax": "stylesheet", "text": "grid-row-end: span scrollbar-y", "location": location}
            }),
        ]);
    let json_text = document.to_string();
    let model = SourceModel::from_json(&json_text).expect("valid grid areas & lines");
    let required = model.required_features();
    assert!(required.contains(&ReaderFeature::StyleProperty(
        StyleProperty::GridTemplateAreas
    )));
    assert!(required.contains(&ReaderFeature::GridAreasValue));
    assert!(required.contains(&ReaderFeature::GridLineValue));
    assert!(
        SourceModel::from_json_with_capabilities(&json_text, &ReaderCapabilities::base()).is_err()
    );
    // An older reader supporting GridColumnStart but not GridLineValue must reject gridLine.
    let mut named_only = reference();
    named_only["components"][0]["root"]["style"]
        .as_array_mut()
        .expect("style")
        .push(json!({
            "property": "gridColumnStart",
            "value": {"kind": "gridLine", "name": "scrollbar-y"},
            "from": {"syntax": "stylesheet", "text": "grid-column-start: scrollbar-y", "location": location}
        }));
    let named_json = named_only.to_string();
    let without_grid_line = ReaderCapabilities::base()
        .with_feature(ReaderFeature::StyleProperty(StyleProperty::GridColumnStart));
    assert!(SourceModel::from_json_with_capabilities(&named_json, &without_grid_line).is_err());
    let with_grid_line = without_grid_line.with_feature(ReaderFeature::GridLineValue);
    assert!(SourceModel::from_json_with_capabilities(&named_json, &with_grid_line).is_ok());
    let reparsed = SourceModel::from_json(&model.to_json().expect("serialize")).expect("reparse");
    assert_eq!(reparsed, model);

    for bad_areas in [
        json!({"kind": "gridAreas", "rows": []}),
        json!({"kind": "gridAreas", "rows": [[]]}),
        json!({"kind": "gridAreas", "rows": [["a", "a"], ["a", null]]}),
        json!({"kind": "gridAreas", "rows": [["a", null, "a"]]}),
        json!({"kind": "gridAreas", "rows": [["a", "b"], ["a"]]}),
        json!({"kind": "gridAreas", "rows": [["a b"]]}),
        json!({"kind": "gridAreas", "rows": [["a.b"]]}),
    ] {
        let mut invalid = reference();
        let location = invalid["components"][0]["root"]["location"].clone();
        invalid["components"][0]["root"]["style"]
            .as_array_mut()
            .expect("style")
            .push(json!({
                "property": "gridTemplateAreas",
                "value": bad_areas,
                "from": {"syntax": "stylesheet", "text": "grid-template-areas: bad", "location": location}
            }));
        assert!(
            !rust_errors(&invalid).is_empty(),
            "invalid gridAreas {bad_areas} must be rejected"
        );
    }

    for bad_line in [
        json!({"kind": "gridLine", "name": "auto"}),
        json!({"kind": "gridLine", "name": "span"}),
        json!({"kind": "gridLine", "name": "default"}),
        json!({"kind": "gridLine", "name": "123"}),
        json!({"kind": "gridLine", "name": ""}),
        json!({"kind": "gridLine", "name": "main", "index": 0}),
        json!({"kind": "gridLine", "name": "main", "span": true, "index": 0}),
        json!({"kind": "gridLine", "name": "main", "span": true, "index": -1}),
    ] {
        let mut invalid = reference();
        let location = invalid["components"][0]["root"]["location"].clone();
        invalid["components"][0]["root"]["style"]
            .as_array_mut()
            .expect("style")
            .push(json!({
                "property": "gridColumnStart",
                "value": bad_line,
                "from": {"syntax": "stylesheet", "text": "grid-column-start: bad", "location": location}
            }));
        assert!(
            !rust_errors(&invalid).is_empty(),
            "invalid gridLine {bad_line} must be rejected"
        );
    }
}

#[test]
fn the_words_of_a_property_hold_every_word_of_the_model_it_takes() {
    let schema: Value = serde_json::from_str(include_str!(
        "../../../../../schemas/source-model.v1.schema.json"
    ))
    .expect("v1 schema");
    let properties: Vec<StyleProperty> =
        serde_json::from_value(schema["$defs"]["styleProperty"]["enum"].clone())
            .expect("style properties");
    let accepts = |property: StyleProperty, word: &str| {
        let value = StyleValue::Keyword {
            value: word.to_owned(),
        };
        accepts_style_value(property, &value)
    };
    let words: std::collections::BTreeSet<_> = (properties.iter().copied())
        .flat_map(style_keywords)
        .collect();
    for property in properties {
        assert!(accepts(property, "inherit"), "{property:?}");
        if accepts(property, "zz-any-word") {
            continue;
        }
        let own = style_keywords(property);
        for word in &words {
            // A value may also be made of several of the property's own words.
            let named = own.contains(word) || word.split(' ').all(|part| own.contains(&part));
            assert!(
                named || !accepts(property, word),
                "{property:?} takes {word}, which its words do not name"
            );
        }
    }
}

#[test]
fn structured_inherit_is_an_exact_whole_value() {
    let mut document = reference();
    for property in [
        "filter",
        "transform",
        "fillLayers",
        "maskLayers",
        "gridTemplateColumns",
        "gridTemplateRows",
        "gridAutoColumns",
        "gridAutoRows",
    ] {
        // Keep source text unrelated. Only the typed value makes the request.
        let target = &mut document["components"][0]["root"]["style"][0];
        target["property"] = json!(property);
        target["value"] = json!({"kind":"keyword","value":"inherit"});
        let model = SourceModel::from_json(&document.to_string()).expect(property);
        let encoded = model.to_json().expect("serialize keyword");
        assert_eq!(SourceModel::from_json(&encoded).expect(property), model);

        for bad in [
            json!({"kind":"keyword","value":"inherit "}),
            json!({"kind":"keyword","value":"INHERIT"}),
            json!({"kind":"keyword","value":"none"}),
            json!({"kind":"keyword","value":"inherit","operations":[]}),
            json!({"kind":"keyword","value":["inherit"]}),
            json!({"kind":"number","value":1}),
            json!({"kind":"tracks","tracks":[]}),
            json!({"kind":"transforms","operations":[]}),
            json!({"kind":"filters","operations":["inherit"]}),
            json!({"kind":"fillLayers","layers":["inherit"]}),
        ] {
            document["components"][0]["root"]["style"][0]["value"] = bad.clone();
            assert!(!rust_errors(&document).is_empty(), "{property}: {bad}");
        }
    }
}
