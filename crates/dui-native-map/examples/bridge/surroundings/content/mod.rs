//! Carry live widgets through the catalog's ordered content writes.
use super::constructors;
use super::*;
#[path = "../../actions/mod.rs"]
pub(super) mod actions;
mod colors;
mod live_tree;
mod palette;
mod prepared;
mod selected;
mod steps;
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn slice(value: Js, start: f64, end: f64) -> Js;
    safe fn assign(target: Js, source: Js);
}
fn port(key: &str) -> Js {
    Js(5).field(key)
}
/// The same for the style converter, whose plain ports can fail.
fn wanted(key: &str) -> Outcome {
    Ok(port(key))
}
fn absent(v: Js) -> bool {
    v == NONE || null(v)
}
fn fallback(v: Js, default: impl FnOnce() -> Js) -> Js {
    if absent(v) { default() } else { v }
}
fn keyed(key: Js, value: Js) -> Js {
    let out = fresh();
    define(out, key, value);
    out
}
fn write(v: Js, key: &str, value: Js) -> Js {
    spread(v, object([(key, value)]))
}
fn populated(v: Js) -> impl Iterator<Item = (u32, Js)> {
    (0..length(v))
        .filter(move |&i| has(v, numeric(f64::from(i))))
        .map(move |i| (i, at(v, i)))
}
fn mapped(v: Js, mut apply: impl FnMut(u32, Js) -> Outcome) -> Outcome {
    let out = array();
    resize(out, length(v));
    for (i, item) in populated(v) {
        set(out, numeric(f64::from(i)), apply(i, item)?)
    }
    Ok(out)
}
fn read(node: Js, pass: Js, mut plan: Js) -> Outcome {
    if equal(plan, NONE) {
        plan = actions::call("widgets.plan", &[node, pass])?
    }
    let platform = node.field("platform");
    let kind = node.field("kind");
    let rules = actions::call("catalog.rules", &[platform, node.field("type"), kind])?;
    let exact = fallback(rules.field("exact"), fresh);
    let given = fallback(node.field("arguments"), fresh);
    let facts = fallback(node.field("facts"), array);
    let found = object([
        ("children", array()),
        ("style", array()),
        ("unresolved", array()),
        ("rest", fresh()),
        ("slots", fresh()),
        ("states", array()),
        ("numbers", fresh()),
        ("calendar", fresh()),
        ("first", array()),
        ("uncalled", array()),
        ("missing", array()),
        (
            "replaced",
            builtins::construct(builtins::global("Set"), &[])?,
        ),
        ("handed", array()),
    ]);
    for entry in entries(plan.field("actions")) {
        let name = at(entry, 0);
        let rule = get(
            if truth(at(entry, 1)) {
                exact
            } else {
                rules.field("any")
            },
            name,
        );
        let mut value = get(given, name);
        if rule.yes("code") {
            value = readers::callbacks::returned(value);
            let count = get(given, rule.field("count"));
            if is_array(value) && finite(count) && as_number(count).fract() == 0. {
                value = slice(value, 0., as_number(count))
            }
        }
        if value == NONE {
            append(found.field("uncalled"), name)
        } else {
            let action = actions::action_of(rule).unwrap_or_default();
            let context = object([
                ("platform", platform),
                ("name", name),
                ("rule", rule),
                ("given", given),
                ("apple", node.field("apple")),
                ("speaker", node.field("speaker")),
                ("facts", facts),
                ("read", builtins::bound("content.readContent", &[])),
            ]);
            match actions::act(action, found, value, context) {
                Ok(answer) if !equal(answer, boolean(false)) => continue,
                Ok(_) => {}
                Err(err) => {
                    let error = err.field("error");
                    if !builtins::is_missing(error) {
                        return Err(err);
                    }
                    append(found.field("missing"), error.field("message"));
                    continue;
                }
            }
        }
        append(found.field("unresolved"), name)
    }
    let pick = found.field("pick");
    if pick != NONE {
        let selected = if null(pick) {
            array()
        } else {
            builtins::method(
                found.field("children"),
                "slice",
                &[pick, add(pick, numeric(1.))],
            )?
        };
        set(found, text("children"), selected)
    }
    let rest = fresh();
    for name in entries(plan.field("rest")) {
        define(rest, name, get(given, name))
    }
    set(found, text("rest"), rest);
    if exact.yes("$control") {
        set(found, text("control"), exact.field("$control"))
    }
    if !equal(pass, text("shared")) {
        let usual = fallback(exact.field("$style"), fresh);
        let rows = array();
        for key in usual.fields() {
            append(rows, list(&[key, get(usual, key)]))
        }
        builtins::apply(
            found.field("style").field("unshift"),
            found.field("style"),
            rows,
        )?;
    }
    Ok(found)
}
fn written(op: &str, a: Js, b: Js, c: Js) -> Outcome {
    match op {
        "withContentColors" => colors::project(a, b, c),
        "asCall" => Ok(colors::as_call(a, b, c)),
        "withSelected" => selected::mark(a, b, c),
        "readContent" => read(a, fallback(b, || text("all")), c),
        "defaultContent" => Ok(fallback(
            actions::call("catalog.rules", &[a.field("platform"), a.field("type")])?
                .field("exact")
                .field("$content"),
            fresh,
        )),
        _ => prepared::run(text(op), a, b, c),
    }
}
mod convert;
mod date_host;
mod geometry;
mod groups;
#[path = "../../dates/mod.rs"]
mod live_dates;
mod program;
mod proofs;
#[path = "../../readers/mod.rs"]
pub(super) mod readers;
mod rich;
mod screens;
mod styles;
mod themes;
mod word_host;
mod words;
