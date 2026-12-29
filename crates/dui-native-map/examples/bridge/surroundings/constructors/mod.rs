//! Project live SDK arguments onto constructor requests and reattach selected
//! source objects by index. Never cache the reference table across calls.
use super::*;
mod fonts;
mod resolver;
use content::readers::wire::{problem as issue, typed};
/// Ask the constructor tables with a request that holds no live object.
pub(super) fn request(name: &str, value: Js) -> Outcome {
    builtins::answer(object([("constructor", text(name)), ("value", value)]))
}
/// The SDK type of a live object.
fn tag(v: Js) -> Outcome {
    single(builtins::host("typeOf"), v)
}
/// Why a live value could not be read.
fn marked(v: Js) -> Outcome {
    single(builtins::host("problemOf"), v)
}
fn absent(v: Js) -> bool {
    v == NONE || null(v)
}
fn record(v: Js) -> bool {
    is_object(v) && !is_array(v)
}
fn bind(entry: Js, given: Js) -> Outcome {
    let names = entry.field("args");
    let defaults = entry.field("given");
    let points = builtins::required(entry.field("options"), "points")?;
    if !truth(names) && !truth(defaults) && !truth(points) {
        return Ok(spread(fresh(), given));
    }
    let fields = keys(given);
    let scalars = array();
    for key in entries(fields) {
        let arg = get(given, key);
        if absent(arg) {
            return builtins::required(arg, "unit");
        }
        if arg.field("unit") == NONE && finite(arg.field("value")) {
            append(scalars, key)
        }
    }
    let plan = request(
        "bind",
        object([
            ("given", fields),
            ("names", names),
            ("defaults", defaults),
            ("points", points),
            ("scalars", scalars),
        ]),
    )?;
    let out = fresh();
    for k in plan.fields() {
        let field = get(plan, k);
        let mut item = field.field("item");
        if absent(item) {
            item = get(given, field.field("source"))
        }
        if field.yes("points") {
            item = object([("value", item.field("value")), ("unit", text("dp"))])
        }
        define(out, k, item)
    }
    Ok(out)
}
fn defaults(fact: Js, declared: Js) -> Outcome {
    if !truth(declared) || fact.field("unit") != NONE {
        return Ok(fact);
    }
    let v = fact.field("value");
    if !absent(v) && (!record(v) || tag(v)? != NONE || v.field("api") != NONE) {
        return Ok(fact);
    }
    let existing = if absent(v) { array() } else { keys(v) };
    let names = request(
        "defaults",
        object([("declared", keys(declared)), ("given", existing)]),
    )?;
    if !truth(names) {
        return Ok(fact);
    }
    let defaults = fresh();
    for k in entries(names) {
        define(defaults, k, get(declared, k))
    }
    Ok(spread(
        fact,
        wrap(spread(
            v,
            single(builtins::global("structuredClone"), defaults)?,
        )),
    ))
}
// Use an explicit stack. A shared wrapper in two sibling fields gets two
// observation IDs, while an ancestor reference cannot be expanded again.
fn observe(input: Js, refs: Js) -> Outcome {
    enum Work {
        Visit(Js, Js, Js),
        Leave,
    }
    let root = fresh();
    let mut work = vec![Work::Visit(input, root, text("root"))];
    let mut ancestors = Vec::new();
    while let Some(visit) = work.pop() {
        let Work::Visit(arg, parent, key) = visit else {
            ancestors.pop();
            continue;
        };
        let v = arg.field("value");
        let id = length(refs);
        append(refs, arg);
        let kind = tag(v)?;
        let problem = truth(marked(v)?);
        let node = object([
            ("id", numeric(f64::from(id))),
            ("kind", kind),
            ("problem", boolean(problem)),
            ("record", boolean(record(v))),
        ]);
        define(parent, key, node);
        if is_array(v) && length(v) == 4 && entries(v).all(finite) {
            set(node, text("channels"), v)
        }
        if !record(v) || problem {
            continue;
        }
        let fields = v.fields().map(|k| (k, get(v, k))).collect::<Vec<_>>();
        let structured = fields
            .iter()
            .all(|(_, v)| record(*v) && own(*v, text("value")));
        set(node, text("structure"), boolean(structured));
        if id != 0 && !structured && !equal(kind, text("font")) {
            continue;
        }
        if ancestors.iter().any(|a| equal(*a, v)) {
            return Err(builtins::cycle());
        }
        ancestors.push(v);
        let members = fresh();
        set(node, text("members"), members);
        work.push(Work::Leave);
        for (k, item) in fields.into_iter().rev() {
            work.push(Work::Visit(item, members, k))
        }
    }
    Ok(root.field("root"))
}
fn fit(fact: Js, known: Js) -> Outcome {
    let v = fact.field("value");
    if !truth(known) || truth(marked(v)?) {
        return Ok(fact);
    }
    let refs = array();
    let unit = fact.field("unit");
    let root = if unit == NONE {
        observe(wrap(v), refs)?
    } else {
        NONE
    };
    let names = array();
    let path = fact.field("path");
    let short = if absent(path) {
        NONE
    } else {
        builtins::checked_method(path, "endsWith", &[text("(_:)")], "fact.path?")?
    };
    let plan = request(
        "fit",
        object([
            ("known", builtins::push(names, known).map(|_| names)?),
            ("unit", boolean(unit != NONE)),
            ("short", short),
            ("root", root),
        ]),
    )?;
    if !truth(plan) {
        return Ok(fact);
    }
    if plan.yes("length") {
        let length = object([("value", v), ("unit", unit)]);
        return Ok(spread(
            fact,
            object([("value", object([("length", length)])), ("unit", NONE)]),
        ));
    }
    let fields = plan.field("fields");
    let mut value = fresh();
    for k in fields.fields() {
        define(value, k, get(refs, get(fields, k)))
    }
    let system = fact.field("environment").field("system");
    if truth(system) && plan.yes("metrics") {
        let reader = object([("op", text("fontGap")), ("action", text("systemMetrics"))]);
        let given = list(&[fact.field("platform"), system, value, plan.field("style")]);
        let metrics = builtins::answer(object([("reader", reader), ("value", given)]))?;
        if truth(metrics) {
            value = spread(value, metrics)
        }
    }
    Ok(spread(fact, wrap(value)))
}
/// Read the live SDK values of facts. `a` is a fact, a list of them or a value.
pub(super) fn apply(op: &str, a: Js, b: Js) -> Outcome {
    match op {
        "defaults" => defaults(a, b),
        "fit" => fit(a, b),
        _ => resolver::apply(op, a, b),
    }
}
