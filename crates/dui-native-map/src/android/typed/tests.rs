use super::*;
use crate::{
    NativeFact,
    foundation::{
        register::{GroupEntry, Register, Registered},
        rules::{Rule, Rules},
    },
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn registry() -> Register {
    Register::new(&[&AREA]).expect("Android register")
}

fn selected(rules: &Rules, binding: &Value, args: &F) -> Rule {
    let base = rules
        .rule(binding["input"].as_str().expect("input"))
        .expect("native rule");
    let mut rule = match binding["index"].as_u64() {
        None => base.clone(),
        Some(index) => {
            let row = &base.writes.as_ref().expect("compound rule")[index as usize];
            serde_json::from_value(row.to_json()).expect("write")
        }
    };
    for (key, value) in args.at("options").pairs() {
        rule.rest.insert(key.clone(), value.clone());
    }
    for key in ["seen", "extra"] {
        if let Some(value) = args.field(key) {
            rule.rest.insert(key.into(), value.clone());
        }
    }
    rule
}

fn check(actual: Converted, expected: &Value, label: &str) {
    match actual {
        Converted::Nothing => assert_eq!(expected, "skip", "{label}"),
        Converted::Unconverted(reason) => assert_eq!(expected, "unknown", "{label}: {reason}"),
        Converted::Value(value) => {
            let wanted =
                serde_json::from_value::<dui_core::source_model::StyleValue>(expected.clone())
                    .unwrap_or_else(|err| panic!("{label}: {err}"));
            assert_eq!(value, wanted, "{label}");
        }
        Converted::Writes(_) => panic!("unexpected multi-write {label}"),
    }
}

// Recorded from the production declaration API before registration. Each row
// holds a real input and write index, the full resolved argument and outcomes
// for present, absent, malformed, wrong-unit and explicitly null values.
#[test]
fn every_typed_value_matches_its_declaration_controls() {
    let registry = registry();
    let rules = Rules::read().expect("registry");
    let mut kinds = BTreeSet::new();
    for line in include_str!("../../../tests/android_typed.jsonl").lines() {
        let (name, binding, args, expected): (String, Value, F, [Value; 5]) =
            serde_json::from_str(line).expect("recorded declaration");
        let rule = selected(&rules, &binding, &args);
        assert_eq!(rule.kind.as_ref(), Some(&name));
        assert!(kinds.insert(name.clone()));
        assert!(expected[0].is_object(), "{name}");
        let unit: FactUnit = serde_json::from_value(args.at("unit").to_json()).expect("unit");
        let platform = binding["input"]
            .as_str()
            .expect("input")
            .split_once('/')
            .expect("platform")
            .0;
        let value = args.field("value");
        let wrong = FactUnit::Unknown("invalid".to_owned());
        let malformed = obj([("unexpected", F::Bool(true))]);
        let cases = [
            (value, &unit),
            (None, &unit),
            (Some(&malformed), &unit),
            (value, &wrong),
            (Some(&F::Null), &unit),
        ];
        for (i, (v, u)) in cases.into_iter().enumerate() {
            let ctx = KindContext {
                platform,
                rule: &rule,
                unit: u,
            };
            let actual = registry.convert_value(&name, v, &ctx).expect("typed kind");
            check(actual, &expected[i], &format!("{name} case {i}"));
        }
    }
    assert_eq!(kinds.len(), AREA.kinds.len());
}

#[test]
fn sibling_reads_distinguish_missing_observations_from_known_absence() {
    let registry = registry();
    let mut rule: Rule = serde_json::from_value(json!({"kind":"raisedBy"})).expect("rule");
    let unit = FactUnit::Known(crate::Unit::Dp);
    let read = |rule: &Rule| {
        registry
            .convert_value(
                "raisedBy",
                Some(&F::numeric(3.)),
                &KindContext {
                    platform: "Android",
                    unit: &unit,
                    rule,
                },
            )
            .expect("raisedBy")
    };
    assert!(matches!(
        read(&rule),
        Converted::Unconverted(Reason::NotConvertedHere(_))
    ));
    for (sibling, expected) in [
        (Value::Null, json!({"kind":"length","value":3,"unit":"dp"})),
        (
            json!({"value":2,"unit":"dp"}),
            json!({"kind":"length","value":5,"unit":"dp"}),
        ),
        (json!({"value":2,"unit":"px"}), json!("unknown")),
    ] {
        rule.rest.insert(
            "seen".into(),
            serde_json::from_value(json!({"elevation":sibling})).expect("sibling"),
        );
        check(read(&rule), &expected, "elevation");
    }
}

fn group(kind: &str, facts: Value) -> Option<Value> {
    let register = Register::new(crate::AREAS).expect("integrated register");
    let Some(Registered::Group(group)) = register.kind(kind) else {
        panic!("group {kind}")
    };
    let rules = Rules::read().expect("rules");
    let facts: Vec<NativeFact> = facts
        .as_array()?
        .iter()
        .map(|item| {
            let mut fact = item.clone();
            let line = item["line"].as_u64().unwrap_or(1);
            fact["from"] = json!({
                "syntax":"inline", "text":"x",
                "location":{"file":"a","line":line,"column":1,"start":0,"end":1}
            });
            serde_json::from_value(fact).expect("fact")
        })
        .collect();
    let entries: Vec<_> = facts
        .iter()
        .map(|fact| GroupEntry {
            fact,
            rule: rules.rule(&fact.input()).expect("grouped rule"),
        })
        .collect();
    let first = entries.first()?;
    let ctx = KindContext {
        platform: &first.fact.platform,
        rule: first.rule,
        unit: &first.fact.unit,
    };
    let writes = (group.combine)(&entries, &ctx)?;
    let [write] = writes.as_slice() else {
        panic!("one property")
    };
    Some(json!({"property":write.property,"value":write.value}))
}

#[test]
fn typed_members_keep_the_source_and_the_registered_part() {
    let mut stops = json!([
        {"platform":"Android","path":"R.attr.startColor","value":[0,128,255,255]},
        {"platform":"Android","path":"R.attr.endColor","value":[255,128,0,255]}
    ]);
    let kind = "androidGradientStops";
    let paint = group(kind, stops.clone()).expect("gradient");
    assert_eq!(paint["property"], "fillLayers");
    stops[1]["line"] = json!(2);
    assert!(group(kind, stops).is_none());

    let mut shadow = json!([
        {"platform":"Compose","path":"androidx.compose.ui.graphics.Shadow.color","value":[0,128,255,255]},
        {"platform":"Compose","path":"androidx.compose.ui.graphics.Shadow.offset","value":{"x":-4,"y":3},"unit":"px"},
        {"platform":"Compose","path":"androidx.compose.ui.graphics.Shadow.blurRadius","value":5,"unit":"px"}
    ]);
    let kind = "composeShadowFields";
    let write = group(kind, shadow.clone()).expect("Compose shadow");
    assert_eq!(write["property"], "textShadow");
    shadow[0] = json!({"platform":"Android","path":"R.attr.shadowColor","value":[0,128,255,255]});
    assert!(group(kind, shadow).is_none());
}

#[test]
fn shadows_reject_partial_and_duplicate_inputs() {
    let mut facts = json!([
        {"platform":"Android","path":"R.attr.shadowColor","value":[1,2,3,255]},
        {"platform":"Android","path":"R.attr.shadowDx","value":1,"unit":"px"},
        {"platform":"Android","path":"R.attr.shadowDy","value":2,"unit":"px"},
        {"platform":"Android","path":"R.attr.shadowRadius","value":4,"unit":"px"}
    ]);
    let write = group("androidShadow", facts.clone()).expect("complete shadow");
    assert_eq!(write["property"], "textShadow");
    assert_eq!(write["value"]["layers"][0]["color"], "#010203ff");
    assert!(group("androidShadow", json!([facts[0], facts[1]])).is_none());
    let mut split = facts.clone();
    split[1]["line"] = json!(2);
    assert!(group("androidShadow", split).is_none());
    let duplicate = facts[0].clone();
    facts.as_array_mut().expect("parts").push(duplicate);
    assert!(group("androidShadow", facts).is_none());
}

#[test]
fn transforms_keep_component_order_and_unresolved_facts_do_not_write() {
    for (kind, platform, path) in [
        ("layerTransform", "Android", "R.attr.rotation"),
        ("viewTransform", "Qt", "Item.rotation"),
    ] {
        let mut fact = json!({"platform":platform,"path":path,"value":30});
        let write = group(kind, json!([fact])).expect("rotation");
        assert_eq!(write["property"], "transform");
        assert_eq!(write["value"]["operations"][0]["rotate"]["degrees"], 30);
        fact["problem"] = json!("unknown angle");
        assert!(group(kind, json!([fact])).is_none());
    }
}

#[test]
fn sibling_edges_need_the_other_childs_margin() {
    let mut fact = json!({"platform":"Android","path":"R.attr.layout_below","value":{"id":"item","margins":{"bottom":4}}});
    let write = group("siblingEdges", json!([fact])).expect("sibling");
    assert_eq!(write["property"], "edgeConstraint");
    assert!(
        write["value"]["value"]
            .as_str()
            .expect("line")
            .contains("#item.bottom + 4")
    );
    fact["value"]["margins"] = json!({});
    assert!(group("siblingEdges", json!([fact])).is_none());
}

// Exercise the existing reader corpus too, including partial shapes, optional
// members, bad units and inert values. The gap query and internal brush helper
// do not name standalone kinds in the registry.
#[test]
fn structured_values_keep_the_full_recorded_input() {
    let registry = registry();
    for (i, line) in include_str!("../../../tests/android_values.jsonl")
        .lines()
        .enumerate()
    {
        let (kind, args, answer): (String, F, Value) =
            serde_json::from_str(line).expect("reader case");
        if matches!(kind.as_str(), "gap" | "composeBrush") {
            continue;
        }
        let mut rule = Rule {
            kind: Some(kind.clone()),
            ..Rule::default()
        };
        for (key, item) in args.at("options").pairs() {
            rule.rest.insert(key.clone(), item.clone());
        }
        if let Some(extra) = args.field("extra") {
            rule.rest.insert("extra".into(), extra.clone());
        }
        let unit: FactUnit = serde_json::from_value(args.at("unit").to_json()).expect("unit");
        let ctx = KindContext {
            platform: "Android",
            unit: &unit,
            rule: &rule,
        };
        let actual = registry
            .convert_value(&kind, args.field("value"), &ctx)
            .expect("registered reader");
        let expected = answer.get("output").unwrap_or(&answer["tag"]);
        check(actual, expected, &format!("{kind} record {}", i + 1));
    }
}
