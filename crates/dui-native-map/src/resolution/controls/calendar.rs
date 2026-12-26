//! Calendar inputs name host values. A property in the plan can refer
//! to an absent source, distinct from a default of zero or null.
use super::*;

pub(super) fn parts(v: &F) -> F {
    let array = flag(v, "array");
    match v.string("name") {
        Some("range") if !flag(v, "null") => F::object([
            ("selected", text(if array { "0" } else { "start" })),
            ("end", text(if array { "1" } else { "end" })),
        ]),
        Some("selected") if array => {
            F::object([("selected", text("head")), ("others", text("tail"))])
        }
        Some("limits") if flag(v, "args") => {
            F::object([("first", text("start")), ("last", text("end"))])
        }
        Some("limits") if array => F::object([("first", text("0")), ("last", text("1"))]),
        Some("limits") => F::object([("first", F::Null)]),
        Some("time") => F::object([("hour", text("hour")), ("minute", text("minute"))]),
        _ => F::object([(v.string("name").unwrap_or_default(), text("self"))]),
    }
}
pub(super) fn date(v: &F) -> Option<F> {
    let year = v.field("year")?;
    let month = v.at("month").number().unwrap_or(0.) + 1.;
    let day = v.at("day").number().filter(|day| *day != 0.).unwrap_or(1.);
    Some(F::object([
        ("year", year.clone()),
        ("month", F::numeric(month)),
        ("day", F::numeric(day)),
    ]))
}
pub(super) fn slots(v: &F) -> F {
    let mut open = vec![];
    for key in v.at("open").items() {
        for (name, value) in v.at("arguments").pairs() {
            if key == value {
                open.push(text(name))
            }
        }
    }
    let empty = |k: &str| !names(v.at("filled")).any(|key| key == k);
    let slots = names(v.at("slots"))
        .filter(|k| empty(k))
        .map(text)
        .collect();
    F::object([
        ("open", F::List(open)),
        ("slots", F::List(slots)),
        ("select", F::Bool(flag(v, "selected") && empty("text"))),
    ])
}
