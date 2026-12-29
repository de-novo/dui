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
    pair(port("resolve"), text(op), items)
}
fn unresolved(issue: Js, reason: Js) -> Outcome {
    pair(port("unresolvedValue"), issue, reason)
}
fn place(facts: Js, around: Js) -> Outcome {
    if !is_array(facts) {
        return single(
            port("fail"),
            text("Expected an array of native style facts"),
        );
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
            || !truth(single(port("source"), from)?)
            || as_number(at.field("end")) < as_number(at.field("start"))
            || ["on", "state"].iter().any(|k| {
                let v = fact.field(k);
                v != NONE && (!is_string(v) || !truth(v))
            })
        {
            return single(port("fail"), text("Invalid native source fact"));
        }
    }
    let checked = mapped(facts, |_, f| {
        single(
            port("prepareOptionalRecord"),
            single(port("checkedSdkFact"), f)?,
        )
    })?;
    pair(
        port("withSurroundings"),
        single(port("alignmentDimensions"), checked)?,
        around,
    )
}
fn declared(facts: Js) -> Outcome {
    let input = mapped(facts, |_, f| {
        pair(
            port("withDeclared"),
            f,
            single(port("ruleFor"), name(f))?.field("declared"),
        )
    })?;
    single(port("resolveValues"), input)
}
fn prepare(fact: Js, facts: Js) -> Outcome {
    let key = name(fact);
    let rule = single(port("ruleFor"), key)?;
    let mut next = pair(
        port("fitArguments"),
        fact,
        single(port("argumentNames"), key)?,
    )?;
    let inherit = rule.field("inherit");
    if truth(inherit) {
        let member = inherit.field("member");
        let sources = mapped(facts, |_, v| {
            Ok(object([
                ("input", single(port("definingInput"), name(v))?),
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
    let problem = single(port("factProblem"), next)?;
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
    let styles = triple(port("convertNativeStyles"), facts, join, outer)?;
    let mut results = order::overrides(styles, unordered)?;
    if !truth(unordered) {
        let arranged = pair(port("arrangeModifiers"), results, facts)?;
        results = arranged.field("results");
        facts = arranged.field("facts")
    }
    results = order::sizing(results, facts)?;
    if !truth(unordered) {
        results = single(port("composeModifiers"), results)?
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
                pair(port("validate"), text(key), value)?;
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
fn dispatch() -> Outcome {
    let (action, a, b, options) = (Js(1), Js(2), Js(3), Js(4));
    if equal(action, text("cli")) {
        let tree = if is_array(a) {
            object([("node", single(port("convertElement"), a)?)])
        } else {
            pair(port("controlScreen"), a, port("convertElement"))?
        };
        return Ok(if truth(b) { tree } else { tree.field("node") });
    }
    if equal(action, text("declared")) {
        return declared(a);
    }
    if equal(action, text("selection")) {
        return filters::fold(a);
    }
    let single_element = equal(action, text("one"));
    let elements = if single_element { list(&[a]) } else { a };
    let input = mapped(elements, |_, row| place(row, options.field("around")))?;
    let rows = triple(
        port("readElements"),
        input,
        options.field("values"),
        port("declared"),
    )?;
    let result = mapped(rows, |_, row| placed(row, b, options))?;
    Ok(if single_element {
        at(result, 0)
    } else {
        result
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn offline_styles() -> u32 {
    reply(dispatch())
}
