//! Resolve offline style facts per element, keeping original references
//! through group callbacks, ordered overrides and part selection.
use super::*;
mod filters;
mod order;
fn name(f: Js) -> Js {
    field_name(f.field("platform"), "/", f.field("path"))
}
fn names(facts: Js) -> Outcome {
    mapped(facts, |_, f| Ok(name(f)))
}
fn resolve(op: &str, items: Js) -> Outcome {
    actions::resolved(text(op), items)
}
fn refused(message: &str) -> Outcome {
    Err(builtins::failure("Error", message))
}
fn sdk(op: &str, a: Js, b: Js) -> Outcome {
    constructors::apply(op, a, b)
}
fn place(facts: Js, around: Js) -> Outcome {
    if !is_array(facts) {
        return refused("Expected an array of native style facts");
    }
    for fact in entries(facts) {
        let platform = fact.field("platform");
        let path = fact.field("path");
        let from = fact.field("from");
        let at = from.field("location");
        if !is_string(platform)
            || !truth(platform)
            || string_value(platform).contains('/')
            || !is_string(path)
            || !truth(path)
            || !truth(single(wanted("source")?, from)?)
            || as_number(at.field("end")) < as_number(at.field("start"))
            || ["on", "state"].iter().any(|k| {
                let v = fact.field(k);
                v != NONE && (!is_string(v) || !truth(v))
            })
        {
            return refused("Invalid native source fact");
        }
    }
    let checked = mapped(facts, |_, f| {
        styles::arguments::optional(sdk("checked", f, NONE)?)
    })?;
    pair(
        wanted("withSurroundings")?,
        geometry::apply("alignmentDimensions", checked, NONE, NONE)?,
        around,
    )
}
fn declared(facts: Js) -> Outcome {
    let input = mapped(facts, |_, f| {
        sdk("defaults", f, styles::rule(name(f))?.field("declared"))
    })?;
    sdk("resolve", input, NONE)
}
fn prepare(fact: Js, facts: Js) -> Outcome {
    let key = name(fact);
    let rule = styles::rule(key)?;
    let mut next = sdk("fit", fact, readers::names::arguments(key)?)?;
    let inherit = rule.field("inherit");
    if truth(inherit) {
        let member = inherit.field("member");
        let sources = mapped(facts, |_, v| {
            Ok(object([
                ("input", readers::names::defining(name(v))?),
                ("member", boolean(!absent(get(v.field("value"), member)))),
            ]))
        })?;
        let source = resolve("inherit", write(inherit, "sources", sources))?;
        if truth(source) {
            let value = get(
                get(facts, source.field("at")).field("value"),
                source.field("key"),
            );
            if truth(value) {
                next = write(
                    next,
                    "value",
                    spread(next.field("value"), keyed(inherit.field("field"), value)),
                )
            }
        }
    }
    let problem = sdk("problem", next, NONE)?;
    Ok(if truth(problem) {
        write(next, "problem", problem)
    } else {
        next
    })
}
fn target(all: Js, row: Js, join: Js, unordered: Js) -> Outcome {
    let select = |v: Js| mapped(v, |_, index| Ok(get(all, index)));
    let raw = select(row.field("facts"))?;
    let outer = select(row.field("outer"))?;
    let ready = mapped(select(row.field("ready"))?, |_, r| {
        Ok(object([(
            "style",
            write(r.field("model"), "from", r.field("from")),
        )]))
    })?;
    let mut facts = mapped(raw, |_, f| prepare(f, raw))?;
    let styles = styles::groups::many(facts, join, outer)?;
    let mut results = order::overrides(styles, unordered)?;
    if !truth(unordered) {
        let arranged = pair(wanted("arrangeModifiers")?, results, facts)?;
        results = arranged.field("results");
        facts = arranged.field("facts")
    }
    results = order::sizing(results, facts)?;
    if !truth(unordered) {
        results = single(wanted("composeModifiers")?, results)?
    }
    results = order::order(results, facts, truth(unordered))?;
    let out = fresh();
    for key in entries(keys(row)) {
        if !matches!(string_value(key).as_str(), "facts" | "outer" | "ready") {
            define(out, key, get(row, key))
        }
    }
    set(out, text("style"), array());
    set(out, text("unresolvedStyle"), array());
    for result in entries(ready).chain(entries(results)) {
        for key in ["style", "unresolvedStyle"] {
            let value = result.field(key);
            if truth(value) {
                pair(wanted("validate")?, text(key), value)?;
                append(out.field(key), value)
            }
        }
    }
    Ok(out)
}
fn placed(all: Js, join: Js, options: Js) -> Outcome {
    let rows = mapped(all, |_, f| {
        Ok(object([
            ("input", name(f)),
            ("on", f.field("on")),
            ("state", f.field("state")),
            ("styled", boolean(f.yes("styled"))),
            ("model", boolean(f.yes("model"))),
        ]))
    })?;
    let unordered = options.field("unordered");
    let result = mapped(resolve("targets", rows)?, |_, row| {
        target(
            all,
            row,
            join,
            if unordered == NONE {
                boolean(false)
            } else {
                unordered
            },
        )
    })?;
    let out = at(result, 0);
    if length(result) > 1 {
        set(out, text("parts"), slice(result, 1., f64::INFINITY))
    }
    filters::fold(out)
}
pub(super) fn apply(op: &str, a: Js) -> Outcome {
    match op {
        "declared" => declared(a),
        "selection" => filters::fold(a),
        _ => Err(actions::unknown(op)),
    }
}
/// Convert the facts of each element.
pub(super) fn elements(elements: Js, join: Js, options: Js) -> Outcome {
    let input = mapped(elements, |_, row| place(row, options.field("around")))?;
    let rows = readers::wire::elements(
        input,
        options.field("values"),
        builtins::bound("convert.declared", &[]),
    )?;
    mapped(rows, |_, row| placed(row, join, options))
}
pub(super) fn element(facts: Js, join: Js, options: Js) -> Outcome {
    Ok(at(elements(list(&[facts]), join, options)?, 0))
}
