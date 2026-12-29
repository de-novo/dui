//! Read scalar calendar arguments before selecting the presentation rule.
use super::*;

fn whole(v: &F) -> Option<f64> {
    v.number().filter(|x| x.fract() == 0.)
}

fn last(v: &F) -> Option<F> {
    Some(text(v.text()?.rsplit('.').next()?))
}

pub(super) fn read(v: &F) -> Option<F> {
    let given = v.field("given")?;
    match v.string("kind")? {
        "whole" => Some(num(whole(given)?)),
        "step" => whole(given).filter(|x| *x > 0.).map(num),
        // Java and Foundation count from Sunday, numbered one.
        "weekStart" => whole(given)
            .filter(|x| (1. ..=7.).contains(x))
            .map(|x| num(x - 1.)),
        "week" => Some(F::object([
            ("weekOfYear", num(whole(given.at("weekOfYear"))?)),
            (
                "yearForWeekOfYear",
                num(whole(given.at("yearForWeekOfYear"))?),
            ),
        ])),
        "mode" if !given.items().is_empty() => {
            let names = given
                .items()
                .iter()
                .map(|item| last(item).filter(|s| s.text() != Some("")))
                .collect::<Option<Vec<_>>>()?;
            Some(F::List(names))
        }
        "mode" | "last" => last(given),
        "locale" => Some(F::Text(given.text()?.replace('_', "-"))),
        _ => None,
    }
}

pub(super) fn end(v: &F) -> Option<F> {
    if v.string("choice")? != "range" {
        return None;
    }
    Some(num(n(v, "selected")? + n(v, "interval")? * 1000.))
}
