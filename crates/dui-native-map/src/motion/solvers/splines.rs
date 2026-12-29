//! Cubic tangents for numeric keyframes and individual coordinates of paths.
use super::*;
type Point = [f64; 2];
const THIRD: f64 = 1. / 3.;

fn curve([offset, value]: Point, rise: f64, start: f64, end: f64) -> Read<F> {
    let controls = numbers([
        THIRD,
        finite((start * THIRD) / rise)?,
        2. * THIRD,
        finite(1. - (end * THIRD) / rise)?,
    ]);
    let mut out = frame(offset, value);
    out.put(
        "easing",
        F::object([("kind", text("cubicBezier")), ("points", controls)]),
    );
    Ok(out)
}
// If both endpoints coincide, split the cubic once at its midpoint.
// The two halves then have nonzero rises or the curve has no representation.
pub(super) fn cubic(from: Point, to: Point, [start, end]: Point) -> Read<Vec<F>> {
    let rise = to[1] - from[1];
    if rise != 0. {
        return Ok(vec![curve(from, rise, start, end)?]);
    }
    if start == 0. && end == 0. {
        return Ok(vec![frame(from[0], from[1])]);
    }
    let mid = [
        from[0] + (to[0] - from[0]) / 2.,
        from[1] + (start - end) / 8.,
    ];
    if mid[1] == from[1] {
        return Err(
            "A curve that swings evenly around the value it starts from has no form in the model"
                .into(),
        );
    }
    let slope = -(start + end) / 8.;
    Ok(vec![
        curve(from, mid[1] - from[1], start / 2., slope)?,
        curve(mid, to[1] - mid[1], slope, end / 2.)?,
    ])
}
fn pair(v: &F) -> Read<Point> {
    let [x, y] = v.items() else {
        return Err(INVALID.into());
    };
    Ok([scalar(x)?, scalar(y)?])
}
pub(super) fn segment(v: &F) -> Read<F> {
    cubic(
        pair(v.at("from"))?,
        pair(v.at("to"))?,
        pair(v.at("speeds"))?,
    )
    .map(F::List)
}

// Compose replaces slopes longer than nine times a rise with three
// times that rise. The shared slope changes before evaluating its neighbor.
fn monotone(ways: &[Point]) -> Read<Vec<Point>> {
    let rises = ways
        .iter()
        .map(|[time, rise]| finite(rise / time))
        .collect::<Read<Vec<_>>>()?;
    let mut slopes = vec![rises[0]];
    slopes.extend(rises.windows(2).map(|r| (r[0] + r[1]) / 2.));
    slopes.push(rises[rises.len() - 1]);
    for (i, rise) in rises.iter().enumerate() {
        let ratio = length(slopes[i], slopes[i + 1]) / rise.abs();
        if *rise != 0. && ratio <= 9. {
            continue;
        }
        let share = if *rise == 0. { 0. } else { 3. / ratio };
        slopes[i] *= share;
        slopes[i + 1] *= share;
    }
    Ok(ways
        .iter()
        .enumerate()
        .map(|(i, [time, _])| [slopes[i] * time, slopes[i + 1] * time])
        .collect())
}

// Kochanek–Bartels tangents. Extend the adjacent interval at either end.
fn weighted(ways: &[Point], weights: &F) -> Read<Vec<Point>> {
    let tangent = |i: usize, side: f64, here: Point| -> Read<f64> {
        let before = if i == 0 { here } else { ways[i - 1] };
        let after = ways.get(i).copied().unwrap_or(here);
        let weight = |k: &str| {
            weights
                .at(k)
                .items()
                .get(i)
                .filter(|n| **n != F::Null)
                .map(scalar)
                .unwrap_or(Ok(0.))
        };
        let (t, c, b) = (weight("tension")?, weight("continuity")?, weight("bias")?);
        let mixed =
            ((1. + side * c) * (1. + b) * before[1] + (1. - side * c) * (1. - b) * after[1]) / 2.;
        finite((1. - t) * mixed * 2. * here[0] / (before[0] + after[0]))
    };
    ways.iter()
        .enumerate()
        .map(|(i, &here)| Ok([tangent(i, 1., here)?, tangent(i + 1, -1., here)?]))
        .collect()
}
pub(super) fn smooth(v: &F) -> Read<F> {
    let points = v.at("points").items();
    if points.len() > MAX_FRAMES {
        return Err(LIMIT.into());
    }
    let frames = points.iter().map(pair).collect::<Read<Vec<_>>>()?;
    if frames.len() < 2 {
        return Ok(F::List(vec![]));
    }
    let ways = frames
        .windows(2)
        .map(|p| [p[1][0] - p[0][0], p[1][1] - p[0][1]])
        .collect::<Vec<_>>();
    let tangents = if let Some(weights) = v.field("weights") {
        weighted(&ways, weights)?
    } else {
        monotone(&ways)?
    };
    frames
        .windows(2)
        .zip(tangents)
        .map(|(p, t)| cubic(p[0], p[1], t).map(F::List))
        .collect::<Read<Vec<_>>>()
        .map(F::List)
}
