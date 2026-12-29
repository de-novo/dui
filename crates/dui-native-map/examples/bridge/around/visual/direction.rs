//! Prepare direction decisions and bind their changes to the exact source objects.
use super::*;
fn plan(k: &str, v: Js) -> Outcome {
    operation("plans.control", &[text(k), v])
}
fn direction(kind: &str, own: Js, input: Js) -> Outcome {
    plan(
        "direction",
        spread(object([("kind", text(kind)), ("own", own)]), input),
    )
}
fn negative(v: Js) -> Js {
    if node(v) {
        spread(v, wrap(numeric(-as_number(v.field("value")))))
    } else {
        numeric(-as_number(v))
    }
}
fn sides(value: Js, physical: Js, own: Js) -> Outcome {
    if !node(value) {
        return Ok(value);
    }
    let names = keys(value);
    let alignment = has(value, text("y")) && has(value, text("start"));
    let result = plan(
        "sides",
        object([
            ("keys", names),
            ("physical", physical),
            ("own", own),
            ("alignment", boolean(alignment)),
        ]),
    )?;
    if result.yes("problem") {
        member(NONE, &string_value(result.field("problem")))?;
    }
    let out = fresh();
    if !result.yes("alignment") {
        for i in 0..length(names) {
            define(out, at(result.field("keys"), i), get(value, at(names, i)))
        }
        return Ok(out);
    }
    let start = value.field("start");
    if !truth(physical) {
        return Ok(spread(value, object([("start", negative(start))])));
    }
    for key in entries(names) {
        if !equal(key, text("start")) {
            define(out, key, get(value, key))
        }
    }
    set(
        out,
        text("x"),
        if result.yes("negative") {
            negative(start)
        } else {
            start
        },
    );
    Ok(out)
}
fn order(c: Context, own: Js, outside: Js) -> Outcome {
    let facts = c.field("facts");
    let axis = entries(facts)
        .rfind(|f| string_value(f.field("path")).ends_with(".direction"))
        .unwrap_or(NONE)
        .field("value");
    let data = array();
    for fact in entries(facts) {
        let value = fact.field("value");
        append(
            data,
            object([
                ("path", fact.field("path")),
                ("value", if is_string(value) { value } else { NONE }),
            ]),
        )
    }
    let result = direction(
        "ownOrder",
        own,
        object([
            ("outside", outside),
            ("axis", axis),
            ("rule", c.field("rule")),
            ("facts", data),
        ]),
    )?;
    if !truth(result) {
        return Ok(fresh());
    }
    if result.yes("problem") {
        return Err(missing(result.field("problem")));
    }
    let edits = array();
    for item in entries(result.field("changes")) {
        let fact = get(facts, item.field("at"));
        let value = or(item.field("value"), fact.field("value"));
        append(edits, list(&[fact, spread(fact, wrap(value))]))
    }
    let out = object([("edit", edits)]);
    if result.yes("reverse") {
        set(
            out,
            text("gives"),
            list(&[spread(
                c.first(),
                object([("path", c.rule("gives")), ("value", text("reversed"))]),
            )]),
        )
    }
    Ok(out)
}
fn picture(c: Context, outside: Js) -> Outcome {
    let turning = entries(c.field("facts"))
        .rfind(|v| string_value(v.field("path")).ends_with(".matchTextDirection"))
        .unwrap_or(NONE);
    let result = direction(
        "ownPicture",
        c.given("textDirection")?,
        object([
            ("outside", outside),
            (
                "turning",
                boolean(equal(turning.field("value"), boolean(true))),
            ),
        ]),
    )?;
    if !truth(result) {
        return Ok(fresh());
    }
    let rows = array();
    for key in result.fields() {
        append(rows, c.like(get(c.rule("gives"), key), get(result, key))?)
    }
    let out = object([("edit", turning)]);
    if length(rows) > 0 {
        set(out, text("gives"), rows)
    }
    Ok(out)
}
pub(super) fn apply(k: &str, c: Context) -> Outcome {
    let change = || Ok(object([("edit", boolean(true))]));
    if k == "scrollbarSide" {
        return emit(
            c,
            direction(
                k,
                single(c.field("given"), last_name(c.first().field("path")))?,
                fresh(),
            )?,
        );
    }
    if k == "ownOffset" {
        return if truth(direction(k, c.given("textDirection")?, fresh())?) {
            change()
        } else {
            Ok(fresh())
        };
    }
    if k == "ownSides" && truth(c.rule("physical")) {
        return change();
    }
    let own = if matches!(k, "ownOrder" | "ownSides") {
        c.given("textDirection")?
    } else {
        NONE
    };
    if !c.first().is("direction", "ltr") && !c.first().is("direction", "rtl") {
        return issue(
            "It depends on the text direction around the element, and the facts do not include it",
        );
    }
    let outside = c.first().field("direction");
    let input = object([("outside", outside)]);
    match k {
        "ownSides" => {
            if truth(direction(k, own, input)?) {
                change()
            } else {
                Ok(fresh())
            }
        }
        "ownOrder" => order(c, own, outside),
        "ownColumns" => {
            let own = c.given("textDirection")?;
            if !truth(direction(k, own, input)?) {
                return Ok(fresh());
            }
            let a = spread(
                c.first(),
                object([("path", c.rule("gives")), ("value", own)]),
            );
            let b = spread(
                c.first(),
                object([
                    ("path", c.rule("gives")),
                    ("value", outside),
                    ("on", text("cell")),
                ]),
            );
            Ok(object([("gives", list(&[a, b]))]))
        }
        "ownPicture" => picture(c, outside),
        _ => Ok(NONE),
    }
}
/// What the change of such a rule makes of one fact.
pub(super) fn edited(name: &str, c: Context, edit: Js, fact: Js) -> Outcome {
    let value = fact.field("value");
    let updated = match name {
        "ownSides" => {
            let physical = c.rule("physical");
            let own = if truth(physical) {
                c.given("textDirection")?
            } else {
                physical
            };
            sides(value, physical, own)?
        }
        "ownOrder" => {
            return Ok(entries(edit)
                .rfind(|row| equal(at(*row, 0), fact))
                .map_or(fact, |row| at(row, 1)));
        }
        "ownPicture" if equal(edit, fact) => boolean(false),
        "ownOffset" if node(value) && has(value, text("dx")) => {
            spread(value, object([("dx", negative(value.field("dx")))]))
        }
        _ => return Ok(fact),
    };
    Ok(spread(fact, wrap(updated)))
}
