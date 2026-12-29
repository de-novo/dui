//! Compare serialized declarations, then recover original references using
//! planner positions. Non-finite ranks carry explicit flags across JSON.
use super::*;
fn rank(row: Js) -> Js {
    let n = row.field("precedence");
    object([
        ("low", boolean(equal(n, numeric(f64::NEG_INFINITY)))),
        ("high", boolean(equal(n, numeric(f64::INFINITY)))),
        ("rank", n),
    ])
}
pub(super) fn blocked(result: Js) -> Outcome {
    let writes = single(port("inputWrites"), result.field("input"))?;
    let selected = result.field("properties");
    if !truth(selected) {
        return Ok(writes);
    }
    let out = array();
    for w in entries(writes) {
        if includes(selected, w.field("property")) {
            append(out, w)
        }
    }
    Ok(out)
}
fn observed(i: u32, row: Js) -> Outcome {
    let item = object([
        ("at", numeric(f64::from(i))),
        ("input", row.field("input")),
        ("index", row.field("index")),
        ("fallback", row.field("default")),
        ("placeholder", row.field("placeholder")),
    ]);
    assign(item, rank(row));
    let style = row.field("style");
    if truth(style) {
        let value = style.field("value");
        set(item, text("property"), style.field("property"));
        set(item, text("keyword"), boolean(value.is("kind", "keyword")));
        set(item, text("value"), single(port("serialize"), value)?)
    } else {
        let rows = mapped(blocked(row)?, |_, w| {
            Ok(spread(
                object([
                    ("property", w.field("property")),
                    ("constant", single(port("serialize"), w.field("constant"))?),
                ]),
                rank(w),
            ))
        })?;
        let issue = row.field("unresolvedStyle");
        let replacement = if truth(issue) {
            single(port("serialize"), unresolved(issue, issue.field("reason"))?)?
        } else {
            issue
        };
        set(item, text("blocked"), rows);
        set(item, text("replacement"), replacement)
    }
    Ok(item)
}
fn selected(results: Js, plan: Js, indexed: bool) -> Outcome {
    mapped(plan, |_, step| {
        let row = get(results, step.field("at"));
        let index = row.field("index");
        let reason = step.field("reason");
        if truth(reason) {
            let out = object([(
                "unresolvedStyle",
                write(row.field("style").field("from"), "reason", reason),
            )]);
            if indexed {
                set(out, text("index"), index)
            }
            return Ok(out);
        }
        let stale = step.field("stale");
        if !truth(stale) {
            return Ok(row);
        }
        let issue = row.field("unresolvedStyle");
        let from = object([
            ("syntax", issue.field("syntax")),
            ("text", issue.field("text")),
            ("location", issue.field("location")),
        ]);
        let style = object([
            ("property", stale),
            ("value", unresolved(issue, issue.field("reason"))?),
            ("from", from),
        ]);
        Ok(object([
            ("style", style),
            ("index", index),
            ("input", row.field("input")),
        ]))
    })
}
fn items(results: Js, assignments: bool) -> Outcome {
    mapped(results, |i, r| {
        let out = object([
            ("at", numeric(f64::from(i))),
            ("input", r.field("input")),
            ("index", r.field("index")),
            ("property", r.field("style").field("property")),
        ]);
        if assignments {
            set(out, text("unresolved"), boolean(r.yes("unresolvedStyle")))
        }
        Ok(out)
    })
}
pub(super) fn overrides(results: Js, unordered: Js) -> Outcome {
    if length(results) < 2 {
        return Ok(results);
    }
    selected(
        results,
        resolve(
            "overrides",
            object([("items", items(results, false)?), ("unordered", unordered)]),
        )?,
        true,
    )
}
pub(super) fn order(mut results: Js, facts: Js, unordered: bool) -> Outcome {
    if !unordered {
        if length(facts) > 1 {
            let plan = resolve(
                "assignments",
                object([("items", items(results, true)?), ("facts", names(facts)?)]),
            )?;
            results = selected(results, plan, true)?
        }
        results = filters::compose(results, facts)?
    }
    let plan = resolve(
        if unordered { "precedence" } else { "ordered" },
        mapped(results, observed)?,
    )?;
    selected(results, plan, !unordered)
}
pub(super) fn sizing(results: Js, facts: Js) -> Outcome {
    if length(facts) < 2 {
        return Ok(results);
    }
    let plan = resolve("boxSizing", names(facts)?)?;
    if !truth(plan) {
        return Ok(results);
    }
    let index = plan.field("index");
    let reason = plan.field("reason");
    let from = get(facts, index).field("from");
    let out = array();
    extend_array(out, results);
    let value = if truth(reason) {
        append(
            out,
            object([
                ("unresolvedStyle", write(from, "reason", reason)),
                ("index", index),
            ]),
        );
        unresolved(from, reason)?
    } else {
        plan.field("value")
    };
    let style = object([
        ("property", text("boxSizing")),
        ("value", value),
        ("from", from),
    ]);
    append(out, object([("style", style), ("index", index)]));
    Ok(out)
}
