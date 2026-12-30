//! Bind display measurements and observed Android SDK resources to the
//! existing part and window planners. Keep live values out of JSON plans.
use super::*;
mod compose;
mod views;
mod windows;
const ANDROID_PARTS: [&str; 22] = [
    "themed",
    "ratioOfPicture",
    "clippedByLevel",
    "scaledByLevel",
    "statePadding",
    "opticalBounds",
    "iconSpace",
    "stateAnimator",
    "outline",
    "clippedChildren",
    "otherAnchor",
    "barParts",
    "selectorOrder",
    "fadingBars",
    "fastScroll",
    "fastScrollText",
    "fastScrollTrack",
    "plainRows",
    "foundLinks",
    "fontFile",
    "cursorBox",
    "languageLine",
];
const ANDROID_WINDOWS: [&str; 12] = [
    "barBackground",
    "barDivider",
    "leastWidth",
    "floating",
    "behindWindow",
    "windowInDisplay",
    "freeWindow",
    "launcherCells",
    "cutout",
    "betweenBars",
    "splitBar",
    "rightToLeft",
];
const COMPOSE: [&str; 10] = [
    "insets",
    "greatestInsets",
    "hairline",
    "tonalSurface",
    "wallpaper",
    "cells",
    "shiftOfAscent",
    "family",
    "outlineResult",
    "callbackResult",
];
/// What a rule gets: itself, the facts that it reads, and readers of the others.
#[derive(Clone, Copy)]
struct Context(Js);
impl Context {
    fn field(self, name: &str) -> Js {
        self.0.field(name)
    }
    fn rule(self, k: &str) -> Js {
        self.field("rule").field(k)
    }
    fn given(self, k: &str) -> Outcome {
        single(self.field("given"), text(k))
    }
    fn near(self, k: &str) -> Outcome {
        single(self.field("near"), text(k))
    }
    fn read(self, k: Js, what: &str) -> Outcome {
        pair(self.field("around"), k, text(what))
    }
    fn around(self, k: &str, what: &str) -> Outcome {
        self.read(self.rule(k), what)
    }
    /// The last fact that the rule reads.
    fn last(self) -> Js {
        entries(self.field("read")).next_back().unwrap_or(NONE)
    }
}
fn is_negative_zero(v: Js) -> bool {
    let number = as_number(v);
    is_number(v) && number == 0. && number.is_sign_negative()
}
fn measure(v: Js) -> Outcome {
    operation("readers.measurement", &[v])
}
fn select(op: Js, input: Js) -> Outcome {
    operation("readers.selection", &[object([("part", op)]), input])
}
fn plan(op: &str, input: Js) -> Outcome {
    select(object([("write", text(op))]), input)
}
fn put(v: Js, k: &str, x: Js) {
    set(v, text(k), x)
}
fn yes(v: Js) -> bool {
    equal(v, boolean(true))
}
fn no(v: Js) -> bool {
    equal(v, boolean(false))
}
fn original(c: Context, kind: &str, source: Js, face: Js, observed: Js) -> Outcome {
    Ok(match kind {
        "barDivider" => c.last(),
        "behindWindow" => wrap(c.around("wallpaper", "the picture of the wallpaper")?),
        "rightToLeft" => wrap(c.around("direction", "the direction of the user's language")?),
        "stateAnimator" => get(observed, source),
        "plainRows" => observed,
        "foundLinks" => wrap(c.around("color", "the color of links")?),
        "fontFile" => wrap(c.read(
            field_name(c.rule("name"), "@", face),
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
fn writes(c: Context, kind: &str, input: Js, observed: Js) -> Outcome {
    let mut reply = plan(kind, input)?;
    if reply.yes("needDark") {
        let dark = channels(c.around("dark", "the dark neutral color of the system")?)?;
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
            let entry = original(c, kind, source, row.field("face"), observed)?;
            value = member(entry, "value")?;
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
            triple(c.field("like"), row.field("path"), value, more)?,
        );
    }
    let result = object([("gives", gives)]);
    if reply.field("drop").yes("length") {
        put(result, "drop", reply.field("drop"))
    }
    Ok(result)
}
fn write(c: Context, kind: &str, input: Js) -> Outcome {
    writes(c, kind, input, NONE)
}
fn change(change: Js, fact: Js) -> Outcome {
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

fn rule(name: Js, context: Js) -> Outcome {
    let result = views::apply(Context(context), &string_value(name))?;
    if result.yes("error") {
        return Err(missing(result.field("error")));
    }
    let drops = result.yes("drop");
    if !drops && !has(result, text("theme")) {
        return Ok(result);
    }
    let change = bind("android.change", result);
    Ok(if drops {
        object([("gives", result.field("gives")), ("change", change)])
    } else {
        object([("change", change)])
    })
}
/// The groups of rules, and the values of Compose that something around the element chooses.
pub(super) fn tables() -> Js {
    let table = |operation: &str, names: &[&str]| rules(operation, NONE, names);
    object([
        ("androidPartRules", table("android.rule", &ANDROID_PARTS)),
        (
            "androidWindowRules",
            table("android.rule", &ANDROID_WINDOWS),
        ),
        ("composeChoices", table("android.compose", &COMPOSE)),
    ])
}
pub(super) fn apply(name: &str, held: Js, a: Js) -> Outcome {
    match name {
        "rule" => rule(at(held, 0), a),
        "change" => change(held, a),
        "compose" => compose::resolve(Context(a), &string_value(at(held, 0))),
        _ => Err(builtins::failure("Error", "Unknown rule of Android")),
    }
}
