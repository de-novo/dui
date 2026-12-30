use super::super::{Node, RETIRED_STYLES, SourceModel, tree::StyleDeclaration};
use super::*;

#[test]
fn rows_match_their_serialized_names_and_lookup() {
    for row in SIMPLE_STYLES {
        assert_eq!(
            serde_json::to_value(row.property).unwrap(),
            serde_json::Value::String(row.name.into())
        );
        assert_eq!(row.property.simple().unwrap().name, row.name);
    }
    assert!(StyleProperty::Display.simple().is_none());
}

#[test]
fn every_initial_value_is_a_value_of_its_property() {
    for row in SIMPLE_STYLES {
        let length = |value, unit| StyleValue::Length { value, unit };
        let value = match row.initial {
            SimpleInitial::Keyword(value) => StyleValue::Keyword {
                value: value.into(),
            },
            SimpleInitial::Color(value) => StyleValue::Color {
                value: value.into(),
                css: None,
            },
            SimpleInitial::Number(value) => StyleValue::Number { value },
            SimpleInitial::Px(value) => length(value, LengthUnit::Px),
            SimpleInitial::Percent(value) => length(value, LengthUnit::Percent),
        };
        assert!(
            row.accepts(&value) && row.is_initial(&value),
            "{}",
            row.name
        );
    }
}

#[test]
fn grouped_and_quoted_values_have_one_spelling() {
    let accepts = |property: StyleProperty, value: &str| {
        super::super::accepts_style_value(
            property,
            &StyleValue::Keyword {
                value: value.into(),
            },
        )
    };
    use StyleProperty as P;
    assert!(accepts(P::Containment, "none"));
    assert!(accepts(P::Containment, "inline-size style"));
    for value in [
        "",
        "style layout",
        "none style",
        "size inline-size",
        "layout  style",
    ] {
        assert!(!accepts(P::Containment, value), "{value:?}");
    }
    assert!(accepts(P::InvisibleCharacterMarks, "spaces line-breaks"));
    assert!(accepts(
        P::InvisibleCharacterMarks,
        "spaces tabs separators line-breaks ignorables"
    ));
    assert!(accepts(P::InvisibleCharacterMarks, "spaces controls"));
    for value in [
        "tabs spaces",
        "ignorables ignorables",
        "none ignorables",
        "control",
    ] {
        assert!(!accepts(P::InvisibleCharacterMarks, value));
    }
    assert!(accepts(P::TextMask, "disc"));
    assert!(accepts(P::TextMask, "\"*\""));
    for value in ["*", "\"", "\"\"", "\"a\"b\"", "\"\n\""] {
        assert!(!accepts(P::TextMask, value), "{value:?}");
    }
    for value in ["auto", "8", "auto 3", "10 auto 4"] {
        assert!(accepts(P::HyphenationLimits, value), "{value:?}");
    }
    for value in ["", "0", "-1", "1.5", "5 2 2 2", "5  2", "05"] {
        assert!(!accepts(P::HyphenationLimits, value), "{value:?}");
    }
}

#[test]
fn values_stay_inside_their_declared_space() {
    let keyword = |value: &str| StyleValue::Keyword {
        value: value.into(),
    };
    let accepts = |property: StyleProperty, value: &StyleValue| {
        super::super::accepts_style_value(property, value)
    };
    assert!(accepts(StyleProperty::FillRule, &keyword("evenodd")));
    assert!(accepts(StyleProperty::FillRule, &keyword("inherit")));
    assert!(!accepts(StyleProperty::FillRule, &keyword("odd")));
    assert!(!accepts(
        StyleProperty::GradientStopOpacity,
        &StyleValue::Number { value: 1.5 }
    ));
    assert!(accepts(
        StyleProperty::TextFillColor,
        &StyleValue::Color {
            value: "#11223300".into(),
            css: None
        }
    ));
    let length = SimpleStyle {
        property: StyleProperty::Width,
        name: "width",
        inherited: false,
        affects_geometry: true,
        initial: SimpleInitial::Px(0.0),
        value: SimpleValue::Length {
            negative: false,
            percent: false,
            keywords: &["none"],
        },
    };
    let px = |value, unit| StyleValue::Length { value, unit };
    assert!(length.accepts(&px(2.0, LengthUnit::Px)));
    assert!(!length.accepts(&px(-2.0, LengthUnit::Px)));
    assert!(!length.accepts(&px(2.0, LengthUnit::Percent)));
    assert!(length.accepts(&keyword("none")));
}

#[test]
fn only_tab_stops_that_cannot_be_read_are_pending() {
    let pending = |value: &str| {
        let text = r#"{"property":"tabStops","value":{"kind":"keyword","value":"VALUE"},"from":{"syntax":"inline","text":"","location":{"file":"a","line":1,"column":1,"start":0,"end":0}}}"#;
        let declaration: StyleDeclaration =
            serde_json::from_str(&text.replace("VALUE", value)).unwrap();
        layout_pending_style(&declaration)
    };
    assert!(!pending("none"));
    assert!(!pending("start 28px, start 56px"));
    assert!(!pending("start 28px, end 120px"));
    assert!(!pending("center 40px, decimal 90px"));
    assert!(pending("start 28px, end 20px"));
}

#[test]
fn applied_text_rules_leave_only_automatic_hyphenation_pending() {
    use StyleProperty as P;
    for property in [
        P::TextMask,
        P::HyphenationCharacter,
        P::LineBreakStrictness,
        P::LeadingDistribution,
        P::ParagraphSpacing,
        P::TextBoxTrim,
        P::TruncationPosition,
        P::OverlongLineAlign,
        P::FirstBaselineOffset,
        P::LastBaselineOffset,
        P::BidiMode,
        P::FontTracking,
    ] {
        assert!(!layout_pending(property), "{property:?}");
    }
    let hyphens = |value: &str| {
        let text = r#"{"property":"hyphenation","value":{"kind":"keyword","value":"VALUE"},"from":{"syntax":"inline","text":"","location":{"file":"a","line":1,"column":1,"start":0,"end":0}}}"#;
        let declaration: StyleDeclaration =
            serde_json::from_str(&text.replace("VALUE", value)).unwrap();
        layout_pending_style(&declaration)
    };
    assert!(hyphens("auto"));
    assert!(!hyphens("manual"));
    assert!(!hyphens("none"));
}

#[test]
fn font_metric_overrides_are_parts_of_the_size_or_normal() {
    use StyleProperty as P;
    let number = |value| StyleValue::Number { value };
    let keyword = |value: &str| StyleValue::Keyword {
        value: value.into(),
    };
    for property in [P::FontAscentOverride, P::FontDescentOverride] {
        let accepts = |value: &StyleValue| super::super::accepts_style_value(property, value);
        for value in [number(0.0), number(0.952), number(1.4), keyword("normal")] {
            assert!(accepts(&value), "{property:?} {value:?}");
        }
        for value in [number(-0.1), number(f64::NAN), keyword("auto")] {
            assert!(!accepts(&value), "{property:?} {value:?}");
        }
        let row = property.simple().unwrap();
        assert!(row.inherited && row.affects_geometry);
        assert!(!layout_pending(property), "{property:?}");
    }
}

#[test]
fn a_float_shape_of_an_earlier_map_is_pending() {
    let clip = serde_json::json!({
        "kind": "clipShape",
        "clips": [{ "shape": { "circle": { "radius": { "value": 50.0, "unit": "percent" } } } }],
    });
    let none = serde_json::json!({ "kind": "keyword", "value": "none" });
    for (value, pending) in [(clip, true), (none, false)] {
        let mut document: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../fixtures/source-model/model.json"
        ))
        .expect("reference");
        let root = document["components"][0]["root"]
            .as_object_mut()
            .expect("root");
        let style = serde_json::json!({
            "property": "wrapShape",
            "value": value,
            "from": { "syntax": "inline", "text": "wrapShape", "location": root["location"] },
        });
        root.insert("style".into(), serde_json::json!([style]));
        let model = SourceModel::from_json(&document.to_string()).expect("an earlier map opens");
        let Node::Element(root) = &model.components[0].root else {
            panic!("the root is an element");
        };
        assert_eq!(layout_pending_style(&root.style[0]), pending, "{value}");
    }
}

#[test]
fn a_retired_word_of_an_earlier_map_is_pending_and_not_written_any_more() {
    use super::super::{RETIRED_KEYWORDS, accepts_style_value, style_keywords};
    for (property, word) in RETIRED_KEYWORDS {
        let value = StyleValue::Keyword {
            value: (*word).to_owned(),
        };
        assert!(!accepts_style_value(*property, &value), "{word}");
        assert!(!style_keywords(*property).contains(word), "{word}");
        let mut document: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../fixtures/source-model/model.json"
        ))
        .expect("reference");
        let root = document["components"][0]["root"]
            .as_object_mut()
            .expect("root");
        let style = serde_json::json!({
            "property": property,
            "value": value,
            "from": { "syntax": "inline", "text": word, "location": root["location"] },
        });
        root.insert("style".into(), serde_json::json!([style]));
        let model = SourceModel::from_json(&document.to_string()).expect("an earlier map opens");
        let Node::Element(root) = &model.components[0].root else {
            panic!("the root is an element");
        };
        assert!(layout_pending_style(&root.style[0]), "{word}");
    }
}

/// A map written before a style was retired.
#[test]
fn a_map_with_a_retired_style_opens_and_the_style_is_pending() {
    for property in RETIRED_STYLES {
        let Some(row) = property.simple() else {
            assert_eq!(
                *property,
                StyleProperty::WrapShape,
                "a retired style is a simple one"
            );
            continue;
        };
        let mut values: Vec<StyleValue> = super::super::style_keywords(*property)
            .into_iter()
            .map(|value| StyleValue::Keyword {
                value: value.into(),
            })
            .chain([0.0, 1.0, 4.0].map(|value| StyleValue::Number { value }))
            .chain([0.0, 2.0, 4.0].map(|value| StyleValue::Length {
                value,
                unit: LengthUnit::Px,
            }))
            .collect();
        values.push(StyleValue::Color {
            value: "#ff0000".into(),
            css: None,
        });
        values.retain(|value| super::super::accepts_style_value(*property, value));
        let asks = values.iter().filter(|value| !row.is_initial(value)).count();
        assert!(asks > 0 && asks < values.len(), "{}: {values:?}", row.name);
        for value in values {
            let mut document: serde_json::Value = serde_json::from_str(include_str!(
                "../../../../../fixtures/source-model/model.json"
            ))
            .expect("reference");
            let root = document["components"][0]["root"]
                .as_object_mut()
                .expect("root");
            let style = serde_json::json!({
                "property": row.name,
                "value": value,
                "from": { "syntax": "inline", "text": row.name, "location": root["location"] },
            });
            root.insert("style".into(), serde_json::json!([style]));
            let model = SourceModel::from_json(&document.to_string())
                .unwrap_or_else(|errors| panic!("{}: {errors:?}", row.name));
            let Node::Element(root) = &model.components[0].root else {
                panic!("the root is an element");
            };
            assert_eq!(
                layout_pending_style(&root.style[0]),
                row.affects_geometry && !row.is_initial(&value),
                "{}: {value:?}",
                row.name
            );
        }
    }
}
