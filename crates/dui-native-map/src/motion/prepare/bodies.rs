//! Convert measured UIKit positions into the shortest visible movement.
// Contact resolution and mutable SDK body groups stay in the host.
use super::super::solvers::Solver;
use super::*;

const SEEN: f64 = 0.05;
pub(super) fn steps(v: &F) -> Read<F> {
    let n = finite(default(v, "seconds", 20.)? / get(v, "step")?)?;
    let count = n.round();
    if count < 1. {
        return Err(gap("noDuration", ""));
    }
    if count >= MAX as f64 {
        return Err(LIMIT.into());
    }
    Ok(number(count))
}
pub(super) fn trace(v: &F) -> Read<F> {
    let step = get(v, "step")?;
    let mut places = Vec::new();
    for place in list(v.at("places"))? {
        let [x, y, angle] = place.items() else {
            return Err(INVALID.into());
        };
        places.push([scalar(x)?, scalar(y)?, scalar(angle)?]);
    }
    let [first, .., last] = places.as_slice() else {
        return Err(gap("noDuration", ""));
    };
    let intervals = if yes(v, "fixed") {
        places.len() - 1
    } else {
        let rest = places
            .iter()
            .rposition(|p| p.iter().zip(last).any(|(a, b)| (a - b).abs() > SEEN / 10.))
            .map_or(0, |i| i + 1);
        if rest as f64 > (places.len() - 1) as f64 - 1. / step {
            return Err(gap("endlessMovement", ""));
        }
        rest.max(1)
    };
    let mut rotate = false;
    let mut rows = Vec::with_capacity(intervals + 1);
    for (i, [x, y, angle]) in places.iter().take(intervals + 1).enumerate() {
        let degrees = finite((angle * 180.) / std::f64::consts::PI)?;
        rotate |= degrees.abs() > SEEN;
        rows.push(numbers([
            i as f64 / intervals as f64,
            finite(x - first[0])?,
            finite(y - first[1])?,
            degrees,
        ]));
    }
    let input = F::object([("rows", F::List(rows)), ("seen", number(SEEN))]);
    let indices = Solver::Thin.read(&input)?;
    let kept = indices
        .items()
        .iter()
        .map(|index| {
            input
                .at("rows")
                .items()
                .get(scalar(index)? as usize)
                .cloned()
                .ok_or_else(|| INVALID.to_owned())
        })
        .collect::<Read<_>>()?;
    Ok(F::object([
        (
            "durationMs",
            number(finite(intervals as f64 * step * 1000.)?),
        ),
        ("rotate", F::Bool(rotate)),
        ("kept", F::List(kept)),
    ]))
}
