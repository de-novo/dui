//! The same facts that the platform readers place on one element.
use dui_native_map::{
    FactUnit, FactValue as F, converter,
    foundation::{
        register::{Converted, KindContext},
        rules::Rule,
    },
    inputs::{ElementInputs, INPUTS, groups, shapes},
};
use serde_json::{Value as V, json};

fn fact(text: &str) -> F {
    serde_json::from_str(text).expect("recorded fact")
}

#[test]
fn own_style_members_keep_order_source_and_null_semantics() {
    let db = INPUTS.as_ref().expect("input tables");
    assert_eq!(
        db.lookup("macOS/UIKit.NSAttributedString.Key.foregroundColor")
            .2,
        "iOS/UIKit.UILabel.textColor"
    );
    let style = fact(
        r#"{"platform":"Android","path":"R.attr.absListViewStyle","from":{"line":4},"value":{
      "textSize":{"value":12,"unit":"sp"},"textColor":{"value":null},"alpha":{"value":0.7}}}"#,
    );
    let expanded = db.expand(&[style]);
    assert_eq!(expanded.len(), 2);
    assert_eq!(expanded[0].string("path"), Some("R.attr.textSize"));
    assert_eq!(expanded[1].string("path"), Some("R.attr.alpha"));
    assert!(!expanded[1].has("unit"));
    for member in expanded {
        assert_eq!(member.at("from").at("line").number(), Some(4.));
        assert_eq!(member.at("styled"), &F::Bool(true));
        assert_eq!(member.string("on"), Some("absListView"));
    }
}

#[test]
fn state_wrappers_and_selector_priority() {
    let db = INPUTS.as_ref().expect("input tables");
    let records = fact(
        r#"[
        {"platform":"Flutter","path":"padding","value":{"type":"material.WidgetStatePropertyAll","arguments":{"value":{"value":3,"unit":"dp"}}}},
        {"platform":"Android","path":"R.attr.alpha","value":{"selector":[
           {"states":["-enabled"],"value":0.2},{"states":["-enabled"],"value":0.5},{"value":1}
        ]}}
    ]"#,
    );
    let actual = db.resolve(records.items(), &F::object([]));
    assert_eq!(actual.len(), 3);
    assert_eq!(actual[0].string("unit"), Some("dp"));
    assert_eq!(actual[1].at("value").number(), Some(0.2));
    assert_eq!(actual[1].string("state"), Some("disabled"));
    assert!(!actual[2].has("state"));
}

#[test]
fn a_missing_sibling_is_a_named_gap() {
    let rule: Rule =
        serde_json::from_value(json!({"kind":"circle","width":"Width","height":"Height"}))
            .expect("rule");
    let register = converter().expect("converter").register;
    let ctx = KindContext {
        platform: "",
        rule: &rule,
        unit: &FactUnit::None,
    };
    let input = F::Text("circle".into());
    let Some(Converted::Unconverted(reason)) = register.convert_value("circle", Some(&input), &ctx)
    else {
        panic!("circle needs two dimensions")
    };
    assert!(reason.to_string().contains("width and height"));
    let mut element = ElementInputs::default();
    for k in ["width", "height"] {
        element
            .siblings
            .insert(k.into(), json!({"value":3,"unit":"dp"}));
    }
    let options = fact(r#"{"width":"Width","height":"Height"}"#);
    assert_eq!(
        shapes::read("circle", &input, &V::Null, &options, &element),
        Some(json!({"kind":"length","value":50,"unit":"percent"}))
    );
}

#[test]
fn late_tab_edits_see_the_direction_and_cannot_collide() {
    let mut context = ElementInputs::default();
    let edits = fact(
        r#"[
      {"rule":{"part":"list"},"fact":{"value":[{"alignment":"left","position":9}]}},
      {"rule":{"part":"add"},"fact":{"value":{"alignment":"right","position":5}}},
      {"rule":{"part":"add"},"fact":{"value":{"alignment":"decimal","position":9}}}
    ]"#,
    );
    let run = |ctx: &ElementInputs, n| groups::combine("tabStopSet", &edits.items()[..n], ctx);
    assert!(run(&context, 2).is_none());
    context.direction = Some("rtl".into());
    assert_eq!(
        run(&context, 2).expect("two stops")[0]["value"]["value"],
        "start 5px, end 9px"
    );
    assert!(run(&context, 3).is_none());
}

#[test]
fn invalid_layer_does_not_leave_a_partial_write() {
    let entries = fact(
        r#"[
        {"rule":{"part":"image"},"fact":{"value":[{"color":[0,1,2,255]},{"color":[1,2,3,255]}]}},
        {"rule":{"part":"clip"},"fact":{"value":["content-box"]}},
        {"rule":{"part":"repeat"},"fact":{"value":["no-repeat","invalid"]}}
    ]"#,
    );
    let ctx = ElementInputs::default();
    let out = groups::combine("fillLayerSet", &entries.items()[..2], &ctx).expect("layers");
    assert_eq!(out[0]["value"]["layers"][1]["clip"], "contentBox");
    assert_eq!(out[1]["value"]["value"], "content-box");
    assert!(groups::combine("fillLayerSet", entries.items(), &ctx).is_none());
}

// One compact recording per observed shape and outcome. A single matching
// font axis is also exercised directly because no fixture calls it alone.
#[test]
fn structured_values_round_trip_through_the_model() {
    use dui_core::source_model::StyleValue;
    use std::collections::BTreeSet;
    let mut seen = BTreeSet::new();
    let style = |v: V| serde_json::from_value::<StyleValue>(v).expect("model value");
    for line in include_str!("inputs.jsonl").lines() {
        let case = fact(line);
        let kind = case.string("kind").expect("kind");
        seen.insert(kind.to_owned());
        let element = serde_json::from_str(line).expect("element");
        let actual = shapes::read(
            kind,
            case.at("value"),
            &case.at("unit").to_json(),
            case.at("options"),
            &element,
        )
        .map(style);
        let expected = case.at("expected").to_json();
        assert_eq!(
            actual,
            (!expected.is_null()).then(|| style(expected)),
            "{line}"
        );
    }
    assert_eq!(seen.len(), dui_native_map::inputs::AREA.kinds.len());
}

#[test]
fn unresolved_bundle_member_does_not_hide_its_siblings() {
    let db = INPUTS.as_ref().expect("tables");
    let input = fact(
        r#"{"platform":"Android","path":"R.attr.absListViewStyle","value":{"members":{
        "textColor":{"api":"missing"},"alpha":{"value":0.5}
    }}}"#,
    );
    let resolved = db.resolve(&[input], &F::object([]));
    let out = db.expand(&resolved);
    assert_eq!(out.len(), 2);
    assert_eq!(
        out[0].at("value").string("\0error"),
        Some("Unknown named value missing")
    );
    assert_eq!(out[1].at("value").number(), Some(0.5));
}
