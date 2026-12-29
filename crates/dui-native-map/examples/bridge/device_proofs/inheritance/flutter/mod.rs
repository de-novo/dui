//! Flutter widget conversion with live builders, ambient settings and overrides.
use super::{V, json, run};
mod builders;
mod defaults;
mod icons;
mod inherited;
fn node(kind: &str, args: V) -> V {
    json!({"type":kind,"arguments":args})
}
fn text(data: &str) -> V {
    node("widgets.Text", json!({"data":data}))
}
fn short(widget: V) -> V {
    json!(["convertWidget", ["flutter", widget]])
}
fn convert(kind: &str, args: V) -> V {
    short(node(kind, args))
}
fn location() -> V {
    json!({"file":"main.dart","line":1,"column":1,"start":0,"end":1})
}
fn tree(mut widget: V) -> V {
    widget["location"] = location();
    widget["platform"] = json!("flutter");
    json!(["convertedTree", [widget]])
}
fn list(v: &V) -> &[V] {
    v.as_array().expect("array")
}
fn rows(v: &V) -> impl Iterator<Item = &V> {
    v.as_array().into_iter().flatten()
}
fn descendants(v: &V) -> Vec<&V> {
    fn visit<'a>(v: &'a V, out: &mut Vec<&'a V>) {
        if v.is_array() {
            for item in list(v) {
                visit(item, out);
            }
            return;
        }
        out.push(v);
        for child in rows(&v["content"]) {
            visit(child, out);
        }
        for slot in v["slots"].as_object().into_iter().flat_map(|m| m.values()) {
            visit(slot, out);
        }
    }
    let mut out = vec![];
    visit(v, &mut out);
    out
}
fn words(v: &V) -> Vec<&str> {
    descendants(v).into_iter().filter_map(V::as_str).collect()
}
fn gaps(v: &V) -> Vec<&str> {
    descendants(v)
        .into_iter()
        .flat_map(|node| rows(&node["open"]))
        .map(|s| s.as_str().expect("gap"))
        .collect()
}
mod measured;
