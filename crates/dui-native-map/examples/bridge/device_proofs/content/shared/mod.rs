//! Keep full converter results and validate the live node before JSON transport.
use super::{V, json, run};
mod catalog;
mod gtk;
mod widgets;
fn list(v: &V) -> &[V] {
    v.as_array().expect("array")
}
fn rows(v: &V) -> impl DoubleEndedIterator<Item = &V> {
    v.as_array().into_iter().flatten()
}
fn node(kind: &str, args: V) -> V {
    json!({"type":kind,"arguments":args})
}
fn root(platform: &str, kind: &str, args: V) -> V {
    json!({"platform":platform,"type":kind,"arguments":args,"location":{"file":"a","line":1,"column":1,"start":0,"end":20}})
}
fn trees(inputs: impl IntoIterator<Item = V>) -> Vec<V> {
    let mut calls = Vec::new();
    for input in inputs {
        let index = calls.len();
        calls.push(json!(["convertedTree", [input]]));
        calls.push(
            json!(["adapters/native-map/offline-styles.mts#validateNode",[{"$reply":[index]}]]),
        );
    }
    let mut nodes = vec![];
    let mut replies = run(calls).into_iter();
    while let Some(node) = replies.next() {
        assert_eq!(replies.next(), Some(json!(true)), "{node}");
        nodes.push(node);
    }
    nodes
}
fn texts(v: &V) -> Vec<&str> {
    if v["kind"] == "text" {
        vec![v["parts"][0]["value"].as_str().expect("text")]
    } else {
        rows(&v["children"]).flat_map(texts).collect()
    }
}
fn styles(v: &V) -> V {
    let mut out = json!({});
    for declaration in rows(&v["style"]) {
        out[declaration["property"].as_str().expect("property")] =
            declaration["value"]["value"].clone();
    }
    out
}
fn slots(v: &V) -> V {
    let mut out = json!({});
    for (name, ids) in v["control"]["slots"].as_object().into_iter().flatten() {
        let words: Vec<_> = rows(&v["children"])
            .filter(|n| list(ids).contains(&n["id"]))
            .flat_map(texts)
            .collect();
        out[name] = json!(words);
    }
    out
}
mod controls;
