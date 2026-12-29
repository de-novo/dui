//! Android's EdgeEffect returns distance to zero. Flutter's spring
//! instead moves strength. UIKit holds or releases a translated view.
use super::*;

pub(super) fn edge(v: &F) -> Read<(&'static str, f64)> {
    match v.string("side") {
        Some("left") => Ok(("x", 1.)),
        Some("right") => Ok(("x", -1.)),
        Some("top") => Ok(("y", 1.)),
        Some("bottom") => Ok(("y", -1.)),
        other => Err(gap("The side is not known", other.unwrap_or_default())),
    }
}
fn point(axis: &str, value: f64) -> Read<F> {
    let n = if value == 0. { 0. } else { finite(value)? };
    let (x, y) = match axis {
        "x" => (n, 0.),
        "y" => (0., n),
        _ => return Err("A motion value is not known: axis".into()),
    };
    Ok(obj([("x", number(x)), ("y", number(y))]))
}

pub(super) fn bounce(v: &F, exp: fn(f64) -> f64) -> Read<F> {
    let (axis, sign) = edge(v)?;
    let (enabled, always) = if axis == "x" {
        ("bouncesHorizontally", "alwaysBounceHorizontal")
    } else {
        ("bouncesVertically", "alwaysBounceVertical")
    };
    let word = v.string("bounce").and_then(|s| s.rsplit('.').next());
    if word == Some("never")
        || v.at("bounces") == &F::Bool(false)
        || v.at(enabled) == &F::Bool(false)
        || (yes(v, "fits") && word != Some("always") && !yes(v, always))
    {
        return Ok(F::Null);
    }
    let pulled = default(v, "pulled", 0.)?;
    let away = if pulled == 0. {
        0.
    } else {
        let length =
            v.at("length").number().filter(|n| *n > 0.).ok_or(
                "The length of the scroller that the speed is measured against is not known",
            )?;
        finite((1. - 1. / (pulled * 0.55 + 1.)) * length)?
    };
    let held = yes(v, "isHeld");
    let path = if held {
        Series::still(away)
    } else {
        let speed = default(v, "velocity", 0.)? + 1.15 * away;
        sample(
            |t| finite((away + speed * t) * exp(-11. * t)),
            0.,
            0.25,
            None,
        )?
    };
    Ok(obj([
        (
            "timing",
            timing(path.ms, if held { "both" } else { "none" }),
        ),
        ("frames", path.values(|n| point(axis, sign * n))?),
    ]))
}

const FREQUENCY: f64 = 24.657;
const STEP: f64 = 0.001;
fn strength(exp: fn(f64) -> f64, distance: f64) -> Read<f64> {
    finite(0.016 * (distance + 1. - exp(-distance * std::f64::consts::E / 0.33)))
}
fn spring(hz: f64, trig: SinCos) -> Read<Spring> {
    Spring::read(
        &obj([
            ("mass", number(1.)),
            ("stiffness", number(hz * hz)),
            ("damping", number(2. * 0.98 * hz)),
        ]),
        trig,
    )
}
fn first(holds: impl Fn(f64) -> Read<bool>) -> Read<Option<f64>> {
    for i in 1..=5000 {
        let t = f64::from(i) * STEP;
        if holds(t)? {
            return Ok(Some(t));
        }
    }
    Ok(None)
}

fn distance(length: f64, velocity: f64, pulled: Option<f64>, math: Math) -> Read<Series> {
    if length <= 0. {
        return Err(INVALID.into());
    }
    let s = spring(FREQUENCY, math.trig)?;
    let speed = if pulled.is_some() {
        0.
    } else {
        finite(velocity * 13. / length)?
    };
    let falling = |t| s.simulation(pulled.unwrap_or_default(), speed, t, math.exp);
    // At full extension restart with zero speed. Near the edge the
    // last eight pixels may move at a fixed 200 pixels per second.
    let full = first(|t| Ok(falling(t)? > 1.))?;
    let sprung = |t| match full {
        Some(at) if t >= at => s.simulation(1., 0., t - at, math.exp),
        _ => falling(t),
    };
    let slow = 200. / length;
    let straight = first(|t| {
        let now = sprung(t)?;
        let back = (now - sprung(t + STEP)?) / STEP;
        Ok(back > 0. && back <= slow && now < 8. / length)
    })?;
    let tail = straight.map(|t| sprung(t).map(|n| (t, n))).transpose()?;
    sample(
        |t| {
            strength(
                math.exp,
                match tail {
                    Some((at, last)) if t >= at => (last - slow * (t - at)).max(0.),
                    _ => sprung(t)?,
                },
            )
        },
        0.,
        5e-5,
        None,
    )
}

pub(super) fn filter(axis: &str, n: f64) -> Read<F> {
    let p = point(axis, n)?;
    let operation = obj([
        ("kind", text("edgeStretch")),
        ("x", p.at("x").clone()),
        ("y", p.at("y").clone()),
    ]);
    Ok(obj([
        ("kind", text("filters")),
        ("operations", F::List(vec![operation])),
    ]))
}
pub(super) fn stretch(v: &F, math: Math) -> Read<F> {
    let (axis, sign) = edge(v)?;
    let velocity = get(v, "velocity")?;
    let pulled = v.field("pulled").map(scalar).transpose()?;
    let path = match v.string("moves") {
        Some("distance") => distance(get(v, "length")?, velocity, pulled, math)?,
        Some("strength") => {
            let (per, most) = if pulled.is_some() {
                (6000., 0.5)
            } else {
                (3000., 1.25)
            };
            let speed = (velocity / per).clamp(-most, most) * 0.8;
            let away = strength(math.exp, pulled.unwrap_or_default())?;
            let s = spring(FREQUENCY * 0.8, math.trig)?;
            sample(
                |t| Ok(s.simulation(away, speed, t, math.exp)?.clamp(-1., 1.)),
                0.,
                5e-5,
                None,
            )?
        }
        _ => return Err(INVALID.into()),
    };
    let track = obj([
        ("property", text("filter")),
        ("keyframes", path.values(|n| filter(axis, sign * n))?),
    ]);
    Ok(obj([
        ("timing", timing(path.ms, "none")),
        ("tracks", F::List(vec![track])),
    ]))
}

// A held pinch keeps the softened zoom. On release the host supplies
// the platform timing for the return to the nearest zoom limit.
pub(super) fn pinch(v: &F) -> Read<F> {
    let positive = |n: f64| {
        if n > 0. {
            Ok(n)
        } else {
            Err("A motion value is not known: scale")
        }
    };
    let scale = positive(get(v, "scale")?)?;
    let drawn = positive(default(v, "drawn", 1.)?)?;
    let low = get(v, "smallest")?;
    let high = get(v, "largest")?;
    let bounces = yes(v, "bounces");
    let shown = if scale > high {
        if bounces {
            high * (2. - high / scale)
        } else {
            high
        }
    } else if scale < low {
        if bounces {
            low / (2. - scale / low)
        } else {
            low
        }
    } else {
        scale
    };
    let goal = if yes(v, "isHeld") {
        shown
    } else {
        shown.max(low).min(high)
    };
    Ok(obj([
        ("shown", number(finite(shown)?)),
        ("goal", number(finite(goal)?)),
        (
            "frames",
            F::List(vec![
                frame(0., finite(shown / drawn)?),
                frame(1., finite(goal / drawn)?),
            ]),
        ),
    ]))
}
