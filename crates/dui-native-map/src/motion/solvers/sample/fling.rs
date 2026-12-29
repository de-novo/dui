//! Compose snap flings. Read the decay at actual display ticks, including
//! the velocity at the first tick past the cut, then spring from that place.
use super::*;

fn tick(v: &F) -> Read<f64> {
    let step = get(v, "frameMs")?;
    if step <= 0. {
        return Err("The frame interval must be positive".into());
    }
    Ok(step)
}
pub(super) fn round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1. } else { floor }
}

// Whole-pixel layouts retain a half-pixel of unconsumed scroll, including
// at the handoff from the approach to the spring.
fn show(whole: bool, shown: &mut f64, place: f64) -> Read<f64> {
    if !whole {
        return finite(place);
    }
    let pending = finite(place - *shown)?;
    if pending.abs() > 0.5 {
        *shown = finite(*shown + round(pending))?;
    }
    Ok(*shown)
}

struct Decay {
    distance: f64,
    curve: Curve,
}
enum Curve {
    Exponential(f64),
    Points(f64, Vec<[f64; 2]>),
}
impl Decay {
    fn read(v: &F) -> Read<Self> {
        let timing = v.at("timing");
        let easing = timing.at("easing");
        let distance = get(v, "distance")?;
        let curve = match easing.string("kind") {
            Some("decay") => Curve::Exponential(get(easing, "rate")?),
            Some("points") => {
                let duration = get(timing, "durationMs")?;
                if duration <= 0. {
                    return Err(gap("noDuration", ""));
                }
                let points = easing
                    .at("points")
                    .items()
                    .iter()
                    .map(|p| Ok([get(p, "input")?, get(p, "output")?]))
                    .collect::<Read<Vec<_>>>()?;
                if points.len() < 2 || points.windows(2).any(|w| w[0][0] > w[1][0]) {
                    return Err(INVALID.into());
                }
                Curve::Points(duration, points)
            }
            _ => return Err(INVALID.into()),
        };
        Ok(Self { distance, curve })
    }
    fn at(&self, ms: f64, exp: fn(f64) -> f64) -> Read<(f64, f64)> {
        let d = self.distance;
        match &self.curve {
            Curve::Exponential(rate) => {
                let left = exp(-rate * ms / 1000.);
                Ok((finite(d * (1. - left))?, finite(d * rate * left)?))
            }
            Curve::Points(duration, points) => {
                let share = ms / duration;
                if share >= 1. {
                    return Ok((d, 0.));
                }
                let i = points.partition_point(|p| p[0] <= share);
                if i == 0 || i == points.len() {
                    return Err(INVALID.into());
                }
                let [x, y] = points[i - 1];
                let [next, to] = points[i];
                let slope = finite((to - y) / (next - x))?;
                Ok((
                    finite(d * (y + (share - x) * slope))?,
                    finite(d * slope * 1000. / duration)?,
                ))
            }
        }
    }
}

fn offset(v: &F, shown: f64, speed: f64) -> Read<f64> {
    let (mut lower, mut upper) = (f64::NEG_INFINITY, f64::INFINITY);
    for point in v.at("points").items() {
        let delta = finite(scalar(point)? - shown)?;
        if delta <= 0. {
            lower = lower.max(delta);
        }
        if delta >= 0. {
            upper = upper.min(delta);
        }
    }
    let slow = speed.abs() < get(v, "minFlingDp")? * get(v, "density")?;
    let ahead = if slow {
        upper.abs() <= lower.abs()
    } else {
        speed > 0.
    };
    let chosen = if ahead { upper } else { lower };
    Ok(if chosen.is_finite() { chosen } else { 0. })
}

pub(super) fn approach(v: &F, exp: fn(f64) -> f64) -> Read<F> {
    let step = tick(v)?;
    let from = get(v, "from")?;
    let whole = yes(v, "whole");
    let mut held = round(from);
    let mut frames = vec![numbers([0., from])];
    let (mut ms, mut place, mut shown, mut speed) = (0., from, from, get(v, "velocity")?);
    if speed != 0. {
        let distance = get(v.at("decay"), "distance")?;
        let short = if v.has("pages") {
            destinations::short(v, distance)?
        } else if v.has("short") {
            get(v, "short")?
        } else {
            (distance.abs() - get(v, "itemSize")?.trunc()).max(0.) * distance.signum()
        };
        if short != 0. {
            let decay = Decay::read(v.at("decay"))?;
            loop {
                if frames.len() >= MAX_FRAMES {
                    return Err(LIMIT.into());
                }
                ms = finite(ms + step)?;
                let (at, velocity) = decay.at(ms, exp)?;
                let cut = at.abs() >= short.abs();
                place = finite(from + if cut { short } else { at })?;
                shown = show(whole, &mut held, place)?;
                frames.push(numbers([ms, shown]));
                if cut {
                    speed = velocity;
                    break;
                }
            }
        }
    }
    let mut result = obj([
        ("ms", number(ms)),
        ("place", number(place)),
        ("shown", number(shown)),
        ("speed", number(speed)),
        ("held", number(held)),
        ("frames", F::List(frames)),
    ]);
    if v.has("pages") {
        result.put(
            "distance",
            number(finite(destinations::bound(v, shown, speed)?)?),
        );
    } else if !yes(v, "pager") {
        result.put("distance", number(offset(v, shown, speed)?));
    }
    Ok(result)
}

pub(super) fn snap(v: &F, trig: SinCos) -> Read<F> {
    let step = tick(v)?;
    let (distance, place) = (get(v, "distance")?, get(v, "place")?);
    if distance == 0. {
        return Ok(F::List(vec![]));
    }
    let speed = finite(get(v, "speed")? / distance)?;
    let mut spec = v.clone();
    spec.assign("frames", None);
    spec.put("speed", number(speed));
    let end = 1000. * spring::reach(&spec, trig)?;
    let s = Spring::read(v.at("spring"), trig)?;
    let start = get(v, "ms")?;
    let mut held = default(v, "held", place)?;
    let mut frames = vec![];
    let mut ms = step;
    for _ in 0..MAX_FRAMES {
        let share = if ms >= end {
            1.
        } else {
            1. + s.state(-1., speed, ms / 1000.)?[0]
        };
        let shown = show(yes(v, "whole"), &mut held, place + distance * share.min(1.))?;
        frames.push(numbers([finite(start + ms)?, shown]));
        if share >= 1. {
            if let Some(approach) = v.field("frames") {
                // Finish in the same request so sampled spring rows never
                // cross the host boundary twice.
                let mut all = approach.items().to_vec();
                all.append(&mut frames);
                return framed(&obj([("frames", F::List(all))]));
            }
            return Ok(F::List(frames));
        }
        ms = finite(ms + step)?;
    }
    Err(LIMIT.into())
}

pub(super) fn decay_to(v: &F, exp: fn(f64) -> f64) -> Read<F> {
    let (from, to, step) = (get(v, "from")?, get(v, "to")?, tick(v)?);
    let decay = Decay::read(v.at("decay"))?;
    let mut frames = vec![[0., from]];
    let mut ms = step;
    for _ in 1..MAX_FRAMES {
        let place = finite(from + decay.at(ms, exp)?.0)?;
        let passes = if to > from { place >= to } else { place <= to };
        frames.push([ms, if passes { to } else { place }]);
        if passes {
            return finish(frames);
        }
        ms = finite(ms + step)?;
    }
    Err(LIMIT.into())
}

fn finish(mut frames: Vec<[f64; 2]>) -> Read<F> {
    if frames.len() > MAX_FRAMES {
        return Err(LIMIT.into());
    }
    let ms = frames.last().ok_or(INVALID)?[0];
    if frames.len() == 1 {
        frames.push(frames[0]);
    }
    let frames = frames
        .into_iter()
        .enumerate()
        .map(|(i, [t, n])| frame(if ms == 0. { i.min(1) as f64 } else { t / ms }, n))
        .collect();
    Ok(obj([
        ("timing", timing(ms, "both")),
        ("frames", F::List(frames)),
    ]))
}
pub(super) fn framed(v: &F) -> Read<F> {
    let pairs = v
        .at("frames")
        .items()
        .iter()
        .map(|f| {
            let [ms, n] = f.items() else {
                return Err(INVALID.into());
            };
            Ok([scalar(ms)?, scalar(n)?])
        })
        .collect::<Read<Vec<_>>>()?;
    finish(pairs)
}

// Compose's SharedContentState starts at the goal with the incoming
// velocity. It must first leave the visibility band and then return.
pub(super) fn momentum(v: &F, trig: SinCos) -> Read<F> {
    let speed = get(v, "speed")?;
    let step = tick(v)?;
    if speed == 0. {
        return finish(vec![[0., 0.]]);
    }
    let stiffness = get(v, "stiffness")?;
    let damping = 2. * get(v, "dampingRatio")? * stiffness.sqrt();
    let s = Spring::read(
        &obj([
            ("mass", number(1.)),
            ("stiffness", number(stiffness)),
            ("damping", number(damping)),
        ]),
        trig,
    )?;
    let near = get(v, "threshold")?;
    let mut left = false;
    let mut seconds = 0.;
    let end = loop {
        seconds += 1e-4;
        let away = s.state(0., speed, seconds)?[0].abs();
        left |= away >= near;
        if left && away < near {
            break (seconds * 1000.).floor();
        }
        if seconds > 60. {
            return Err("The spring of the handed speed does not come to rest".into());
        }
    };
    let mut frames = vec![];
    let mut ms = 0.;
    for _ in 0..MAX_FRAMES {
        if ms >= end {
            frames.push([ms, 0.]);
            return finish(frames);
        }
        frames.push([ms, s.state(0., speed, ms / 1000.)?[0]]);
        ms = finite(ms + step)?;
    }
    Err(LIMIT.into())
}

// SharedContentState checks both observations before resolving either
// constant. Keep that error order when reading them in a single request.
pub(super) fn shared_momentum(v: &F, trig: SinCos) -> Read<F> {
    let velocity = v.field("velocity").ok_or_else(|| gap("flingSpeed", ""))?;
    let tick = v
        .field("frameMs")
        .ok_or_else(|| gap("The frames of the screen are not given as `frameMs`", ""))?;
    let platform = v.string("platform").unwrap_or_default();
    let speed = numeric(platform, velocity, "velocity")?;
    let ms = numeric(platform, tick, "frameMs")?;
    let mut inputs = v.clone();
    inputs.put("speed", number(finite(speed)?));
    inputs.put("frameMs", number(finite(ms)?));
    momentum(&inputs, trig)
}
