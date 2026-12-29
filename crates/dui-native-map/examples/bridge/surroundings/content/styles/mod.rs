//! Style binding and ordered declaration writes. Host callbacks retain the
//! exact SDK object, source location, and the caller's selected siblings.
use super::*;
mod arguments;
mod convert;
mod groups;
fn type_of(v: Js) -> Js {
    apply_one(port("kind"), v)
}
fn rule(input: Js) -> Outcome {
    let key = single(port("definingInput"), input)?;
    Ok(entry(key))
}
fn entry(key: Js) -> Js {
    let cache = port("cache");
    let mut registry = cache.field("rules");
    if registry == NONE {
        registry = fresh();
        for row in entries(port("registry")) {
            define(registry, row.field("input"), row)
        }
        set(cache, text("rules"), registry)
    }
    if own(registry, key) {
        get(registry, key)
    } else {
        NONE
    }
}
fn input(fact: Js) -> Js {
    field_name(fact.field("platform"), "/", fact.field("path"))
}
fn unresolved(from: Js, reason: Js) -> Js {
    object([
        ("kind", text("unresolved")),
        ("text", from.field("text")),
        ("reason", reason),
    ])
}
fn declare(action: &str, value: Js, shadow: bool) -> Outcome {
    triple(port("declaration"), text(action), value, boolean(shadow))
}
fn has_in(name: &str, key: Js) -> Result<bool, Js> {
    Ok(truth(pair(port("has"), port(name), key)?))
}
fn swapped(fact: Js) -> Js {
    boolean(fact.field("swapSides") == NONE || fact.yes("swapSides"))
}
fn writes(input: Js) -> Outcome {
    if equal(input, NONE) {
        return Ok(array());
    }
    let rows = declare("properties", input, false)?;
    mapped(rows, |_, row| {
        let precedence = if row.yes("gap") {
            numeric(f64::INFINITY)
        } else if row.yes("default") {
            numeric(f64::NEG_INFINITY)
        } else {
            row.field("precedence")
        };
        let out = object([
            ("property", row.field("property")),
            ("precedence", precedence),
        ]);
        if own(row, text("constant")) {
            set(out, text("constant"), row.field("constant"))
        }
        Ok(out)
    })
}
fn dispatch() -> Outcome {
    let (a, b, c) = (Js(2), Js(3), Js(4));
    match string_value(Js(1)).as_str() {
        "inputWrites" => writes(a),
        "ruleFor" => rule(a),
        "prepareOptionalRecord" => arguments::optional(a),
        "unresolvedValue" => Ok(unresolved(a, b)),
        "shadowField" => Ok(
            if matches!(
                string_value(type_of(a)).as_str(),
                "undefined" | "function" | "symbol" | "bigint"
            ) {
                port("none")
            } else {
                a
            },
        ),
        "convertNativeStyle" => convert::one(a, b),
        "convertNativeStyles" => groups::many(a, b, c),
        "siblings" => Ok(groups::sibling(a, b, c)),
        _ => Ok(NONE),
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn style_records() -> u32 {
    reply(dispatch())
}
