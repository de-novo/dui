//! How far a value is on its way at a share of the time, by an easing of the
//! model (source model §9).
use super::*;
use crate::playback as play;
fn find(
    items: Js,
    source: &str,
    mut test: impl FnMut(Js) -> Result<bool, Js>,
) -> Result<Option<u32>, Js> {
    if !is_array(items) {
        member(items, "findIndex")?;
        return Err(type_error(&format!("{source}.findIndex is not a function")));
    }
    for i in 0..length(items) {
        if test(at(items, i))? {
            return Ok(Some(i));
        }
    }
    Ok(None)
}
fn through(points: Js, share: Js) -> Outcome {
    let t = as_number(share);
    let next = find(points, "points", |point| {
        Ok(as_number(destructured(point, "input")?) > t)
    })?;
    let index = match next {
        Some(0) => 0,
        Some(next) => {
            let (from, to) = (at(points, next - 1), at(points, next));
            let part = play::play_fraction(
                t,
                as_number(from.field("input")),
                as_number(to.field("input")),
            );
            return Ok(numeric(play::play_mix(
                as_number(from.field("output")),
                as_number(to.field("output")),
                part,
            )));
        }
        None => length(points).saturating_sub(1),
    };
    member(at(points, index), "output")
}
fn coordinates<const N: usize>(items: Js, start: u32) -> Result<[f64; N], Js> {
    if absent(items) {
        let name = if null(items) {
            "object null"
        } else {
            "undefined"
        };
        return Err(type_error(&format!(
            "{name} is not iterable (cannot read property Symbol(Symbol.iterator))"
        )));
    }
    let mut out = [0.; N];
    for (i, slot) in (start..).zip(&mut out) {
        *slot = as_number(get(items, numeric(f64::from(i))))
    }
    Ok(out)
}
/// Joined Bézier curves, each `[x1, y1, x2, y2, x, y]`.
fn path(segments: Js, share: Js) -> Outcome {
    let t = as_number(share);
    let index = find(segments, "segments", |segment| {
        Ok(t <= as_number(member(segment, "4")?))
    })?;
    let [x0, y0] = match index {
        Some(i) if i > 0 => coordinates(at(segments, i - 1), 4)?,
        Some(_) | None => [0.; 2],
    };
    let Some(index) = index else {
        return Err(type_error(
            "undefined is not iterable (cannot read property Symbol(Symbol.iterator))",
        ));
    };
    let [x1, y1, x2, y2, x, y] = coordinates(at(segments, index), 0)?;
    Ok(numeric(play::play_path(
        [x0, y0],
        [x1, y1],
        [x2, y2],
        [x, y],
        t,
    )))
}
fn split(easing: Js, share: Js) -> Outcome {
    let (at, t) = (as_number(easing.field("at")), as_number(share));
    let first = t < at;
    if !first && at >= 1. {
        return Ok(numeric(1.));
    }
    let (half, part) = if first {
        ("first", play::play_fraction(t, 0., at))
    } else {
        ("second", play::play_fraction(t, at, 1.))
    };
    let inner = as_number(eased(easing.field(half), numeric(part))?);
    Ok(numeric(play::play_split(inner, at, first)))
}
/// The share of the way at a share of the time.
pub(super) fn eased(easing: Js, share: Js) -> Outcome {
    if !truth(easing) || easing.is("kind", "linear") {
        let points = easing.field("points");
        return if truth(points) {
            through(points, share)
        } else {
            Ok(share)
        };
    }
    let t = as_number(share);
    let field = |key: &str| as_number(easing.field(key));
    let kind = string_value(js_string(easing.field("kind")));
    Ok(numeric(match kind.as_str() {
        "cubicBezier" => {
            let [x1, y1, x2, y2] = coordinates(easing.field("points"), 0)?;
            play::play_cubic(x1, y1, x2, y2, t)
        }
        "bezierPath" => return path(easing.field("segments"), share),
        "points" => return through(easing.field("points"), share),
        "halfCosine" => play::play_cosine(t),
        "power" => play::play_power(t, field("exponent")),
        "flipped" => {
            let back = numeric(play::play_flip(t));
            play::play_flip(as_number(eased(easing.field("easing"), back)?))
        }
        "sawtooth" => play::play_teeth(t, field("count")),
        "cycle" => play::play_cycle(t, field("count")),
        "elastic" => play::play_elastic(t, field("period")),
        "interval" => {
            let part = play::play_interval(t, field("start"), field("end"));
            return eased(easing.field("easing"), numeric(part));
        }
        "split" => return split(easing, share),
        "steps" => f64::from(u8::from(t >= 1. || t.is_nan())),
        _ => {
            let message = joined(&[text("no such easing: "), easing.field("kind")]);
            return Err(failure("Error", message));
        }
    }))
}
