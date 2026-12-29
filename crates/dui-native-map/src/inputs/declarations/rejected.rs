//! A failed declaration and a partially known one have different effects.
//! Preserve the original order of both the writes and the diagnostics.
use super::*;

fn placeholder(input: &F, row: &F, reason: &F) -> Option<F> {
    let value = F::object([
        ("kind", text("unresolved")),
        ("text", input.at("text").clone()),
        ("reason", reason.clone()),
    ]);
    let style = F::object([
        ("property", row.field("property")?.clone()),
        ("value", value),
    ]);
    let mut result = F::object([
        ("style", style),
        (
            "precedence",
            row.field("precedence")
                .cloned()
                .unwrap_or_else(|| F::numeric(0.)),
        ),
        ("input", input.at("input").clone()),
        ("placeholder", F::Bool(true)),
    ]);
    result.assign("default", row.field("default"));
    Some(result)
}

fn diagnostic(input: &str, reason: F) -> F {
    F::object([
        ("unresolvedStyle", F::object([("reason", reason)])),
        ("input", text(input)),
    ])
}

fn partial(v: &F, input: &str, missing: &[F]) -> Option<F> {
    let mut rows = Vec::new();
    let mut reasons = Vec::new();
    let mut properties = Vec::new();
    for item in missing {
        let reason = item.string("reason")?;
        if !reasons.contains(&reason) {
            reasons.push(reason);
        }
        properties.push(item.field("property")?.clone());
        rows.push(placeholder(v, item, item.at("reason"))?);
    }
    let mut gap = diagnostic(input, text(&reasons.join(". ")));
    gap.put("properties", F::List(properties));
    rows.push(gap);
    Some(F::List(rows))
}

pub(super) fn plan(v: &F) -> Option<F> {
    let input = v.string("input")?;
    if let Some(F::List(missing)) = v.field("missing") {
        return partial(v, input, missing);
    }
    let rule = catalog::lookup(input);
    let reason = if let Some(problem) = v.field("reason") {
        problem.clone()
    } else if let Some(context) = v.string("context") {
        text(&format!("Not converted here: {context}"))
    } else if yes(v, "sided") {
        text("It names a physical side, and the facts do not include the text direction")
    } else if rule.is_none() {
        catalog::gap(input)?
    } else {
        text("Unresolved native style value or unit")
    };
    let mut rows = vec![diagnostic(input, reason.clone())];
    // Missing pivots would otherwise read as an SDK default at the centre.
    if rule.and_then(|r| r.keep_unresolved) == Some(true) {
        let mut properties = Vec::new();
        let writes = catalog::properties(input)?;
        for write in writes.items() {
            let property = write.string("property")?;
            if !properties.contains(&property) {
                properties.push(property);
                rows.push(placeholder(v, write, &reason)?);
            }
        }
    }
    Some(F::List(rows))
}
