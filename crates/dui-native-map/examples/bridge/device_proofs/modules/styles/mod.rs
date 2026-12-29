//! Resolved SDK style facts through the live style and control converters.
use super::*;

/// An object that keeps the given key order. `json!` would sort it.
macro_rules! ordered {
    ($($key:literal : $value:expr),* $(,)?) => {
        super::object(vec![$(($key, serde_json::json!($value))),*])
    };
}
mod apple;
mod desktop;
mod desktop_text;
mod edit;
mod fields;
mod flutter_buttons;
mod flutter_fields;
mod flutter_sliders;
mod flutter_surfaces;
mod fonts;
mod paint;
mod scroll;
mod toggles;

type Check = Box<dyn FnOnce(&[V])>;
/// Steps of one Node process, each group with the check of its own replies.
#[derive(Default)]
struct Checks {
    steps: Vec<V>,
    checks: Vec<(std::ops::Range<usize>, Check)>,
}
impl Checks {
    /// Add steps. The check gets the returned value of each call and the
    /// plain reply of every other step.
    fn then(&mut self, steps: Vec<V>, check: impl FnOnce(&[V]) + 'static) {
        let start = self.steps.len();
        self.steps.extend(steps);
        self.checks.push((start..self.steps.len(), Box::new(check)));
    }
    /// Add steps that must all return the same value.
    fn equal(&mut self, label: impl Into<String>, steps: [V; 2]) {
        let label = label.into();
        self.then(steps.into(), move |r| assert_eq!(r[0], r[1], "{label}"));
    }
    fn finish(self) {
        assert!(!self.checks.is_empty());
        let is_call: Vec<bool> = self.steps.iter().map(|s| s[0] == "$call").collect();
        let rows: Vec<V> = run(self.steps)
            .into_iter()
            .zip(is_call)
            .map(|(row, called)| if called { value(&row).clone() } else { row })
            .collect();
        for (range, check) in self.checks {
            assert!(!range.is_empty());
            check(&rows[range]);
        }
    }
}

fn object<K: Into<String>>(entries: Vec<(K, V)>) -> V {
    let entries: Vec<_> = entries
        .into_iter()
        .map(|(key, value)| json!([key.into(), value]))
        .collect();
    json!({ "$object": entries })
}
/// A finite number as JSON writes it. A whole number has no fraction there.
fn num(n: f64) -> V {
    if n.fract() == 0.0 {
        json!(n as i64)
    } else {
        json!(n)
    }
}
fn dp(value: impl Into<V>) -> V {
    json!({"value":value.into(),"unit":"dp"})
}
fn plain(value: impl Into<V>) -> V {
    json!({ "value": value.into() })
}
fn node(kind: impl Into<String>, args: V) -> V {
    json!({"type":kind.into(),"arguments":args})
}
fn with(target: &V, key: &str, value: impl Into<V>) -> V {
    let mut next = target.clone();
    next[key] = value.into();
    next
}
/// A Flutter fact that was written at one place of a Dart file.
fn flutter_fact(path: &str, value: V, text: &str, file: &str, end: u32) -> V {
    json!({"platform":"Flutter","path":path,"value":value,
        "from":{"syntax":"inline","text":text,"location":place(file, end)}})
}
fn place(file: &str, end: u32) -> V {
    json!({"file":file,"line":1,"column":1,"start":0,"end":end})
}
/// The whole control tree of a Flutter widget with resolved facts.
fn control(at: V, kind: &str, args: V, facts: Vec<V>) -> V {
    call(
        "content-host.controlTree",
        json!([
            {"platform":"flutter","type":kind,"arguments":args,"location":at,"facts":facts},
            export("offline-styles.convertElement")
        ]),
    )
}
/// Convert each element. The reply has one row for each.
fn convert(elements: Vec<Vec<V>>) -> V {
    call("offline-styles.convertElements", json!([elements]))
}
fn convert_case(platform: &str, facts: Vec<V>, around: Vec<V>) -> V {
    call(
        "context-proof.convertCase",
        json!([{"platform":platform,"facts":facts,"around":around}]),
    )
}

fn is_undefined(v: Option<&V>) -> bool {
    v.is_none_or(|v| *v == undefined())
}
/// Whether a member is absent or `undefined`.
fn absent(v: &V, key: &str) -> bool {
    assert!(v.is_object(), "an object, not {v}");
    is_undefined(v.get(key))
}
/// The items of an optional list.
fn items<'a>(v: &'a V, key: &str) -> &'a [V] {
    match v.get(key) {
        None => &[],
        Some(list) if *list == undefined() => &[],
        Some(list) => list
            .as_array()
            .unwrap_or_else(|| panic!("{key} is a list, not {list}")),
    }
}
/// All style writes of one part of a control.
fn part<'a>(node: &'a V, slot: &str) -> Vec<&'a V> {
    items(&node["control"], "parts")
        .iter()
        .filter(|p| p["part"] == slot)
        .flat_map(|p| items(p, "style"))
        .collect()
}
/// The last write of a property.
fn style<'a>(node: &'a V, name: &str) -> Option<&'a V> {
    items(node, "style").iter().rfind(|d| d["property"] == name)
}
fn painted<'a>(node: &'a V, name: &str) -> Option<&'a V> {
    let found = style(node, name)?["value"].get("value");
    if is_undefined(found) { None } else { found }
}
/// The unresolved entries report the source text of this fact.
fn reports(node: &V, fact: &V) -> bool {
    items(node, "unresolvedStyle")
        .iter()
        .any(|d| d["text"] == fact["from"]["text"])
}
/// The recorded widget of the Flutter host, with its facts.
fn recorded(variant: &str) -> V {
    let host: V = serde_json::from_str(include_str!(
        "../../../../../../../rules/controls/measured/flutter-styles.v1.json"
    ))
    .expect("recorded Flutter styles");
    let tree = &host["cases"][format!("part.{variant}-material3")]["tree"];
    assert!(!items(tree, "facts").is_empty(), "{variant}");
    tree.clone()
}
/// A recorded fact with a source. Its own members win.
fn sourced(recorded: &V, base: V) -> V {
    let mut fact = base;
    for (key, value) in recorded.as_object().expect("recorded fact") {
        fact[key] = value.clone();
    }
    fact
}
