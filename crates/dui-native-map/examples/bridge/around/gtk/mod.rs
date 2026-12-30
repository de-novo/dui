//! Rules of GTK. The planners of places and measures ask for what they need.
use super::*;
mod columns;
mod desktop;
mod selectors;
mod sizes;
mod values;
const GTK_SIZES: [&str; 15] = [
    "characters",
    "lines",
    "lineFactor",
    "sameSize",
    "sharedCells",
    "contentSize",
    "fittingColumns",
    "givesWay",
    "panedChange",
    "clippedInParent",
    "measuredOverlay",
    "childRatio",
    "columnWidth",
    "cellWrap",
    "naturalWrap",
];
const GTK_PLACES: [&str; 6] = [
    "pointedBox",
    "partChosen",
    "tabArrows",
    "scrollIndicators",
    "expanderIndent",
    "layerSource",
];
const GTK_DESKTOP: [&str; 12] = [
    "cssRules",
    "partShown",
    "fontLevel",
    "shownPage",
    "layoutObject",
    "textResolution",
    "ownMenubar",
    "menuArrow",
    "shrinkingLabel",
    "alwaysSensitive",
    "treeIndent",
    "iconFile",
];
/// The rules by the module that names them.
pub(super) fn tables() -> Js {
    let table = |names: &[&str]| rules("gtk.rule", NONE, names);
    object([
        ("gtkSizeRules", table(&GTK_SIZES)),
        ("gtkPlaceRules", table(&GTK_PLACES)),
        ("gtkDesktopRules", table(&GTK_DESKTOP)),
    ])
}
fn measure(v: Js) -> Outcome {
    operation("readers.measurement", &[v])
}
fn coerce(v: Js) -> Js {
    numeric(as_number(v))
}
fn yes(v: Js) -> bool {
    equal(v, boolean(true))
}
fn put(v: Js, k: &str, x: Js) {
    set(v, text(k), x)
}
fn gives(rows: Js) -> Js {
    object([("gives", rows)])
}
fn one(c: Context, path: Js, value: Js, more: Js) -> Outcome {
    Ok(gives(list(&[c.write(path, value, more)?])))
}
fn dp() -> Js {
    object([("unit", text("dp"))])
}
fn on(part: Js) -> Js {
    spread(dp(), object([("on", part)]))
}
fn issue(reason: &str) -> Js {
    missing(text(reason))
}
fn no_list(name: Js, kind: &str) -> Js {
    issue(&format!("{} is not a list of {kind}", string_value(name)))
}
fn select(k: &str, input: Js) -> Outcome {
    operation("readers.place", &[object([("gtk", text(k))]), input])
}
fn measured(c: Context, k: &str, input: Js) -> Outcome {
    let request = spread(
        object([("op", c.rule("by")), ("rule", c.field("rule"))]),
        input,
    );
    loop {
        let answer = select(k, request)?;
        let need = answer.field("need");
        if !truth(need) {
            return Ok(answer);
        }
        let path = or(answer.field("path"), get(c.field("rule"), need));
        let value = pair(c.field("around"), path, answer.field("what"))?;
        set(request, need, or(value, builtins::nil()))
    }
}
fn models(c: Context, input: Js, target: Js) -> Outcome {
    let rows = array();
    for model in entries(measured(c, "geometry", input)?) {
        let more = fresh();
        if truth(target) {
            put(more, "on", target)
        }
        put(more, "model", model);
        append(rows, c.write(text("model"), NONE, more)?)
    }
    Ok(gives(rows))
}
fn value(fact: Js) -> Js {
    let v = fact.field("value");
    or(v.field("value"), v)
}
fn word(v: Js, prefix: Js) -> Outcome {
    select(
        "measure",
        object([
            ("op", text("word")),
            ("value", js_string(or(v, text("")))),
            ("prefix", prefix),
        ]),
    )
}
fn answer(name: &str, c: Context) -> Outcome {
    let read = c.field("read");
    Ok(match name {
        "pointedBox" => models(c, object([("rect", c.given("pointing-to")?)]), c.rule("on"))?,
        "partChosen" => {
            let last = entries(read).next_back().unwrap_or(NONE);
            let target = select(
                "appearance",
                object([
                    ("op", c.rule("by")),
                    ("rule", c.field("rule")),
                    ("value", js_string(value(last))),
                    ("path", at(read, 0).field("path")),
                ]),
            )?;
            one(c, c.rule("gives"), boolean(false), object([("on", target)]))?
        }
        "tabArrows" => {
            let tabs = c.around("tabs", "the widths of the tabs")?;
            let shown = measured(
                c,
                "geometry",
                object([("tabs", tabs), ("scrollable", c.given("scrollable")?)]),
            )?;
            one(c, c.rule("gives"), shown, object([("on", text("arrow"))]))?
        }
        "scrollIndicators" => {
            let flags = array();
            for fact in entries(read) {
                append(flags, value(fact))
            }
            models(c, object([("flags", flags)]), NONE)?
        }
        "expanderIndent" => models(
            c,
            object([
                ("indent", c.given("indent-for-depth")?),
                ("forIcon", c.given("indent-for-icon")?),
            ]),
            text("child"),
        )?,
        "layerSource" => models(
            c,
            object([
                ("rect", c.given("layer.sourceRect")?),
                (
                    "owner",
                    entries(read).next_back().unwrap_or(NONE).field("owner"),
                ),
            ]),
            NONE,
        )?,
        _ => sizes::apply(c, name)?,
    })
}

fn rule(name: &str, context: Js) -> Outcome {
    let result = answer(name, Context(context))?;
    if has(result, text("state")) || has(result, text("dpi")) {
        let held = list(&[context, result]);
        return Ok(object([("change", bind("gtk.change", held))]));
    }
    if result.yes("instead") {
        put(result, "instead", builtins::map(result.field("instead"))?)
    }
    Ok(result)
}
pub(super) fn apply(step: &str, held: Js, a: Js) -> Outcome {
    match step {
        "rule" => rule(&string_value(at(held, 0)), a),
        // The facts before any rule reads them.
        "values" => values::apply(a),
        "change" => desktop::change(Context(at(held, 0)), at(held, 1), a),
        _ => Err(builtins::failure("Error", "Unknown GTK rule")),
    }
}
