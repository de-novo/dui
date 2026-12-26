//! A vector replaces both axes of a group transform. Pair axis clocks before
//! reversing, and hold the group's other parts for the duration of the track.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn transform(op: F) -> F {
    obj([
        ("kind", text("transforms")),
        ("operations", F::List(vec![op])),
    ])
}
fn tracks(row: &F, other: Option<&F>, base: &F) -> Read<F> {
    let track = row.at("track");
    let part = track.string("part").ok_or("The group part is not known")?;
    let own = obj([(part, base.at(part).clone())]);
    let mut frames = vec![];
    let key = row.string("key").unwrap_or_default();
    for (i, frame) in track.at("keyframes").items().iter().enumerate() {
        let written = frame
            .at("value")
            .at("operations")
            .items()
            .first()
            .ok_or("The group operation is not known")?;
        let op = if part == "rotate" {
            written.clone()
        } else {
            let paired = if let Some(axis) = other {
                axis.at("track")
                    .at("keyframes")
                    .items()
                    .get(i)
                    .and_then(|v| v.at("value").at("operations").items().first())
                    .ok_or("The group axis is not known")?
            } else {
                &own
            };
            let (x, y) = if key.ends_with('X') {
                (written, paired)
            } else {
                (paired, written)
            };
            obj([(
                part,
                obj([
                    ("x", x.at(part).at("x").clone()),
                    ("y", y.at(part).at("y").clone()),
                ]),
            )])
        };
        let mut result = frame.clone();
        result.put("value", transform(op));
        result.assign("composition", None);
        frames.push(result)
    }
    let mut head = track.clone();
    head.put("keyframes", F::List(frames));
    head.put("base", transform(own));
    let mut out = vec![head];
    for (k, v) in base.pairs() {
        if k != part {
            out.push(obj([
                ("property", text("transform")),
                ("part", text(k)),
                ("base", transform(obj([(k, v.clone())]))),
                ("keyframes", F::List(vec![])),
            ]))
        }
    }
    Ok(F::List(out))
}
pub(super) fn parts(input: &F) -> Read<F> {
    let rows = input.at("items").items();
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, row) in rows.iter().enumerate() {
        if truth(row.at("track").at("part")) {
            groups
                .entry(num(row, "node", 0.) as usize)
                .or_default()
                .push(i)
        }
    }
    let mut dropped = BTreeSet::new();
    let mut replacements = BTreeMap::new();
    for indices in groups.values() {
        let base = prepare::Action::VectorBase.read(rows[indices[0]].at("base"))?;
        let mut pairs = BTreeMap::new();
        for part in ["scale", "translate"] {
            let [xs, ys] = ["X", "Y"].map(|axis| {
                let key = format!("{part}{axis}");
                indices
                    .iter()
                    .copied()
                    .filter(|i| rows[*i].string("key") == Some(&key))
                    .collect::<Vec<_>>()
            });
            if xs.is_empty() || ys.is_empty() {
                continue;
            }
            if xs.len() != ys.len()
                || xs
                    .iter()
                    .zip(&ys)
                    .any(|(&x, &y)| rows[x].at("timing") != rows[y].at("timing"))
            {
                return Err(gap(
                    "The two axes of a group's part move on different clocks, which one part of the model's transform holds",
                    part,
                ));
            }
            for (x, y) in xs.into_iter().zip(ys) {
                dropped.insert(y);
                pairs.insert(x, y);
            }
        }
        for &i in indices {
            if !dropped.contains(&i) {
                replacements.insert(
                    i,
                    tracks(&rows[i], pairs.get(&i).map(|&j| &rows[j]), &base)?,
                );
            }
        }
    }
    let kept = (0..rows.len())
        .filter(|i| !dropped.contains(i))
        .collect::<Vec<_>>();
    let times = F::List(kept.iter().map(|&i| rows[i].at("timing").clone()).collect());
    let plan = prepare::Action::VectorClock.read(&obj([
        ("times", times),
        ("reverse", input.at("reverse").clone()),
    ]))?;
    let mut result = vec![];
    for entry in plan.items() {
        let i = kept[num(entry, "index", 0.) as usize];
        let mut run = entry.clone();
        run.put("index", n(i as f64));
        if let Some(tracks) = replacements.remove(&i) {
            run.put("tracks", tracks)
        }
        if yes(&rows[i], "color") {
            run.put(
                "interpolation",
                obj([
                    ("space", obj([("space", text("srgb"))])),
                    ("separateAlpha", F::Bool(true)),
                    ("gamma", n(2.2)),
                ]),
            )
        }
        result.push(run)
    }
    Ok(F::List(result))
}
pub(super) fn choose(v: &F) -> F {
    let from = v.at("fromId");
    let to = v.at("toId");
    for (i, row) in v.at("transitions").items().iter().enumerate().rev() {
        let reversed = (yes(row, "reversible") || row.string("reversible") == Some("true"))
            && row.at("toId") == from
            && row.at("fromId") == to;
        if reversed || row.at("fromId") == from && row.at("toId") == to {
            return obj([("index", n(i as f64)), ("reversed", F::Bool(reversed))]);
        }
    }
    F::Null
}
pub(super) fn swap(v: &F) -> Read<F> {
    let mut total = f64::NEG_INFINITY;
    let error = "A transition without end shows its drawable as long as the state stays";
    for t in v.at("times").items() {
        if t.string("iterations") == Some("infinite") {
            return Err(error.into());
        }
        let d = num(t, "durationMs", f64::NAN);
        let end = num(t, "delayMs", 0.) + d * num(t, "iterations", 1.);
        if !end.is_finite() {
            return Err(error.into());
        }
        total = total.max(end)
    }
    if !total.is_finite() {
        return Err(error.into());
    }
    if !yes(v, "shown") {
        return Err(gap("selectorPictures", ""));
    }
    let mut out = vec![];
    for key in ["from", "transition", "to"] {
        let mut frames = vec![];
        for offset in [0., 1.] {
            let visible = key == "transition" && offset == 0. || key == "to" && total <= 0.;
            let value = obj([
                ("kind", text("keyword")),
                ("value", text(if visible { "visible" } else { "hidden" })),
            ]);
            let mut frame = obj([("offset", n(offset)), ("value", value)]);
            if key == "transition" && offset == 0. {
                frame.put(
                    "easing",
                    obj([
                        ("kind", text("steps")),
                        ("count", n(1.)),
                        ("position", text("jumpEnd")),
                    ]),
                )
            }
            frames.push(frame);
        }
        let track = obj([
            ("property", text("visibility")),
            ("keyframes", F::List(frames)),
        ]);
        out.push(obj([
            ("key", text(key)),
            (
                "timing",
                obj([("durationMs", n(total)), ("fill", text("forwards"))]),
            ),
            ("tracks", F::List(vec![track])),
        ]))
    }
    Ok(F::List(out))
}
