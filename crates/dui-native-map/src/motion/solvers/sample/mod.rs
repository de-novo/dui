//! Sample whole movements in one pass, in seconds internally and milliseconds
//! on the model timeline. Keep the platform's rest tests and interpolation order.
use super::{
    F, INVALID, LIMIT, MAX_FRAMES, MAX_ROWS, Read, SinCos, default, finite, frame, gap, get,
    number, numbers, numeric, rows, scalar, spring, text, yes,
};
use serde::Deserialize;
use spring::Spring;
mod bars;
mod destinations;
mod edges;
mod fling;
mod glow;
mod release;
mod simulation;
#[cfg(test)]
mod tests;

const STEP_MS: f64 = 1000. / 480.;
const LONGEST_MS: f64 = 20_000.;
const NO_REST: &str = "The movement of the simulation does not come to rest";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Simulate,
    Samples,
    Stretch,
    Filter,
    Glow,
    Bar,
    Bounce,
    Pinch,
    Momentum,
    SharedMomentum,
    Anchor,
    Release,
    ClampedEnd,
    PlatformPhysics,
    Approach,
    Snap,
    Framed,
    DecayTo,
}

#[derive(Clone, Copy)]
struct Math {
    trig: SinCos,
    exp: fn(f64) -> f64,
    log: fn(f64) -> f64,
}

impl Action {
    pub fn run(self, v: &F, trig: SinCos, exp: fn(f64) -> f64, log: fn(f64) -> f64) -> Read<F> {
        self.run_with_power(v, trig, exp, log, f64::powf)
    }

    pub fn run_with_power(
        self,
        v: &F,
        trig: SinCos,
        exp: fn(f64) -> f64,
        log: fn(f64) -> f64,
        pow: fn(f64, f64) -> f64,
    ) -> Read<F> {
        let math = Math { trig, exp, log };
        match self {
            Self::Simulate => simulation::run(v, math),
            Self::Samples => custom(v),
            Self::Stretch => edges::stretch(v, math),
            Self::Filter => edges::filter(v.string("axis").ok_or(INVALID)?, get(v, "strength")?),
            Self::Glow => glow::run(v),
            Self::Bar => bars::run(v, math),
            Self::Pinch => edges::pinch(v),
            Self::Momentum => fling::momentum(v, trig),
            Self::SharedMomentum => fling::shared_momentum(v, trig),
            Self::Bounce => edges::bounce(v, exp),
            Self::Anchor => destinations::anchor(v),
            Self::Release => release::plan(v),
            Self::ClampedEnd => release::end(v, pow),
            Self::PlatformPhysics => release::platform(v),
            Self::Approach => fling::approach(v, exp),
            Self::Snap => fling::snap(v, trig),
            Self::Framed => fling::framed(v),
            Self::DecayTo => fling::decay_to(v, exp),
        }
    }
}

fn obj<const N: usize>(fields: [(&str, F); N]) -> F {
    F::object(fields)
}
fn timing(duration: f64, fill: &str) -> F {
    obj([("durationMs", number(duration)), ("fill", text(fill))])
}

struct Series {
    ms: f64,
    frames: Vec<[f64; 2]>,
}
impl Series {
    fn still(value: f64) -> Self {
        Self {
            ms: 0.,
            frames: vec![[0., value], [1., value]],
        }
    }
    fn values(&self, map: impl Fn(f64) -> Read<F>) -> Read<F> {
        self.frames
            .iter()
            .map(|&[offset, value]| Ok(obj([("offset", number(offset)), ("value", map(value)?)])))
            .collect::<Read<Vec<_>>>()
            .map(F::List)
    }
    fn raw(self) -> F {
        obj([
            ("timing", obj([("durationMs", number(self.ms))])),
            (
                "frames",
                F::List(self.frames.into_iter().map(|[o, n]| frame(o, n)).collect()),
            ),
        ])
    }
}

// Until an explicit stop, retain the pre-snap value at that instant.
// Otherwise the last excursion outside the rest band decides duration.
fn sample(at: impl Fn(f64) -> Read<f64>, end: f64, rest: f64, done: Option<f64>) -> Read<Series> {
    let mut points = Vec::new();
    let mut moving = 0;
    let limit = done.map_or(LONGEST_MS, |t| t * 1000.);
    if !(0.0..=LONGEST_MS).contains(&limit) || !end.is_finite() {
        return Err(NO_REST.into());
    }
    for step in 0..MAX_ROWS {
        let ms = step as f64 * STEP_MS;
        if ms > limit || (done.is_some() && ms == limit) {
            break;
        }
        let value = finite(at(ms / 1000.)?)?;
        points.push([ms, value]);
        if (value - end).abs() > rest {
            moving = step + 1;
        }
    }
    let (ms, last) = if let Some(t) = done {
        (limit, finite(at(t)?)?)
    } else {
        points.truncate(moving);
        (moving as f64 * STEP_MS, end)
    };
    if ms > LONGEST_MS {
        return Err(NO_REST.into());
    }
    if ms == 0. {
        return Ok(Series::still(end));
    }
    points.push([ms, last]);
    let kept = rows::keep(points.len(), rest, |i, a, b| {
        let [start, from] = points[a];
        let [stop, to] = points[b];
        let [time, value] = points[i];
        (value - (from + (to - from) * (time - start) / (stop - start))).abs()
    })?;
    let mut frames: Vec<_> = kept
        .into_iter()
        .map(|i| [points[i][0] / ms, points[i][1]])
        .collect();
    if (last - end).abs() > 1e-9 {
        frames.push([1., end]);
    }
    Ok(Series { ms, frames })
}

fn custom(v: &F) -> Read<F> {
    let samples = v.at("samples").items();
    if samples.len() > MAX_FRAMES {
        return Err(LIMIT.into());
    }
    let unit = get(v, "unit")?;
    let platform = v.string("platform").unwrap_or_default();
    let pairs = samples
        .iter()
        .map(|row| {
            let [time, share, ..] = row.items() else {
                return Err(INVALID.into());
            };
            Ok([
                finite(numeric(platform, time, "time")? * unit)?,
                finite(numeric(platform, share, "share")?)?,
            ])
        })
        .collect::<Read<Vec<_>>>()?;
    let [ms, last] = pairs
        .last()
        .copied()
        .filter(|p| p[0] > 0.)
        .ok_or_else(|| gap("noDuration", ""))?;
    if pairs[0][0] != 0. || pairs.windows(2).any(|p| p[1][0] <= p[0][0]) {
        return Err("The samples do not begin at 0 or are not in the order of time".into());
    }
    let point = |a, b| obj([("input", number(a)), ("output", number(b))]);
    let mut points: Vec<_> = pairs.into_iter().map(|[t, n]| point(t / ms, n)).collect();
    if last != 1. {
        points.push(point(1., 1.));
    }
    let curve = obj([("kind", text("points")), ("points", F::List(points))]);
    Ok(obj([(
        "timing",
        obj([("durationMs", number(ms)), ("easing", curve)]),
    )]))
}

// SDK constants may denote positive infinity. Keep that distinction until
// the chosen solver checks whether its own inputs have to be finite.
fn observation(v: &F, name: &str) -> Read<f64> {
    if v.string(name) == Some("infinite") {
        Ok(f64::INFINITY)
    } else {
        get(v, name)
    }
}
