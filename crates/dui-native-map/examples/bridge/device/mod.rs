//! Derive device and route parts before the converter visits a widget.
use super::surroundings::{builtins, returned};
use super::*;
mod menu;
mod route;
mod splash;
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn apply_pair(callback: Js, a: Js, b: Js) -> Js;
    safe fn apply_three(callback: Js, a: Js, b: Js, c: Js) -> Js;
    safe fn includes(values: Js, key: Js) -> bool;
}
fn absent(v: Js) -> bool {
    v == NONE || null(v)
}
fn or(v: Js, other: Js) -> Js {
    if absent(v) { other } else { v }
}
fn lookup(v: Js, k: Js) -> Js {
    if truth(v) && own(v, k) {
        get(v, k)
    } else {
        NONE
    }
}
fn items(v: Js) -> impl Iterator<Item = Js> {
    let n = if is_array(v) { length(v) } else { 0 };
    (0..n).map(move |i| at(v, i))
}
fn omit(args: Js, keys: &[Js]) -> Js {
    let result = fresh();
    if !absent(args) {
        for key in args.fields() {
            if !keys.iter().any(|&k| equal(k, key)) {
                set(result, key, get(args, key))
            }
        }
    }
    result
}
fn put(v: Js, k: &str, x: Js) {
    set(v, text(k), x)
}
fn plan(kind: &str, data: Js) -> Js {
    let plan = builtins::lasting("device plan", || {
        Ok(builtins::bound("plans.control", &[]))
    });
    apply_pair(plan.unwrap_or(NONE), text(kind), data)
}
pub(super) use route::{bar, route};

pub(super) fn parts(rules: Js, timed: Js) -> Js {
    let action = menu::apply(rules.field("actionItems"), timed);
    splash::apply(rules.field("startWindow"), action)
}
pub(super) fn composed(node: Js, facts: Js, rule: Js) -> Js {
    let args = node.field("arguments");
    let args = if args == NONE { fresh() } else { args };
    if !truth(rule) {
        return args;
    }
    let (side, beside) = (rule.field("side"), rule.field("beside"));
    let side_key = side.field("argument");
    let turned = side != NONE
        && equal(
            last_name(js_string(get(args, side_key))),
            side.field("turns"),
        );
    let places = rule.field("into");
    let keeps = rule.field("keeps");
    let takes = or(rule.field("takes"), array());
    let shares = or(rule.field("shares"), array());
    let own = fresh();
    let moved = fresh();
    for k in args.fields() {
        let moves = if truth(keeps) {
            !includes(keeps, k)
        } else {
            includes(takes, k)
        };
        if !moves && !equal(k, side_key) && !equal(k, beside) {
            set(own, k, get(args, k))
        }
        if moves || includes(shares, k) {
            set(moved, k, get(args, k))
        }
    }
    let other = get(args, beside);
    if other != NONE {
        set(own, at(places, u32::from(!turned)), other)
    }
    let part = object([
        ("type", rule.field("part")),
        ("arguments", spread(rule.field("with"), moved)),
    ]);
    if rule.yes("declares") {
        put(part, "declares", rule.field("declares"))
    }
    if length(facts) > 0 {
        put(part, "facts", facts)
    }
    set(own, at(places, u32::from(turned)), part);
    own
}
mod modifiers;
