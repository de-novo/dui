//! Registry lookup, live SDK input selection and replacement order.
use super::*;
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn add(a: Js, b: Js) -> Js;
    pub(super) safe fn includes(a: Js, b: Js) -> bool;
    safe fn flat_one(a: Js) -> Js;
    safe fn is_number(a: Js) -> bool;
    safe fn apply_pair(f: Js, a: Js, b: Js) -> Js;
    safe fn invoke(f: Js, params: Js) -> Js;
    safe fn define(a: Js, key: Js, value: Js);
    safe fn resize(a: Js, n: u32);
}
fn entries(v: Js) -> impl DoubleEndedIterator<Item = Js> {
    (0..length(v)).map(move |i| at(v, i))
}
fn field_name(a: Js, sep: &str, b: Js) -> Js {
    add(add(js_string(a), text(sep)), js_string(b))
}
fn bare(v: Js) -> Js {
    if is_object(v) && !is_array(v) && length(keys(v)) == 1 && has(v, text("value")) {
        v.field("value")
    } else {
        v
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn surrounding_index() -> u32 {
    let (modules, platforms) = (Js(1), Js(2));
    let operations = fresh();
    for module in entries(modules) {
        for name in module.fields() {
            if own(operations, name) && truth(name) {
                return object([("duplicate", name)]).0;
            }
            define(operations, name, get(module, name));
        }
    }
    let index = fresh();
    for platform in platforms.fields() {
        for rule in entries(get(platforms, platform).field("rules")) {
            for path in entries(rule.field("inputs")) {
                define(index, field_name(platform, "/", path), rule)
            }
        }
    }
    object([("index", index), ("operations", operations)]).0
}
fn map_value(v: Js, pixels: bool) -> Js {
    if is_number(v) {
        return if pixels {
            apply_one(Js(5).field("measurement"), v)
        } else if finite(v) {
            numeric(dui_native_map::foundation::number::six_decimals(as_number(
                v,
            )))
        } else {
            v
        };
    }
    if !is_object(v) {
        return if pixels { Js(6) } else { v };
    }
    if !pixels && is_array(v) {
        let out = array();
        resize(out, length(v));
        for i in 0..length(v) {
            let key = numeric(f64::from(i));
            if has(v, key) {
                set(out, key, map_value(at(v, i), false))
            }
        }
        return out;
    }
    let out = fresh();
    for key in v.fields() {
        define(out, key, map_value(get(v, key), pixels))
    }
    out
}
#[unsafe(no_mangle)]
pub extern "C" fn surrounding_round() -> u32 {
    map_value(Js(1), false).0
}
#[unsafe(no_mangle)]
pub extern "C" fn surrounding_like() -> u32 {
    let out = copy(Js(1));
    set(out, text("unit"), NONE);
    let out = spread(out, Js(4));
    set(out, text("path"), Js(2));
    set(out, text("value"), map_value(Js(3), false));
    out.0
}
#[unsafe(no_mangle)]
pub extern "C" fn surrounding_named() -> u32 {
    let suffix = add(text("."), js_string(Js(2)));
    let found = entries(Js(1))
        .rfind(|v| string_value(v.field("path")).ends_with(&string_value(suffix)))
        .unwrap_or(NONE);
    if truth(Js(3)) {
        found.0
    } else {
        bare(found.field("value")).0
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn surrounding_read() -> u32 {
    let (platform, around, names, screen, ports) = (Js(1), Js(2), Js(3), Js(4), Js(5));
    let wanted = flat_one(list(&[names]));
    let same = || entries(around).filter(|fact| equal(fact.field("platform"), platform));
    if let Some(found) = same().rfind(|fact| {
        let path = fact.field("path");
        let name = if fact.yes("on") {
            field_name(path, "@", fact.field("on"))
        } else {
            path
        };
        includes(wanted, name)
    }) {
        return wrap(bare(found.field("value"))).0;
    }
    let facts = screen.field("facts");
    let own =
        same().rfind(|fact| entries(wanted).any(|key| equal(get(facts, key), fact.field("path"))));
    let scale = same()
        .rfind(|fact| equal(fact.field("path"), screen.field("ratio")))
        .unwrap_or(NONE)
        .field("value");
    if let Some(fact) = own
        && truth(scale)
    {
        let input = object([
            ("pixels", map_value(fact.field("value"), true)),
            ("scale", apply_one(ports.field("measurement"), scale)),
        ]);
        return wrap(bare(apply_pair(
            ports.field("display"),
            text("screenPoints"),
            input,
        )))
        .0;
    }
    object([("missing", at(wanted, 0))]).0
}
fn rule_of(index: Js, fact: Js) -> Js {
    get(
        index,
        field_name(fact.field("platform"), "/", fact.field("path")),
    )
}
#[unsafe(no_mangle)]
pub extern "C" fn surrounding_rules() -> u32 {
    let rules = array();
    for fact in entries(Js(1)) {
        let rule = rule_of(Js(2), fact);
        if truth(rule) && !includes(rules, rule) {
            append(rules, rule)
        }
    }
    rules.0
}
#[unsafe(no_mangle)]
pub extern "C" fn surrounding_group() -> u32 {
    let (read, others) = (array(), array());
    for fact in entries(Js(1)) {
        if !fact.yes("dropped") && equal(rule_of(Js(2), fact), Js(3)) {
            append(read, fact)
        } else {
            append(others, fact)
        }
    }
    object([("read", read), ("others", others)]).0
}
fn extend_array(out: Js, values: Js) {
    if is_array(values) {
        for v in entries(values) {
            append(out, v)
        }
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn surrounding_problem() -> u32 {
    let out = array();
    for fact in entries(Js(1)) {
        append(
            out,
            if includes(Js(2), fact) {
                spread(fact, object([("value", NONE), ("problem", Js(3))]))
            } else {
                fact
            },
        )
    }
    out.0
}
#[unsafe(no_mangle)]
pub extern "C" fn surrounding_apply() -> u32 {
    let (facts, read, used, change, lookup) = (Js(1), Js(2), Js(3), Js(4), Js(5));
    let out = array();
    let take = change.field("take");
    if is_array(take) {
        for i in entries(take) {
            append(used, get(facts, i))
        }
    }
    let mut inserted = false;
    for (i, fact) in entries(facts).enumerate() {
        if !inserted && equal(fact, at(read, 0)) {
            extend_array(out, change.field("gives"));
            inserted = true
        }
        let replacement = if change.yes("instead") {
            apply_pair(lookup, change.field("instead"), fact)
        } else {
            NONE
        };
        if replacement != NONE && !null(replacement) {
            if is_array(replacement) {
                extend_array(out, replacement)
            } else {
                append(out, replacement)
            }
        } else if !includes(used, fact) {
            let mut next = get(change.field("changes"), numeric(i as f64));
            if (next == NONE || null(next)) && change.yes("change") {
                let reply = invoke(change.field("change"), list(&[fact]));
                if reply.yes("failed") {
                    return reply.0;
                }
                next = reply.field("value");
            }
            append(
                out,
                if next == NONE || null(next) {
                    fact
                } else {
                    next
                },
            );
        }
    }
    extend_array(out, change.field("last"));
    wrap(out).0
}
#[unsafe(no_mangle)]
pub extern "C" fn surrounding_finish() -> u32 {
    let out = array();
    for fact in entries(Js(1)) {
        if !fact.yes("dropped") {
            append(out, fact)
        }
    }
    out.0
}
mod android;
mod choices;
mod gtk;
mod state_blocks;
mod visual;

// A thrown host exception bypasses Wasm stack cleanup. Return the original
// exception handle to the outermost JS caller after all Rust frames unwind.
pub(super) type Outcome = Result<Js, Js>;
pub(super) fn callback(f: Js, args: &[Js]) -> Outcome {
    let reply = invoke(f, list(args));
    if reply.yes("failed") {
        Err(reply)
    } else {
        Ok(reply.field("value"))
    }
}
fn single(f: Js, a: Js) -> Outcome {
    callback(f, &[a])
}
fn pair(f: Js, a: Js, b: Js) -> Outcome {
    callback(f, &[a, b])
}
fn triple(f: Js, a: Js, b: Js, c: Js) -> Outcome {
    callback(f, &[a, b, c])
}
fn reply(result: Outcome) -> u32 {
    match result {
        Ok(v) => wrap(v),
        Err(error) => error,
    }
    .0
}
#[path = "../around/mod.rs"]
mod around;
pub(super) mod builtins;
use crate::views::live::collection::deep_equal;
use content::actions::call as operation;
pub(super) use content::{actions::said, readers::callbacks::returned};
mod constructors;
mod content;
mod dialogs;
mod motion;
mod navigation;
mod shortcuts;
mod windows;
