//! Rebuild a layer filter at the winning assignment's original position.
use super::*;
fn affects_filter(rows: Js) -> bool {
    entries(rows).any(|r| r.is("property", "filter"))
}
pub(super) fn compose(results: Js, facts: Js) -> Outcome {
    if !entries(results)
        .any(|r| r.is("input", "layerShadow") && r.field("style").is("property", "filter"))
    {
        return Ok(results);
    }
    let filters = array();
    for row in entries(results) {
        let style = row.field("style");
        let keep = if truth(style) {
            style.is("property", "filter")
        } else {
            row.yes("input") && affects_filter(order::blocked(row)?)
        };
        if keep {
            append(filters, row)
        }
    }
    if length(filters) < 2 {
        return Ok(results);
    }
    let items = mapped(filters, |_, r| {
        Ok(object([
            ("input", r.field("input")),
            ("index", r.field("index")),
            ("value", r.field("style").field("value")),
        ]))
    })?;
    let sources = mapped(facts, |_, f| {
        let key = name(f);
        let rule = styles::rule(key)?;
        let part = if rule.is("kind", "layerShadow") {
            rule.field("part")
        } else {
            NONE
        };
        Ok(object([
            ("part", part),
            ("modifier", rule.field("modifier")),
            ("filter", boolean(affects_filter(styles::writes(key)?))),
        ]))
    })?;
    let plan = readers::run(
        "filterChain",
        [
            object([("filters", items), ("facts", sources)]),
            NONE,
            NONE,
            NONE,
            NONE,
        ],
    )?;
    let winner = entries(filters)
        .rev()
        .find(|r| !r.is("input", "layerShadow"));
    let out = array();
    for row in entries(results) {
        let style = row.field("style");
        if !includes(filters, row) || !truth(style) {
            append(out, row)
        } else if plan.yes("Err") {
            append(
                out,
                object([
                    ("index", row.field("index")),
                    (
                        "unresolvedStyle",
                        write(style.field("from"), "reason", plan.field("Err")),
                    ),
                ]),
            )
        } else if winner.is_some_and(|v| equal(row, v)) {
            append(
                out,
                write(row, "style", write(style, "value", plan.field("Ok"))),
            )
        }
    }
    Ok(out)
}
pub(super) fn fold(output: Js) -> Outcome {
    let parts = fallback(output.field("parts"), array);
    if length(parts) == 0 {
        return Ok(output);
    }
    let rows = mapped(parts, |_, p| {
        let properties = mapped(p.field("style"), |_, d| Ok(d.field("property")))?;
        Ok(object([("on", p.field("on")), ("properties", properties)]))
    })?;
    let plan = resolve("highlights", rows)?;
    if !entries(plan).any(truth) {
        return Ok(output);
    }
    let style = array();
    let issues = array();
    let rest = array();
    extend_array(style, output.field("style"));
    extend_array(issues, output.field("unresolvedStyle"));
    for (i, part) in populated(parts) {
        let change = at(plan, i);
        if !truth(change) {
            append(rest, part);
            continue;
        }
        for (j, d) in populated(part.field("style")) {
            let reason = at(change.field("reasons"), j);
            if truth(reason) {
                let from = d.field("from");
                append(
                    issues,
                    object([
                        ("syntax", from.field("syntax")),
                        ("text", from.field("text")),
                        ("reason", reason),
                        ("location", from.field("location")),
                    ]),
                )
            } else {
                append(
                    style,
                    write(d, "when", spread(d.field("when"), change.field("when"))),
                )
            }
        }
        extend_array(issues, part.field("unresolvedStyle"))
    }
    let result = fresh();
    for k in entries(keys(output)) {
        if !equal(k, text("parts")) {
            define(result, k, get(output, k))
        }
    }
    set(result, text("style"), style);
    set(result, text("unresolvedStyle"), issues);
    if length(rest) > 0 {
        set(result, text("parts"), rest)
    }
    Ok(result)
}
