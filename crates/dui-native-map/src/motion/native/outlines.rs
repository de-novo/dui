//! The ways that boxes and layers take, and the curves through keyframes.
use super::table::{Known, arguments_from, gap, gap_at, number_of, rule_of};
use super::value::{finite, is_node, named, rec, same, sides, spelled, truth, with};
use super::{Cx, F, Read, Segments};
use crate::motion::solvers::Solver;

pub(super) fn rounds_effect(c: &Cx, rule: &F, values: &F, phase: &str, context: &F) -> Read<F> {
    let size = context.at("size");
    let (Some(width), Some(height)) = (finite(size.field("width")), finite(size.field("height")))
    else {
        return gap("The size of the element is not known");
    };
    let rounds = rule.at("rounds");
    let room = rounds.at("device").at("room");
    let name = room.text().unwrap_or_default();
    let platform = context.string("platform").unwrap_or_default();
    let radius = number_of(platform, named(values, room), name)?;
    if !radius.is_finite() {
        return gap_at("A motion value is not known", name);
    }
    let run = c.math.solve(
        Solver::Rounds,
        rec! {
            "rounds" => rounds,
            "phase" => phase,
            "width" => width,
            "height" => height,
            "room" => radius,
        },
    )?;
    if run == F::Null {
        return gap("The element is too small for the corners of the screen");
    }
    Ok(run)
}

fn rectangle(value: Option<&F>) -> Option<F> {
    let value = value?;
    // What is no rectangle stays, so that the solver can refuse it.
    if !truth(Some(value)) {
        return Some(value.clone());
    }
    Some(rec! {
        "x" => value.field("x"),
        "y" => value.field("y"),
        "width" => value.field("width"),
        "height" => value.field("height"),
    })
}
pub(super) fn zoom_effects(c: &Cx, rule: &F, values: &F, phase: &str, context: &F) -> Read<Vec<F>> {
    let source = context.at("source");
    let written = named(values, rule.at("effect")).filter(|v| truth(Some(v)));
    let from = with(
        &rectangle(context.field("source")).unwrap_or_else(|| rec! {}),
        rec! {
            "cornerRadius" => source.field("cornerRadius"),
            "background" => source.field("background"),
        },
    );
    let run = c.math.solve(
        Solver::Zoom,
        rec! {
            "phase" => phase,
            "rule" => rule,
            "origin" => context.field("origin"),
            "background" => context.field("background"),
            "cornerRadius" => context.field("cornerRadius"),
            "colorScheme" => context.field("colorScheme"),
            "size" => rectangle(context.field("size")),
            "source" => from,
            "node" => truth(source.field("node")),
            "aligned" => rectangle(named(values, rule.at("aligned"))),
            "shade" => named(values, rule.at("shade")),
            "effect" => written.map(|effect| rec!{
                "type" => effect.field("type"),
                "style" => spelled(effect.at("arguments").field("style")),
            }),
        },
    )?;
    let head = rec! {"phase" => phase, "timing" => run.field("timing")};
    Ok(run
        .at("effects")
        .items()
        .iter()
        .map(|item| {
            let mut item = item.clone();
            let id = item.at("part").string("id").unwrap_or_default();
            if id.starts_with("zoom-element-") {
                let part = with(item.at("part"), rec! {"copyOf" => source.field("node")});
                item.put("part", part);
            }
            with(&head, item)
        })
        .collect())
}

/// The segments of path data, or the reason why there are none.
pub(super) fn segments_of(c: &Cx, data: &F) -> F {
    match data.text() {
        Some(text) => match (c.segments)(text) {
            Segments::Known(list) => list,
            Segments::Unknown(reason) => F::Text(reason),
        },
        None => data.clone(),
    }
}
/// The keyframes of the two coordinates along a path at constant speed.
pub(super) fn frames_along(c: &Cx, data: &F) -> Read<F> {
    c.math.solve(Solver::Along, segments_of(c, data))
}
/// The coordinates of the layer and maybe its rotation along its path.
pub(super) fn along_path(c: &Cx, along: &F) -> Read<F> {
    let mode = along
        .field("rotationMode")
        .filter(|v| *v != &F::Null)
        .map(|mode| spelled(Some(mode)));
    c.math.solve(
        Solver::Layer,
        rec! {
            "segments" => segments_of(c, along.at("path")),
            "times" => along.field("times"),
            "paced" => truth(along.field("paced")),
            "rotationMode" => mode,
        },
    )
}

/// The `path` of a geometry change for a name or call of the source, or nothing for a
/// straight way.
pub(super) fn path_of(c: &Cx, platform: &str, call: Option<&F>) -> Read<Option<F>> {
    let Some(call) = call.filter(|v| *v != &F::Null) else {
        return Ok(None);
    };
    const UNKNOWN: &str = "The way the box takes is not known";
    let name = if is_node(Some(call)) {
        call.string("type")
    } else {
        call.text()
    };
    let name = name.or_gap(UNKNOWN)?;
    let rule = rule_of(platform, "paths", name)?;
    let Some(rule) = rule else {
        return if name.is_empty() {
            gap(UNKNOWN)
        } else {
            gap_at(UNKNOWN, name)
        };
    };
    if let Some(open) = rule.string("open") {
        return gap_at(open, name);
    }
    if truth(rule.field("straight")) {
        return Ok(None);
    }
    let values = arguments_from(&rule, call)?;
    if let Some(key) = rule.string("data") {
        let data = values.field(key).filter(|v| v.text().is_some());
        let data = data.or_gap_at("A motion value is not known", key)?;
        return c
            .math
            .solve(
                Solver::GeometryPath,
                rec! {"rule" => &rule, "segments" => segments_of(c, data)},
            )
            .map(Some);
    }
    let mut selected = rec! {};
    for (_, name) in rule.at("curve").pairs() {
        if let Some(key) = name.text().and_then(|name| name.strip_prefix('$')) {
            let value = values.field(key).map(|value| {
                if value.number() == Some(f64::INFINITY) {
                    F::Text("infinite".into())
                } else {
                    value.clone()
                }
            });
            selected.assign(key, value.as_ref());
        }
    }
    let mut path = c.math.solve(
        Solver::GeometryPath,
        rec! {"rule" => &rule, "platform" => platform, "values" => selected},
    )?;
    let curve = path
        .at("curve")
        .pairs()
        .iter()
        .map(|(key, value)| {
            let endless = value.text() == Some("infinite");
            let value = if endless {
                F::numeric(f64::INFINITY)
            } else {
                value.clone()
            };
            (key.clone(), value)
        })
        .collect();
    path.put("curve", F::Record(curve));
    Ok(Some(path))
}

fn point(frame: &F) -> F {
    F::List(vec![frame.at("offset").clone(), frame.at("value").clone()])
}
/// The first frame of a part keeps what the source wrote of it.
fn restored(from: &F, part: &[F]) -> Vec<F> {
    let [first, rest @ ..] = part else {
        return vec![];
    };
    let easing = first.field("easing").filter(|v| truth(Some(v)));
    let mut frames = vec![with(from, rec! {"easing" => easing})];
    frames.extend_from_slice(rest);
    frames
}
pub(super) fn cubic_segment(c: &Cx, from: &F, to: &F, speeds: [f64; 2]) -> Read<Vec<F>> {
    let part = c.math.solve(
        Solver::Segment,
        rec! {"from" => point(from), "to" => point(to), "speeds" => speeds},
    )?;
    Ok(restored(from, part.items()))
}

/// Keyframes joined by one smooth curve: each segment gets the easing that has its slopes.
/// `weights` are those of a Kochanek-Bartels spline; without them the curve never overshoots.
pub(super) fn smooth_frames(c: &Cx, all: &[F], weights: Option<&F>) -> Read<Vec<F>> {
    let mut frames: Vec<&F> = Vec::with_capacity(all.len());
    for (i, frame) in all.iter().enumerate() {
        let same = i
            .checked_sub(1)
            .and_then(|i| all.get(i))
            .is_some_and(|old| {
                ["offset", "value"]
                    .iter()
                    .all(|key| same(old.field(key), frame.field(key)))
            });
        if !same {
            frames.push(frame);
        }
    }
    if frames.iter().any(|f| finite(f.field("value")).is_none()) {
        return gap("A smooth curve through keyframes needs numbers at all of them");
    }
    if frames.iter().any(|f| truth(f.field("easing"))) {
        return gap(
            "A curve of its own inside a smooth curve through keyframes has no form in the model",
        );
    }
    let points = frames.iter().map(|frame| point(frame)).collect::<Vec<_>>();
    let segments = c.math.solve(
        Solver::Smooth,
        rec! {"points" => points, "weights" => weights},
    )?;
    let mut joined = Vec::new();
    for (frame, part) in frames.iter().zip(segments.items()) {
        joined.extend(restored(frame, part.items()));
    }
    joined.extend(frames.last().map(|frame| (*frame).clone()));
    Ok(joined)
}

/// Keyframes at offsets that keep the speed the same, as far as numbers or points are apart.
pub(super) fn paced_frames(frames: Vec<F>) -> Read<Vec<F>> {
    const APART: &str = "The distance between keyframes is known for numbers and points only";
    let mut width = None;
    let mut points = Vec::new();
    for frame in &frames {
        let row: Vec<&F> = match frame.at("value") {
            F::List(items) => items.iter().collect(),
            F::Record(fields) => fields.iter().map(|(_, value)| value).collect(),
            value @ F::Number(_) => vec![value],
            F::Null | F::Bool(_) | F::Text(_) => vec![],
        };
        if row.is_empty() || *width.get_or_insert(row.len()) != row.len() {
            return gap(APART);
        }
        for value in row {
            points.push(finite(Some(value)).or_gap(APART)?);
        }
    }
    let offsets = width.and_then(|width| offsets(&points, width));
    Ok(match offsets {
        Some(offsets) => frames
            .iter()
            .zip(offsets)
            .map(|(frame, offset)| with(frame, rec! {"offset" => offset}))
            .collect(),
        None => frames,
    })
}
/// The share of the whole way at each point, or nothing where the points do not move.
fn offsets(points: &[f64], width: usize) -> Option<Vec<f64>> {
    let rows = points.chunks_exact(width).collect::<Vec<_>>();
    let mut way = 0.;
    let mut ways = vec![0.];
    for pair in rows.windows(2) {
        let [a, b] = pair else { continue };
        let apart = a.iter().zip(*b).map(|(x, y)| x - y).collect::<Vec<_>>();
        way += super::value::hypot(&apart);
        ways.push(way);
    }
    if way == 0. || way.is_nan() {
        return None;
    }
    Some(ways.into_iter().map(|at| at / way).collect())
}
/// The four sides of a box, or the gap that names its node.
pub(super) fn box_of(value: Option<&F>, reason: &str) -> Read<[f64; 4]> {
    match sides(value) {
        Some(sides) => Ok(sides),
        None => super::table::gap_of(reason, value.and_then(|v| v.field("node"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_pace_is_a_share_of_the_whole_way() {
        assert_eq!(
            offsets(&[0., 0., 3., 4., 6., 8.], 2),
            Some(vec![0., 0.5, 1.])
        );
        assert_eq!(offsets(&[2., 2.], 1), None);
    }
}
