//! Prepare direction decisions and bind their changes to the exact source objects.
use super::*;
fn plan(k: &str, v: Js) -> Js {
    apply_pair(port("plan"), text(k), v)
}
fn direction(kind: &str, own: Js, input: Js) -> Js {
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
fn sides(value: Js, physical: Js, own: Js) -> Js {
    if !node(value) {
        return value;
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
    );
    if result.yes("problem") {
        return strict_get(NONE, result.field("problem"));
    }
    let out = fresh();
    if !result.yes("alignment") {
        for i in 0..length(names) {
            define(out, at(result.field("keys"), i), get(value, at(names, i)))
        }
        return out;
    }
    let start = value.field("start");
    if !truth(physical) {
        return spread(value, object([("start", negative(start))]));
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
    out
}
fn order(own: Js, outside: Js) -> Js {
    let facts = field("facts");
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
            ("rule", field("rule")),
            ("facts", data),
        ]),
    );
    if !truth(result) {
        return fresh();
    }
    if result.yes("problem") {
        return object([("error", result.field("problem"))]);
    }
    let edits = array();
    for item in entries(result.field("changes")) {
        let fact = get(facts, item.field("at"));
        let value = fallback(item.field("value"), fact.field("value"));
        append(edits, list(&[fact, spread(fact, wrap(value))]))
    }
    let out = object([("edit", edits)]);
    if result.yes("reverse") {
        set(
            out,
            text("gives"),
            list(&[spread(
                first(),
                object([("path", rule("gives")), ("value", text("reversed"))]),
            )]),
        )
    }
    out
}
fn picture(outside: Js) -> Js {
    let turning = entries(field("facts"))
        .rfind(|v| string_value(v.field("path")).ends_with(".matchTextDirection"))
        .unwrap_or(NONE);
    let result = direction(
        "ownPicture",
        transient("textDirection"),
        object([
            ("outside", outside),
            (
                "turning",
                boolean(equal(turning.field("value"), boolean(true))),
            ),
        ]),
    );
    if !truth(result) {
        return fresh();
    }
    let rows = array();
    for key in result.fields() {
        append(rows, like(get(rule("gives"), key), get(result, key)))
    }
    let out = object([("edit", turning)]);
    if length(rows) > 0 {
        set(out, text("gives"), rows)
    }
    out
}
pub(super) fn apply(k: &str) -> Js {
    let change = || object([("edit", boolean(true))]);
    if k == "scrollbarSide" {
        return emit(direction(
            k,
            apply_one(field("given"), last_name(first().field("path"))),
            fresh(),
        ));
    }
    if k == "ownOffset" {
        return if truth(direction(k, transient("textDirection"), fresh())) {
            change()
        } else {
            fresh()
        };
    }
    if k == "ownSides" && truth(rule("physical")) {
        return change();
    }
    let own = if matches!(k, "ownOrder" | "ownSides") {
        transient("textDirection")
    } else {
        NONE
    };
    if !first().is("direction", "ltr") && !first().is("direction", "rtl") {
        return issue(
            "It depends on the text direction around the element, and the facts do not include it",
        );
    }
    let outside = first().field("direction");
    let input = object([("outside", outside)]);
    match k {
        "ownSides" => {
            if truth(direction(k, own, input)) {
                change()
            } else {
                fresh()
            }
        }
        "ownOrder" => order(own, outside),
        "ownColumns" => {
            let own = transient("textDirection");
            if !truth(direction(k, own, input)) {
                return fresh();
            }
            let a = spread(first(), object([("path", rule("gives")), ("value", own)]));
            let b = spread(
                first(),
                object([
                    ("path", rule("gives")),
                    ("value", outside),
                    ("on", text("cell")),
                ]),
            );
            object([("gives", list(&[a, b]))])
        }
        "ownPicture" => picture(outside),
        _ => NONE,
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn visual_edit() -> u32 {
    let (edit, fact) = (Js(4), Js(5));
    let value = fact.field("value");
    let updated = match string_value(Js(1)).as_str() {
        "ownSides" => {
            let physical = rule("physical");
            let own = if truth(physical) {
                transient("textDirection")
            } else {
                physical
            };
            sides(value, physical, own)
        }
        "ownOrder" => {
            return entries(edit)
                .rfind(|row| equal(at(*row, 0), fact))
                .map_or(fact, |row| at(row, 1))
                .0;
        }
        "ownPicture" if equal(edit, fact) => boolean(false),
        "ownOffset" if node(value) && has(value, text("dx")) => {
            spread(value, object([("dx", negative(value.field("dx")))]))
        }
        _ => return fact.0,
    };
    spread(fact, wrap(updated)).0
}
