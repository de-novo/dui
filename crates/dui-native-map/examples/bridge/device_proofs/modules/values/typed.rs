//! Typed Android and Compose readers through declarations and through WASM.
use super::*;

fn cases() -> Vec<V> {
    let cases: Vec<V> = include_str!("../../../../../tests/android_typed.jsonl")
        .trim_end()
        .lines()
        .map(|line| serde_json::from_str(line).expect("a case"))
        .collect();
    assert!(!cases.is_empty());
    cases
}
/// The recorded input, then an absent, a malformed, a unitless and a null one.
fn controls(args: &V) -> [V; 5] {
    let edit = |more| merged(args.clone(), more);
    [
        args.clone(),
        edit(json!({"value":undefined()})),
        edit(json!({"value":{"unexpected":true}})),
        edit(json!({"unit":"invalid"})),
        edit(json!({ "value": null })),
    ]
}
/// `String(value)` of the values that `showDividers` has here.
fn string_of(value: Option<&V>) -> String {
    match value {
        None => "undefined".to_owned(),
        Some(value) if *value == undefined() => "undefined".to_owned(),
        Some(V::String(text)) => text.clone(),
        Some(V::Object(_)) => "[object Object]".to_owned(),
        Some(V::Null) => "null".to_owned(),
        Some(V::Bool(_) | V::Number(_) | V::Array(_)) => panic!("a new kind of value"),
    }
}
fn source_at(line: u32) -> V {
    json!({"syntax":"inline","text":"source",
        "location":{"file":"layout","line":line,"column":1,"start":line,"end":line+1}})
}
fn fact(name: &str, value: V, line: u32, unit: V) -> V {
    json!({"platform":"Android","path":format!("R.attr.{name}"),
        "value":value,"from":source_at(line),"unit":unit})
}

#[test]
fn declarations_preserve_absent_malformed_and_explicit_null_outcomes() {
    let cases = cases();
    let mut steps = Steps::default();
    for case in &cases {
        for input in controls(&case[2]) {
            let observed = if case[0] == "showDividers" {
                let key = string_of(input.get("value"));
                merged(input, json!({"key":key}))
            } else {
                input
            };
            let request = if case[2].get("options").is_some() {
                json!({ "android": observed })
            } else {
                observed
            };
            let request = merged(case[1].clone(), request);
            let reader = json!({"op":"declaration","action":"write"});
            steps.add(call(
                "rust.call",
                json!([{"reader":reader,"value":request}]),
            ));
        }
    }
    let rows = steps.run();
    assert_eq!(rows.len(), cases.len() * 5);
    for (at, row) in rows.iter().enumerate() {
        let (case, index) = (&cases[at / 5], at % 5);
        let reply = value(row);
        let style = &reply["style"]["value"];
        let result = if !style.is_null() && *style != undefined() {
            style.clone()
        } else if reply["skip"] == json!(true) {
            json!("skip")
        } else if reply.is_null() {
            json!("unknown")
        } else {
            reply.clone()
        };
        assert_eq!(result, case[3][index], "{} case {index}", case[0]);
    }
}

#[test]
fn registered_readers_return_the_same_typed_values_through_wasm() {
    let cases = cases();
    let mut steps = Steps::default();
    let names = steps.add(call("rust.call", json!([{"kind":"$names"}])));
    for case in &cases {
        for input in controls(&case[2]) {
            let mut request = json!({"kind":case[0]});
            for key in ["value", "unit", "seen", "extra"] {
                request[key] = input.get(key).cloned().unwrap_or_else(undefined);
            }
            if let Some(options) = input.get("options") {
                request = merged(request, options.clone());
            }
            steps.add(call("rust.call", json!([request])));
        }
    }
    let rows = steps.run();
    let registered = list(value(&rows[names]));
    assert_eq!(rows.len(), cases.len() * 5 + 1);
    for (at, row) in rows[1..].iter().enumerate() {
        let (case, index) = (&cases[at / 5], at % 5);
        assert!(registered.contains(&case[0]), "{}", case[0]);
        // The scalar wire represents both no-write and unresolved as null.
        // The Rust register test separately requires their distinct variants.
        let expected = &case[3][index];
        let wanted = if expected.is_string() {
            &V::Null
        } else {
            expected
        };
        assert_eq!(value(row), wanted, "{} case {index}", case[0]);
    }
}

#[test]
fn group_registration_preserves_sources_partial_shadows_and_reasons() {
    let kinds = [
        "androidShadow",
        "layerTransform",
        "viewTransform",
        "siblingEdges",
    ];
    let mut steps = Steps::default();
    let owned = kinds.map(|kind| {
        steps.add(object(
            None,
            "hasOwn",
            json!([export("@readers.inputGroups()"), kind]),
        ))
    });
    steps.add(hold(
        "shadow",
        json!([
            fact("shadowColor", json!([1, 2, 3, 255]), 1, undefined()),
            fact("shadowDx", json!(1), 2, json!("px")),
            fact("shadowDy", json!(2), 3, json!("px")),
            fact("shadowRadius", json!(4), 4, json!("px")),
        ]),
    ));
    let separate = steps.add(styles("separate", reference("shadow")));
    let places = [0, 1, 2, 3].map(|i| {
        steps.add(same(
            reference(&format!("separate.{i}.unresolvedStyle.location")),
            reference(&format!("shadow.{i}.from.location")),
        ))
    });
    steps.add(hold("joined", source_at(20)));
    let join = returns("join", reference("joined"));
    let complete = steps.add(joined_styles("complete", reference("shadow"), join));
    let sources = steps.add(calls("join"));
    let from = steps.add(same(
        reference("complete.0.style.from"),
        reference("joined"),
    ));
    let incomplete = steps.add(joined_styles(
        "incomplete",
        refs(&["shadow.0", "shadow.1", "shadow.2"]),
        returns("again", reference("joined")),
    ));
    let rows = steps.run();
    for (kind, at) in kinds.iter().zip(owned) {
        assert_eq!(value(&rows[at]), &json!(false), "{kind}");
    }
    let separate = list(value(&rows[separate]));
    assert_eq!(separate.len(), 4);
    for (row, at) in separate.iter().zip(places) {
        assert_eq!(rows[at], json!(true));
        let reason = said(&row["unresolvedStyle"]["reason"]);
        assert!(reason.contains("invalid native text shadow"), "{reason}");
    }
    let sources = list(&rows[sources]);
    assert!(!sources.is_empty());
    for args in sources {
        assert_eq!(args[0], json!([1, 2, 3, 4].map(source_at)));
    }
    assert_eq!(rows[from], json!(true));
    let layers = &value(&rows[complete])[0]["style"]["value"]["layers"];
    assert_eq!(layers[0]["color"], "#010203ff");
    assert_eq!(list(value(&rows[incomplete])).len(), 3);
    assert!(all_unresolved(&rows[incomplete]));
}

#[test]
fn a_mapped_null_precedes_brush_conversion_and_siblings_stay_lazy() {
    let brush = json!({"platform":"Compose","from":source_at(12),
        "path":"androidx.compose.ui.graphics.vector.VectorPath.fill"});
    let rows = run(vec![
        hold("brush", brush),
        spread("empty", "brush", json!({ "value": null })),
        styles("none", refs(&["empty"])),
        spread("ink", "brush", json!({"value":[2,3,4,255]})),
        styles("inked", refs(&["ink"])),
        same(reference("inked.0.style.from"), reference("brush.from")),
        hold(
            "layers",
            json!([
                fact("rotation", json!(10), 2, undefined()),
                fact("rotation", json!(30), 3, undefined())
            ]),
        ),
        styles("turned", reference("layers")),
        same(reference("turned.0.style.from"), reference("layers.1.from")),
    ]);
    assert_eq!(
        value(&rows[2])[0]["style"]["value"],
        json!({"kind":"keyword","value":"none"})
    );
    assert_eq!(
        value(&rows[4])[0]["style"]["value"],
        json!({"kind":"color","value":"#020304ff"})
    );
    assert_eq!(rows[5], json!(true));
    assert_eq!(rows[8], json!(true));
    assert_eq!(
        value(&rows[7])[0]["style"]["value"]["operations"][0]["rotate"]["degrees"],
        30
    );
}
