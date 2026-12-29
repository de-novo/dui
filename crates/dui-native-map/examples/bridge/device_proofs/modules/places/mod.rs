//! Regression tests of the placement, scroll and control modules.
use super::*;
mod android;
mod compose;
mod constraints;
mod controls;
mod declarations;
mod desktop;
mod gtk_sizes;
mod gtk_styles;
mod motion;
mod operations;
mod scroll;
mod surroundings;
mod winui;

/// Run steps and check that no `unused()` callback ran.
fn checked(mut steps: Vec<V>) -> Vec<V> {
    steps.push(calls("unused"));
    let mut rows = run(steps);
    assert_eq!(rows.pop(), Some(json!([])), "unexpected callback");
    rows
}
/// The usual fact builder of a rule: `(path, value, more) => fact`.
fn like() -> V {
    json!({"$log":"like","names":["path","value"]})
}
/// A callback that looks its first argument up, or else returns `other`.
fn looks_up_or(log: &str, table: V, other: V) -> V {
    json!({"$log":log,"table":table,"returns":other})
}
/// Change a member of a live value.
fn set(target: V, key: &str, value: V) -> V {
    json!(["$set", [target, key, value]])
}
/// The first argument of every logged call.
fn keys(log: &V) -> Vec<&V> {
    log.as_array()
        .expect("logged calls")
        .iter()
        .map(|args| &args[0])
        .collect()
}
/// Whether a member reads as `undefined`.
fn absent(value: &V, key: &str) -> bool {
    assert!(value.is_object(), "{value}");
    value.get(key).is_none_or(|member| *member == undefined())
}
/// Whether the error held under `name` is a `Missing` fact.
fn is_missing(name: &str) -> V {
    same(
        reference(&format!("{name}.constructor")),
        export("missing-fact.Missing"),
    )
}
fn list(value: &V) -> &Vec<V> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("a list, not {value}"))
}
fn nan() -> V {
    number("NaN")
}
fn infinity() -> V {
    number("Infinity")
}
fn below() -> V {
    number("-Infinity")
}
fn unmeasured() -> [V; 4] {
    [undefined(), nan(), infinity(), below()]
}
/// `first` with the members of `more` written over it.
fn with(first: &V, more: V) -> V {
    let mut out = first.clone();
    for (key, member) in more.as_object().expect("members") {
        out[key] = member.clone();
    }
    out
}
fn dp(value: impl Into<V>) -> V {
    json!({"value":value.into(),"unit":"dp"})
}
fn surrounded(facts: V, around: V) -> V {
    call("surroundings.withSurroundings", json!([facts, around]))
}
fn surrounded_as(name: &str, facts: V, around: V) -> V {
    call_as(
        name,
        "surroundings.withSurroundings",
        json!([facts, around]),
    )
}
fn flutter(path: &str, value: V) -> V {
    json!({"platform":"Flutter","path":path,"value":value})
}
fn problem(reply: &V) -> &str {
    let first = &value(reply)[0];
    first["problem"]
        .as_str()
        .unwrap_or_else(|| panic!("a problem, not {reply}"))
}
