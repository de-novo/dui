//! Calls captured before these readers moved to Rust. Check ordered appends,
//! partial writes before an invalid value, and intentional no-write results.
use super::*;
use std::collections::BTreeSet;

/// The members of the content that a captured result keeps, besides `replaced`.
const MEMBERS: [&str; 11] = [
    "children", "first", "states", "slots", "style", "numbers", "calendar", "pick", "variant",
    "symbol", "replaced",
];

#[test]
fn common_content_rules_retain_ordered_writes_and_unresolved_outcomes() {
    let data = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/content_values.jsonl"
    ));
    let mut seen = BTreeSet::new();
    let mut steps = Vec::new();
    let mut names = Vec::new();
    for line in data.trim().lines() {
        let case: V = serde_json::from_str(line).expect("a captured call");
        let name = case[0][0].as_str().expect("an action").to_owned();
        let expected = case[1][0].as_object().expect("a captured result");
        // The comparison below reads only these members of the captured result.
        for key in expected.keys() {
            assert!(MEMBERS.contains(&key.as_str()), "{name}: {key}");
        }
        assert_eq!(list(&case[1]).len(), 2, "{name}");
        let mut found: V = case[0][3]
            .as_object()
            .expect("the content before the call")
            .keys()
            .map(|key| (key.clone(), reference(&format!("case.0.3.{key}"))))
            .collect();
        found["replaced"] = json!({"$set":reference("case.0.3.replaced")});
        // Serialize both sides in Node, because the order of the keys counts.
        let result = |root: &str, answer: &str| -> V {
            let members: V = MEMBERS[..10]
                .iter()
                .map(|key| ((*key).to_owned(), reference(&format!("{root}.{key}"))))
                .collect();
            text(json!([members, reference(answer)]))
        };
        steps.extend([
            // Keep the key order of the captured text.
            hold("case", ordered(line)),
            hold("found", found),
            call_as(
                "answer",
                &format!("content-actions.ACTIONS.{name}"),
                json!([
                    reference("found"),
                    reference("case.0.1"),
                    reference("case.0.2")
                ]),
            ),
            result("found", "answer"),
            result("case.1.0", "case.1.1"),
            show(reference("found.replaced")),
            show(reference("case.1.0.replaced")),
        ]);
        seen.insert(name.clone());
        names.push(name);
    }
    let rows = run(steps);
    for (index, (name, replies)) in names.iter().zip(rows.chunks(7)).enumerate() {
        let case = format!("{name} case {}", index + 1);
        assert!(replies[2].get("value").is_some(), "{case}: {}", replies[2]);
        assert!(replies[4].is_string(), "{case}");
        assert_eq!(replies[3], replies[4], "{case}");
        assert!(replies[6].is_array(), "{case}");
        assert_eq!(replies[5], replies[6], "{case}");
    }
    assert_eq!(seen.len(), 30);
}

#[test]
fn an_explicit_callback_result_stays_distinct_from_a_missing_result_across_the_content_bridge() {
    let through = |result: V| {
        call(
            "content-actions.ACTIONS.through",
            json!([reference("found"), true, {"rule":{"through":"body"},"given":{"body":result}}]),
        )
    };
    let location = json!({"file":"View.kt","line":7,"column":4,"start":98,"end":103});
    let item = |callback: V| {
        json!({"type":"View","arguments":{"callback":callback,"body":undefined()},
            "location":location})
    };
    let rows = run(vec![
        hold("found", json!({"children":[]})),
        through(undefined()),
        through(V::Null),
        hold("callback", json!({"$callback":"value"})),
        call(
            "content-actions.ACTIONS.children",
            json!([reference("found"), item(reference("callback")),
                {"rule":{"children":true},"given":{}}]),
        ),
        show(reference("found.children")),
        same(
            reference("found.children.0.arguments.callback"),
            reference("callback"),
        ),
    ]);
    assert_eq!(value(&rows[1]), false);
    assert_eq!(value(&rows[2]), &undefined());
    value(&rows[4]);
    assert_eq!(rows[5], json!([item(json!({"$function":true}))]));
    assert_eq!(rows[6], true);
}

#[test]
fn localized_entries_supply_slot_text_while_retaining_the_source_order_of_numbered_entries() {
    let entry = json!({"type":"Item","arguments":{"role":"Role.delete"}});
    let completed = json!({"type":"Item","arguments":{"role":"Role.delete","label":"Delete"}});
    let rows = run(vec![
        hold("found", json!({"slots":{},"numbers":{}})),
        call(
            "content-actions.ACTIONS.slot",
            json!([reference("found"), ["First", entry], {
                "rule":{"slot":"title","words":"words","entry":"label",
                    "numbered":{"deletes":["role","delete"]}},
                "given":{},
                "speaker":{"complete":returns("complete", completed)}
            }]),
        ),
        show(reference("found")),
        calls("complete"),
    ]);
    value(&rows[1]);
    assert_eq!(
        rows[2],
        json!({"slots":{"title":["First","Delete"]},"numbers":{"deletes":1}})
    );
    // The speaker completes this entry, so its fixed answer is the right one.
    let asked = list(&rows[3]);
    assert!(!asked.is_empty());
    for args in asked {
        assert_eq!(args[0], entry);
    }
}
