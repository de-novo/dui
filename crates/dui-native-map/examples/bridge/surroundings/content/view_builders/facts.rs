//! Read observations without copying nodes or resolving tokens outside the
//! measured theme. A run spans all its matching segments, including gaps.
use super::*;
pub(super) fn call(facts: Js, key: &str, args: &[Js]) -> Outcome {
    let mut values = vec![facts, text(key)];
    values.extend_from_slice(args);
    callback(port("method"), &values)
}
pub(super) fn node(facts: Js, id: Js, name: Js, index: Js) -> Outcome {
    let case = call(facts, "case", &[id])?;
    let nodes = strict_get(case.field("parts"), text("nodes"));
    let found = array();
    for entry in entries(nodes) {
        if equal(strict_get(entry, text("name")), name) {
            append(found, entry)
        }
    }
    pair(port("at"), found, index)
}
fn run(facts: Js, id: Js, name: Js, color: Js, scheme: Js) -> Outcome {
    let samples = call(facts, "probe", &[id, name, scheme])?;
    let parts = array();
    for part in entries(samples) {
        let paint = single(port("paintOf"), part)?;
        if truth(call(facts, "shows", &[color, paint, scheme])?) {
            append(parts, part)
        }
    }
    if length(parts) == 0 {
        return fail(&format!(
            "{} has no run of {} in {}",
            string_value(id),
            string_value(color),
            string_value(name)
        ));
    }
    let start = at(at(parts, 0), 0);
    let last = at(parts, length(parts) - 1);
    let span = as_number(add(at(last, 0), at(last, 1))) - as_number(start);
    Ok(object([
        ("start", start),
        ("length", numeric(span)),
        ("parts", parts),
    ]))
}
pub(super) fn whole(value: f64) -> f64 {
    let lower = value.floor();
    if value - lower >= 0.5 {
        (lower + 1.).copysign(value)
    } else {
        lower
    }
}
pub(super) fn apply(op: &str, facts: Js, id: Js, name: Js, index: Js) -> Outcome {
    let index = if index == NONE && matches!(op, "fact-node" | "fact-view" | "fact-text") {
        numeric(0.)
    } else {
        index
    };
    let name = if name == NONE && op == "fact-corner" {
        text("radius")
    } else {
        name
    };
    match op {
        "fact-node" => node(facts, id, name, index),
        "fact-view" => Ok(strict_get(
            call(facts, "node", &[id, name, index])?,
            text("frame"),
        )),
        "fact-drawable" => Ok(strict_get(
            strict_get(node(facts, id, name, numeric(0.))?, text("drawables")),
            index,
        )),
        "fact-elevation" => {
            let case = call(facts, "case", &[id])?;
            let nodes = strict_get(case.field("parts"), text("nodes"));
            Ok(fallback(
                strict_get(at(nodes, 0), text("elevation")),
                || numeric(0.),
            ))
        }
        "fact-corner" => Ok(numeric(whole(as_number(call(
            facts,
            "probe",
            &[id, name],
        )?)))),
        "fact-run" => {
            let scheme = at(Js(2), 4);
            run(
                facts,
                id,
                name,
                index,
                if scheme == NONE {
                    text("light")
                } else {
                    scheme
                },
            )
        }
        "fact-opacity" => {
            let alpha = callback(port("suffix"), &[facts, id, name, numeric(7.)])?;
            let byte = if truth(alpha) {
                as_number(pair(port("parseInt"), alpha, numeric(16.))?)
            } else {
                255.
            };
            Ok(numeric(byte / 255.))
        }
        "fact-text" => {
            for scheme in ["light", "dark"] {
                let case = call(facts, "case", &[id])?;
                let seen = strict_get(
                    strict_get(
                        strict_get(case.field("scenes"), text(scheme)),
                        text("colors"),
                    ),
                    index,
                );
                if !truth(call(facts, "shows", &[name, seen, text(scheme)])?) {
                    return fail(&format!(
                        "{} draws its text in {} in {scheme}, not {}",
                        string_value(id),
                        string_value(seen),
                        string_value(name)
                    ));
                }
            }
            Ok(name)
        }
        _ => unreachable!(),
    }
}
