//! Style binding and ordered declaration writes. Host callbacks retain the
//! exact SDK object, source location, and the caller's selected siblings.
use super::*;
pub(super) mod arguments;
mod convert;
pub(super) mod groups;
fn type_of(v: Js) -> Js {
    builtins::kind(v)
}
/// The rows of the input registry, in its order.
pub(super) fn registry() -> Outcome {
    Ok(builtins::data("rules/input/native.v1.json")?.field("entries"))
}
pub(super) fn rule(input: Js) -> Outcome {
    entry(readers::names::defining(input)?)
}
fn entry(key: Js) -> Outcome {
    let rules = builtins::lasting("style rules", || {
        let rules = fresh();
        for row in entries(registry()?) {
            define(rules, row.field("input"), row)
        }
        Ok(rules)
    })?;
    Ok(if own(rules, key) {
        get(rules, key)
    } else {
        NONE
    })
}
fn input(fact: Js) -> Js {
    field_name(fact.field("platform"), "/", fact.field("path"))
}
pub(super) fn unresolved(from: Js, reason: Js) -> Js {
    object([
        ("kind", text("unresolved")),
        ("text", from.field("text")),
        ("reason", reason),
    ])
}
fn declare(action: &str, value: Js, shadow: bool) -> Outcome {
    let request = object([
        ("reader", readers::elements::declaration(action)),
        ("value", value),
    ]);
    if shadow {
        // An absent part of a shadow is `null` on the wire, not a missing key.
        let encode = builtins::bound("styles.shadowField", &[]);
        return pair(builtins::host("call"), request, encode);
    }
    builtins::wire(request)
}
/// Whether a reader of this family has the conversion of this name.
fn has_in(family: &str, kind: Js) -> Result<bool, Js> {
    let families = builtins::lasting("conversion kinds", || {
        let shapes = at(actions::tables()?, 1);
        let android = |names: &str| builtins::wire(object([("android", text(names))]));
        let families = [
            ("shapes", shapes),
            ("android", android("names")?),
            ("views", android("viewNames")?),
        ];
        let out = fresh();
        for (family, names) in families {
            let set = fresh();
            for name in entries(names) {
                define(set, name, boolean(true))
            }
            define(out, text(family), set)
        }
        Ok(out)
    })?;
    Ok(own(families.field(family), kind))
}
fn swapped(fact: Js) -> Js {
    boolean(fact.field("swapSides") == NONE || fact.yes("swapSides"))
}
pub(super) fn writes(input: Js) -> Outcome {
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
pub(super) fn apply(op: &str, a: Js, b: Js, c: Js) -> Outcome {
    match op {
        "inputWrites" => writes(a),
        "ruleFor" => rule(a),
        "prepareOptionalRecord" => arguments::optional(a),
        "unresolvedValue" => Ok(unresolved(a, b)),
        "shadowField" => Ok(
            if matches!(
                string_value(type_of(b)).as_str(),
                "undefined" | "function" | "symbol" | "bigint"
            ) {
                builtins::nil()
            } else {
                b
            },
        ),
        "convertNativeStyles" => groups::many(a, b, if c == NONE { array() } else { c }),
        "siblings" => Ok(groups::sibling(a, b, c)),
        _ => Err(actions::unknown(op)),
    }
}
