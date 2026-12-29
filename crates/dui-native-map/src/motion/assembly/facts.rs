//! Plans use indices for keyframes and names for inherited SDK arguments.
//! Neither operation needs the original values or their source locations.
use super::*;
use crate::motion::numeric;

pub(super) fn endpoints(v: &F) -> F {
    let mut indices = Vec::new();
    let mut has_start = false;
    let mut has_end = false;
    let mut easing = None;
    for (i, row) in v.items().iter().enumerate() {
        let offset = row.at("offset").number();
        if yes(row, "defined") || offset.is_some_and(|x| x > 0. && x < 1.) {
            indices.push(n(i as f64));
            has_start |= offset == Some(0.);
            has_end |= offset == Some(1.);
        } else if offset == Some(0.) && easing.is_none() {
            easing = Some(n(i as f64))
        }
    }
    let mut plan = obj([
        ("indices", F::List(indices)),
        ("start", F::Bool(!has_start)),
        ("end", F::Bool(!has_end)),
    ]);
    plan.assign("easing", easing.as_ref());
    plan
}

pub(super) fn child(v: &F) -> F {
    let mut names = Vec::new();
    for key in ["duration", "repeatMode", "fillAfter", "fillBefore"] {
        if yes(v, key) {
            names.push(text(key))
        }
    }
    if yes(v, "interpolator") && !no(v, "share") {
        names.push(text("interpolator"))
    }
    obj([
        ("names", F::List(names)),
        ("offset", F::Bool(yes(v, "startOffset"))),
    ])
}

pub(super) fn turns(v: &F) -> Read<F> {
    let rule = v.at("rule");
    let read = |key: &str| {
        v.field(key)
            .map(|item| item.number().unwrap_or(f64::NAN))
            .ok_or_else(|| {
                gap(
                    "A motion value is not known",
                    rule.string(key).unwrap_or_default(),
                )
            })
    };
    let place = read("place")?;
    let count = read("count")?;
    let mut result = obj([]);
    for (phase, course) in rule.pairs() {
        if matches!(phase.as_str(), "place" | "count") {
            continue;
        }
        let begin = if count > 1. {
            num(course, "last", 0.) * place / (count - 1.)
        } else {
            0.
        };
        result.put(&format!("{phase}Begin"), n(begin));
        result.put(
            &format!("{phase}End"),
            n(if begin.is_nan() {
                begin
            } else {
                (begin + num(course, "length", 0.)).min(1.)
            }),
        );
    }
    Ok(result)
}

pub(super) fn resize(v: &F) -> F {
    let rule = v.at("rule");
    let skip = yes(v, "disabled")
        || (rule.has("when") && !yes(v, "enabled"))
        || rule.at("unless").pairs().iter().any(|(name, suffix)| {
            v.at("names").string(name).is_some_and(|s| {
                s.to_lowercase()
                    .ends_with(suffix.text().unwrap_or_default())
            })
        });
    F::Bool(!skip)
}

// A tie leaves the entering content above. Only the first animation
// of each phase receives a z-order track.
pub(super) fn stack(v: &F) -> Read<F> {
    let rule = v.at("rule");
    let platform = v.string("platform").unwrap_or_default();
    let read = |k: &str| numeric(platform, v.at(k), rule.string(k).unwrap_or_default());
    let target = read("target")?;
    let initial = if v.has("initial") {
        read("initial")?
    } else if target != 0. {
        return Err(gap("stackOrder", ""));
    } else {
        0.
    };
    if initial == target {
        return Ok(obj([]));
    }
    let mut out = obj([]);
    for (phase, level) in [("enter", target), ("exit", initial)] {
        let i = v
            .at("phases")
            .items()
            .iter()
            .position(|p| p.text() == Some(phase))
            .ok_or_else(|| {
                gap(
                    "The order of the contents needs both of them to animate",
                    name(v),
                )
            })?;
        out.put(
            &i.to_string(),
            held(
                "zIndex",
                obj([("kind", text("number")), ("value", n(level))]),
            ),
        )
    }
    Ok(out)
}

// Special widgets own their input language. In particular a custom
// handler can accept arguments which the general phase binder rejects.
// Select it before binding and select a reverse rule only after binding.
pub(super) fn widget(v: &F) -> Read<F> {
    let platform = v.string("platform").unwrap_or_default();
    let rule = crate::motion::rule(platform, "widgets", name(v))?
        .ok_or_else(|| gap("The widget has no motion rule", name(v)))?;
    if let Some(reason) = rule.string("open") {
        return Err(gap(reason, name(v)));
    }
    let handler = [
        "animates", "mark", "level", "marquee", "glow", "stretch", "bounce", "raises", "holds",
        "flies", "pulled", "splash", "sparkle", "progress",
    ]
    .into_iter()
    .find(|k| truth(rule.at(k)))
    .unwrap_or("phases");
    let mut out = if matches!(handler, "bounce" | "progress" | "phases") {
        crate::motion::arguments::plan(&obj([
            ("rule", rule.clone()),
            ("given", v.at("given").clone()),
        ]))?
    } else {
        obj([])
    };
    if handler == "phases" {
        out.assign("among", rule.field("among"));
    }
    let way = if handler == "phases" && yes(v, "backwards") && truth(rule.at("back")) {
        rule.at("back").clone()
    } else {
        rule
    };
    out.put("handler", text(handler));
    out.put("rule", way);
    Ok(out)
}
/// One converted fact may emit many animations. Only accepted emissions
/// consume an order. Never serialize the host node, trigger or source here:
/// a node may be an opaque handle and a source may contain cycles.
pub(super) fn output(v: &F) -> F {
    let start = v.at("start").number().unwrap_or_default() as usize;
    let rows = v
        .at("rows")
        .items()
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let order = start + index;
            let target = if yes(row, "part") {
                "part"
            } else if yes(row, "node") {
                "node"
            } else {
                "element"
            };
            obj([
                ("suffix", text(&format!("/motion-{}", order + 1))),
                ("order", n(order as f64)),
                ("target", text(target)),
                ("trigger", F::Bool(yes(row, "trigger"))),
            ])
        })
        .collect();
    F::List(rows)
}

#[cfg(test)]
#[test]
fn output_keeps_part_precedence_and_continues_source_order() {
    let input = obj([
        ("start", n(2.)),
        (
            "rows",
            F::List(vec![
                obj([("node", F::Bool(true)), ("part", F::Bool(true))]),
                obj([("node", F::Bool(true))]),
                obj([("trigger", F::Bool(true))]),
            ]),
        ),
    ]);
    let plans = output(&input);
    let rows = plans.items();
    assert_eq!(rows[0].string("suffix"), Some("/motion-3"));
    assert_eq!(rows[0].string("target"), Some("part"));
    assert_eq!(rows[1].string("target"), Some("node"));
    assert_eq!(rows[2].string("target"), Some("element"));
    assert_eq!(rows[2].at("order").number(), Some(4.));
    assert!(yes(&rows[2], "trigger"));
}
