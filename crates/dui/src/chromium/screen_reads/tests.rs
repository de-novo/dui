use super::observation;
use serde_json::{Value, json};

fn reading(changes: Value) -> Value {
    let mut reading = json!({
        "selectorMatches":1,"selectorVisible":true,"fact":null,
        "navigation":{"name":"http://localhost:1/orders","status":200},"canonicals":[],
        "baseURI":"http://localhost:1/orders","origin":"http://localhost:1","pathname":"/orders",
        "path":"/orders?a=1","width":390,"text":"Orders","emptyMount":false,"selects":[],
        "elements":[],"slots":{},"instances":{},"hits":[],"overlaySlots":[],"pendingTimers":0,
    });
    for (key, value) in changes.as_object().expect("changes") {
        reading[key] = value.clone();
    }
    reading
}

fn observed(changes: Value) -> Value {
    observation(reading(changes), &Value::Null)
}

#[test]
fn a_plain_sample_has_only_what_every_screen_has() {
    assert_eq!(
        observed(json!({})).to_string(),
        json!({
            "ready":true,"selectorVisible":true,"documentStatus":200,"canonicalPath":null,
            "slots":{},"instances":{},"hits":[],"text":"Orders","path":"/orders?a=1","width":390,
        })
        .to_string()
    );
    assert_eq!(observation(Value::Null, &Value::Null), Value::Null);
    assert_eq!(
        observed(json!({"navigation":null}))["documentStatus"],
        Value::Null
    );
    let zero = json!({"navigation":{"name":"","status":0}});
    assert_eq!(observed(zero)["documentStatus"], Value::Null);
}

#[test]
fn a_source_fact_decides_readiness_instead_of_the_selector() {
    assert_eq!(observed(json!({"selectorMatches":0}))["ready"], false);
    let assertion = json!({"fact":{"kind":"text","text":"Orders"},"source":"a.tsx"});
    for (matches, visible) in [(0, true), (1, false)] {
        let fact = json!({"matched":true,"visible":visible});
        let sample = observation(
            reading(json!({"selectorMatches":matches,"fact":fact})),
            &assertion,
        );
        assert_eq!(sample["ready"], visible);
        assert_eq!(
            sample["screenAssertion"],
            json!({
                "fact":assertion["fact"],"source":"a.tsx","matched":true,"visible":visible,
            })
        );
    }
    // An assertion without a fact proves nothing.
    let sample = observation(reading(json!({})), &json!({"source":"a.tsx"}));
    assert_eq!(sample["ready"], true);
    assert!(sample.get("screenAssertion").is_none());
}

#[test]
fn a_canonical_path_needs_one_local_link() {
    for (links, expected) in [
        (json!([" /orders/?q=1#top "]), json!("/orders/?q=1#top")),
        (json!(["list?#"]), json!("/list")),
        (json!(["http://localhost:1/x"]), json!("/x")),
        (json!(["https://example.com/x"]), Value::Null),
        (json!(["http://localhost:2/x"]), Value::Null),
        (json!(["/a", "/a"]), Value::Null),
        (json!(["  "]), Value::Null),
        (json!([null]), Value::Null),
        (json!(["http://"]), Value::Null),
    ] {
        let sample = observed(json!({"canonicals":links}));
        assert_eq!(sample["canonicalPath"], expected, "{links}");
    }
}

#[test]
fn only_the_answered_root_route_reports_a_redirect() {
    let root = |status: u32| json!({"name":"http://localhost:1/","status":status});
    let sample = observed(json!({"navigation":root(200)}));
    assert_eq!(sample["redirectedTo"], "/orders?a=1");
    assert_eq!(sample["documentOrigin"], "http://localhost:1");
    for changes in [
        json!({}),
        json!({"navigation":root(404)}),
        json!({"navigation":root(200),"pathname":"/"}),
    ] {
        let sample = observed(changes);
        assert!(sample.get("redirectedTo").is_none());
        assert!(sample.get("documentOrigin").is_none());
    }
}

#[test]
fn a_select_lists_its_first_six_different_values() {
    let sample = observed(json!({"selects":[
        {"current":"b","values":["a","a","b","c","d","e","f","g"]},
        {"current":"a","values":["a","a"]},
    ]}));
    assert_eq!(
        sample["selectOptions"],
        json!([{"current":"b","values":["a","b","c","d","e","f"]}])
    );
}

#[test]
fn a_sample_names_what_changes_on_its_own() {
    let element = |tag: &str, busy: bool| json!({"tag":tag,"busy":busy});
    let sample = observed(json!({
        "emptyMount":true,"pendingTimers":2,"hits":["b","a","\u{ffff}","\u{10000}"],
        "overlaySlots":["y","x"],
        "elements":[element("p",false),element("svg",true),element("svg",false)],
    }));
    assert_eq!(sample["emptyMount"], true);
    assert_eq!(sample["pendingTimers"], 2);
    assert_eq!(sample["hits"], json!(["a", "b", "\u{10000}", "\u{ffff}"]));
    assert_eq!(sample["overlaySlots"], json!(["x", "y"]));
    assert_eq!(sample["volatile"], json!(["svg#0"]));
    assert_eq!(sample["renderTree"].as_array().map(Vec::len), Some(3));
}
