//! Bind display measurements and observed Android SDK resources to the
//! existing part and window planners. Keep live values out of JSON plans.
use super::*;
mod views;
mod windows;
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn apply_three(f: Js, a: Js, b: Js, c: Js) -> Js;
    safe fn negative_zero(v: Js) -> bool;
}
fn port(name: &str) -> Js {
    Js(3).field(name)
}
fn context(name: &str) -> Js {
    Js(2).field(name)
}
fn rule(k: &str) -> Js {
    context("rule").field(k)
}
fn given(k: &str) -> Js {
    apply_one(context("given"), text(k))
}
fn near(k: &str) -> Js {
    apply_one(context("near"), text(k))
}
fn read(k: Js, what: &str) -> Js {
    apply_pair(context("around"), k, text(what))
}
fn around(k: &str, what: &str) -> Js {
    read(rule(k), what)
}
fn number(v: Js, what: Js) -> Js {
    apply_pair(port("numberOf"), v, what)
}
fn measure(v: Js) -> Js {
    apply_one(port("measurement"), v)
}
fn select(op: Js, input: Js) -> Js {
    apply_pair(port("selection"), object([("part", op)]), input)
}
fn plan(op: &str, input: Js) -> Js {
    select(object([("write", text(op))]), input)
}
fn put(v: Js, k: &str, x: Js) {
    set(v, text(k), x)
}
fn absent(v: Js) -> bool {
    v == NONE || null(v)
}
fn yes(v: Js) -> bool {
    equal(v, boolean(true))
}
fn no(v: Js) -> bool {
    equal(v, boolean(false))
}
fn fallback(v: Js, f: impl FnOnce() -> Js) -> Js {
    if absent(v) { f() } else { v }
}
fn last() -> Js {
    entries(context("read")).next_back().unwrap_or(NONE)
}
fn original(kind: &str, source: Js, face: Js, observed: Js) -> Js {
    match kind {
        "barDivider" => last(),
        "behindWindow" => wrap(around("wallpaper", "the picture of the wallpaper")),
        "rightToLeft" => wrap(around("direction", "the direction of the user's language")),
        "stateAnimator" => get(observed, source),
        "plainRows" => observed,
        "foundLinks" => wrap(around("color", "the color of links")),
        "fontFile" => wrap(read(
            field_name(rule("name"), "@", face),
            &format!("the family name in the font {}", string_value(face)),
        )),
        _ => NONE,
    }
}
fn more(row: Js) -> Js {
    let more = fresh();
    for key in row.fields() {
        if !matches!(
            string_value(key).as_str(),
            "path" | "value" | "source" | "useState" | "clearOn" | "face" | "solid"
        ) {
            define(more, key, get(row, key))
        }
    }
    more
}
fn restore(model: Js) {
    if !truth(model) {
        return;
    }
    let value = model.field("value");
    if (model.is("kind", "number") || model.is("kind", "length")) && is_string(value) {
        put(model, "value", numeric(as_number(value)))
    }
    for (kind, key) in [("color", "value"), ("length", "unit")] {
        if model.is("kind", kind) && !own(model, text(key)) {
            put(model, key, NONE)
        }
    }
}
fn writes(kind: &str, input: Js, observed: Js) -> Js {
    let mut reply = plan(kind, input);
    if reply.yes("needDark") {
        let dark = apply_one(
            port("channels"),
            around("dark", "the dark neutral color of the system"),
        );
        reply = plan(kind, spread(input, object([("dark", dark)])));
    }
    let facts = if is_array(reply) {
        reply
    } else {
        reply.field("facts")
    };
    if !truth(facts) {
        return fresh();
    }
    let gives = array();
    for row in entries(facts) {
        let more = more(row);
        let mut value = row.field("value");
        let source = row.field("source");
        if source != NONE {
            let entry = original(kind, source, row.field("face"), observed);
            value = strict_get(entry, text("value"));
            if row.yes("useState") {
                put(more, "state", entry.field("state"))
            }
            if row.yes("solid") {
                value = spread(value, object([("solid", row.field("solid"))]))
            }
        }
        if row.yes("clearOn") {
            put(more, "on", NONE)
        }
        restore(more.field("model").field("value"));
        append(
            gives,
            apply_three(context("like"), row.field("path"), value, more),
        );
    }
    let result = object([("gives", gives)]);
    if reply.field("drop").yes("length") {
        put(result, "drop", reply.field("drop"))
    }
    result
}
fn write(kind: &str, input: Js) -> Js {
    writes(kind, input, NONE)
}
#[unsafe(no_mangle)]
pub extern "C" fn android_context() -> u32 {
    let kind = string_value(Js(1));
    views::apply(&kind)
        .unwrap_or_else(|| windows::apply(&kind))
        .0
}
#[unsafe(no_mangle)]
pub extern "C" fn android_change() -> u32 {
    let (change, fact) = (Js(1), Js(2));
    if change.yes("drop") {
        if includes(change.field("drop"), fact.field("path")) {
            return spread(fact, object([("dropped", boolean(true))])).0;
        }
    } else if truth(plan(
        "themeScope",
        object([("scope", change.field("scope")), ("on", fact.field("on"))]),
    )) {
        return spread(
            fact,
            wrap(views::pick(fact.field("value"), change.field("theme"))),
        )
        .0;
    }
    fact.0
}
