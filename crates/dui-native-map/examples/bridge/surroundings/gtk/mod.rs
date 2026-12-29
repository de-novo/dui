//! Convert observed GTK measurements using the existing geometry and measure
//! planners. Only request SDK data when the selected planner asks for it.
use super::*;
mod columns;
mod desktop;
mod sizes;
mod values;

fn field(k: &str) -> Js {
    Js(2).field(k)
}
fn rule(k: &str) -> Js {
    field("rule").field(k)
}
fn port(k: &str) -> Js {
    Js(3).field(k)
}
fn given(k: &str) -> Outcome {
    single(field("given"), text(k))
}
fn near(k: &str) -> Outcome {
    single(field("near"), text(k))
}
fn around(k: &str, what: &str) -> Outcome {
    pair(field("around"), rule(k), text(what))
}
fn number(v: Js, k: Js) -> Outcome {
    pair(port("numberOf"), v, k)
}
fn measure(v: Js) -> Outcome {
    single(port("measurement"), v)
}
fn coerce(v: Js) -> Outcome {
    single(port("number"), v)
}
fn absent(v: Js) -> bool {
    v == NONE || null(v)
}
fn fallback(v: Js, d: Js) -> Js {
    if absent(v) { d } else { v }
}
fn yes(v: Js) -> bool {
    equal(v, boolean(true))
}
fn put(v: Js, k: &str, x: Js) {
    set(v, text(k), x)
}
fn like(path: Js, value: Js, more: Js) -> Outcome {
    triple(field("like"), path, value, more)
}
fn gives(rows: Js) -> Js {
    object([("gives", rows)])
}
fn one(path: Js, value: Js, more: Js) -> Outcome {
    Ok(gives(list(&[like(path, value, more)?])))
}
fn dp() -> Js {
    Js(5)
}
fn on(part: Js) -> Js {
    spread(dp(), object([("on", part)]))
}
fn issue(reason: &str) -> Js {
    object([("error", text(reason))])
}
fn missing(name: Js, kind: &str) -> Js {
    issue(&format!("{} is not a list of {kind}", string_value(name)))
}
fn select(k: &str, input: Js) -> Outcome {
    pair(port("place"), object([("gtk", text(k))]), input)
}
fn measured(k: &str, input: Js) -> Outcome {
    let request = spread(object([("op", rule("by")), ("rule", field("rule"))]), input);
    loop {
        let answer = select(k, request)?;
        let need = answer.field("need");
        if !truth(need) {
            return Ok(answer);
        }
        let path = fallback(answer.field("path"), get(field("rule"), need));
        let value = pair(field("around"), path, answer.field("what"))?;
        set(request, need, fallback(value, Js(4)))
    }
}
fn models(input: Js, target: Js) -> Outcome {
    let rows = array();
    for model in entries(measured("geometry", input)?) {
        let more = fresh();
        if truth(target) {
            put(more, "on", target)
        }
        put(more, "model", model);
        append(rows, like(text("model"), NONE, more)?)
    }
    Ok(gives(rows))
}
fn value(fact: Js) -> Js {
    let v = fact.field("value");
    fallback(v.field("value"), v)
}
fn word(v: Js, prefix: Js) -> Outcome {
    select(
        "measure",
        object([
            ("op", text("word")),
            ("value", js_string(fallback(v, text("")))),
            ("prefix", prefix),
        ]),
    )
}
fn dispatch() -> Outcome {
    let name = string_value(Js(1));
    let read = field("read");
    Ok(match name.as_str() {
        "word" => word(Js(6), Js(7))?,
        "values" => values::apply(Js(6))?,
        "change" => desktop::change(Js(6), Js(7))?,
        "measured" => measured(&string_value(Js(6)), Js(7))?,
        "pointedBox" => models(object([("rect", given("pointing-to")?)]), rule("on"))?,
        "partChosen" => {
            let last = entries(read).next_back().unwrap_or(NONE);
            let target = select(
                "appearance",
                object([
                    ("op", rule("by")),
                    ("rule", field("rule")),
                    ("value", js_string(value(last))),
                    ("path", at(read, 0).field("path")),
                ]),
            )?;
            one(rule("gives"), boolean(false), object([("on", target)]))?
        }
        "tabArrows" => {
            let tabs = around("tabs", "the widths of the tabs")?;
            let shown = measured(
                "geometry",
                object([("tabs", tabs), ("scrollable", given("scrollable")?)]),
            )?;
            one(rule("gives"), shown, object([("on", text("arrow"))]))?
        }
        "scrollIndicators" => {
            let flags = array();
            for fact in entries(read) {
                append(flags, value(fact))
            }
            models(object([("flags", flags)]), NONE)?
        }
        "expanderIndent" => models(
            object([
                ("indent", given("indent-for-depth")?),
                ("forIcon", given("indent-for-icon")?),
            ]),
            text("child"),
        )?,
        "layerSource" => models(
            object([
                ("rect", given("layer.sourceRect")?),
                (
                    "owner",
                    entries(read).next_back().unwrap_or(NONE).field("owner"),
                ),
            ]),
            NONE,
        )?,
        _ => sizes::apply(&name)?,
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn gtk_context() -> u32 {
    reply(dispatch())
}
