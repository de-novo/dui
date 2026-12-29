//! Bind display measurements and observed Android SDK resources to the
//! existing part and window planners. Keep live values out of JSON plans.
use super::*;
mod compose;
mod views;
mod windows;
#[link(wasm_import_module = "objects")]
unsafe extern "C" {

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
fn given(k: &str) -> Outcome {
    single(context("given"), text(k))
}
fn near(k: &str) -> Outcome {
    single(context("near"), text(k))
}
fn read(k: Js, what: &str) -> Outcome {
    pair(context("around"), k, text(what))
}
fn around(k: &str, what: &str) -> Outcome {
    read(rule(k), what)
}
fn number(v: Js, what: Js) -> Outcome {
    pair(port("numberOf"), v, what)
}
fn measure(v: Js) -> Outcome {
    single(port("measurement"), v)
}
fn select(op: Js, input: Js) -> Outcome {
    pair(port("selection"), object([("part", op)]), input)
}
fn plan(op: &str, input: Js) -> Outcome {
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
fn original(kind: &str, source: Js, face: Js, observed: Js) -> Outcome {
    Ok(match kind {
        "barDivider" => last(),
        "behindWindow" => wrap(around("wallpaper", "the picture of the wallpaper")?),
        "rightToLeft" => wrap(around("direction", "the direction of the user's language")?),
        "stateAnimator" => get(observed, source),
        "plainRows" => observed,
        "foundLinks" => wrap(around("color", "the color of links")?),
        "fontFile" => wrap(read(
            field_name(rule("name"), "@", face),
            &format!("the family name in the font {}", string_value(face)),
        )?),
        _ => NONE,
    })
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
fn writes(kind: &str, input: Js, observed: Js) -> Outcome {
    let mut reply = plan(kind, input)?;
    if reply.yes("needDark") {
        let dark = single(
            port("channels"),
            around("dark", "the dark neutral color of the system")?,
        )?;
        reply = plan(kind, spread(input, object([("dark", dark)])))?;
    }
    let facts = if is_array(reply) {
        reply
    } else {
        reply.field("facts")
    };
    if !truth(facts) {
        return Ok(fresh());
    }
    let gives = array();
    for row in entries(facts) {
        let more = more(row);
        let mut value = row.field("value");
        let source = row.field("source");
        if source != NONE {
            let entry = original(kind, source, row.field("face"), observed)?;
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
            triple(context("like"), row.field("path"), value, more)?,
        );
    }
    let result = object([("gives", gives)]);
    if reply.field("drop").yes("length") {
        put(result, "drop", reply.field("drop"))
    }
    Ok(result)
}
fn write(kind: &str, input: Js) -> Outcome {
    writes(kind, input, NONE)
}
fn change() -> Outcome {
    let (change, fact) = (Js(1), Js(2));
    if change.yes("drop") {
        if includes(change.field("drop"), fact.field("path")) {
            return Ok(spread(fact, object([("dropped", boolean(true))])));
        }
    } else if truth(plan(
        "themeScope",
        object([("scope", change.field("scope")), ("on", fact.field("on"))]),
    )?) {
        return Ok(spread(
            fact,
            wrap(views::pick(fact.field("value"), change.field("theme"))?),
        ));
    }
    Ok(fact)
}

#[unsafe(no_mangle)]
pub extern "C" fn android_context() -> u32 {
    reply(views::apply(&string_value(Js(1))))
}
#[unsafe(no_mangle)]
pub extern "C" fn android_change() -> u32 {
    reply(change())
}
