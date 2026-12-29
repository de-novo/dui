//! Numeric motion solvers. The host owns SDK objects, callbacks and source
//! locations. The solvers accept only observed quantities and rule data.
use super::{F, Read, gap, number, numbers, numeric, text};
use serde::Deserialize;
mod clocks;
mod flip;
mod glass;
mod path;
mod rounds;
mod rows;
pub(in crate::motion) mod sample;
mod splines;
mod spring;
mod zoom;

const INVALID: &str = "The movement needs finite numbers";
const LIMIT: &str = "The movement needs too many samples";
// Bound previously open-ended work. Reject a whole movement rather than
// downsampling, changing its step size or returning a partial trajectory.
const MAX_ROWS: usize = 1_048_576;
const MAX_FRAMES: usize = 65_536;
fn finite(n: f64) -> Read<f64> {
    n.is_finite().then_some(n).ok_or_else(|| INVALID.into())
}
fn scalar(v: &F) -> Read<f64> {
    finite(v.number().ok_or(INVALID)?)
}
fn get(v: &F, k: &str) -> Read<f64> {
    scalar(v.at(k))
}
fn default(v: &F, k: &str, n: f64) -> Read<f64> {
    v.field(k).map(scalar).unwrap_or(Ok(n))
}
fn yes(v: &F, k: &str) -> bool {
    v.at(k) == &F::Bool(true)
}
fn length(x: f64, y: f64) -> f64 {
    let scale = x.abs().max(y.abs());
    if scale == 0. {
        return 0.;
    }
    ((x / scale).powi(2) + (y / scale).powi(2)).sqrt() * scale
}
fn frame(offset: f64, value: f64) -> F {
    F::object([("offset", number(offset)), ("value", number(value))])
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Solver {
    Sample(sample::Action),
    Zoom,
    Flip,
    Frequency,
    Settle,
    Spring,
    At,
    Creeps,
    Resting,
    Reach,
    Started,
    Resume,
    Decay,
    Fling,
    Pattern,
    Cubic,
    Along,
    Layer,
    Rounds,
    GlassPairs,
    GlassSamples,
    GeometryPath,
    Thin,
    Smooth,
    Segment,
}
pub type SinCos = fn(f64) -> (f64, f64);
impl Solver {
    pub(super) fn read(self, v: &F) -> Read<F> {
        self.solve(v, f64::sin_cos)
    }

    /// The native converter uses Rust's sine and cosine. A host with its own
    /// numeric ABI can preserve that pair's rounding for sampled trajectories.
    pub fn solve(self, v: &F, sin_cos: SinCos) -> Read<F> {
        match self {
            Self::Sample(action) => action.run(v, sin_cos, f64::exp, f64::ln),
            Self::Zoom => zoom::run(v, sin_cos),
            Self::Flip => flip::run(v, sin_cos),
            Self::Frequency => clocks::frequency(v).map(number),
            Self::Settle => clocks::settle(v),
            Self::Spring => clocks::spring(v),
            Self::Decay => clocks::friction(v, false),
            Self::Fling => clocks::friction(v, true),
            Self::At => spring::at(v, sin_cos),
            Self::Creeps => spring::creeps(v),
            Self::Resting => spring::resting(v, sin_cos).map(number),
            Self::Reach => spring::reach(v, sin_cos).map(number),
            Self::Started => spring::started(v, sin_cos),
            Self::Resume => spring::resume(v, sin_cos),
            Self::Pattern => path::pattern(v),
            Self::Cubic => path::cubic(v),
            Self::Along => path::along(v),
            Self::Layer => path::layer(v),
            Self::Rounds => rounds::cut(v),
            Self::GlassPairs => glass::pairs(v),
            Self::GlassSamples => glass::sample(v),
            Self::GeometryPath => path::geometry(v),
            Self::Thin => rows::indices(v),
            Self::Smooth => splines::smooth(v),
            Self::Segment => splines::segment(v),
        }
    }
}
#[cfg(test)]
mod tests;
