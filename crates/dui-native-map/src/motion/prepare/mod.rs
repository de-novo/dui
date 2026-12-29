//! Prepare model values from numeric motion facts. Plans refer to SDK
//! objects by input index so callbacks and shared objects stay on the host.
use super::{F, Read, gap, number, numbers, numeric, table, text};
use serde::Deserialize;
pub(super) mod android;
mod bodies;
mod clocks;
pub(in crate::motion) mod effects;
mod geometry;
mod layers;
mod level;
mod overlay;
mod scene;
mod sequence;
mod tracks;

const INVALID: &str = "The movement needs finite numbers";
const LIMIT: &str = "The movement needs too many samples";
const MAX: usize = 65_536;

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
fn list(v: &F) -> Read<&[F]> {
    match v {
        F::List(values) if values.len() <= MAX => Ok(values),
        F::List(_) => Err(LIMIT.into()),
        F::Null | F::Bool(_) | F::Text(_) | F::Number(_) | F::Record(_) => {
            Err("The keyframes are not known".into())
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Scene,
    NamedTransition,
    GlyphRanges,
    BuilderEnd,
    RouteFollow,
    SharedFit,
    TimingOptions,
    ProgressClip,
    Previous,
    Mark,
    Steps,
    Flip,
    Fade,
    Covering,
    OverlayCut,
    Raised,
    Extent,
    Takeover,
    Current,
    Veil,
    Gap,
    Trace,
    Part,
    Track,
    Pivot,
    Point,
    Slide,
    Offsets,
    Durations,
    VectorClock,
    Color,
    VectorInput,
    VectorBase,
    Resource,
    Complex,
    Placed,
    Added,
    Pile,
    Group,
    Ends,
}
impl Action {
    pub(super) fn read(self, v: &F) -> Read<F> {
        match self {
            Self::TimingOptions => scene::options(v),
            Self::Scene => scene::read(v),
            Self::NamedTransition => scene::named(v),
            Self::GlyphRanges => scene::glyphs(v),
            Self::BuilderEnd => scene::builder(v),
            Self::RouteFollow => scene::route(v),
            Self::SharedFit => scene::fit(v),
            Self::ProgressClip => level::clip(v),
            Self::Previous => sequence::previous(v),
            Self::Mark => sequence::mark(v),
            Self::Steps => bodies::steps(v),
            Self::Flip => Ok(effects::flip(v)),
            Self::Fade => effects::fade(v),
            Self::Covering => Ok(effects::covering()),
            Self::OverlayCut => overlay::cut(v),
            Self::Raised => Ok(overlay::raised(v)),
            Self::Extent => overlay::extent(v),
            Self::Takeover => overlay::takeover(v),
            Self::Current => Ok(overlay::current(v)),
            Self::Veil => effects::veil(v),
            Self::Gap => Ok(text(&gap(
                v.string("key").unwrap_or_default(),
                v.string("detail").unwrap_or_default(),
            ))),
            Self::Trace => bodies::trace(v),
            Self::Part => tracks::part(v),
            Self::Track => tracks::track(v),
            Self::Pivot => tracks::pivot(v),
            Self::Point => geometry::point(v.at("value"), yes(v, "rtl")),
            Self::Slide => geometry::slide(v),
            Self::Offsets => clocks::offsets(v),
            Self::Durations => clocks::durations(v),
            Self::VectorClock => clocks::vector(v),
            Self::Color => android::color(v),
            Self::VectorBase => android::base(v),
            Self::VectorInput => android::input(v),
            Self::Resource => android::resource(v),
            Self::Complex => android::complex(get(v, "value")?, get(v, "scale")?).map(number),
            Self::Placed => layers::placed(v),
            Self::Added => layers::added(v),
            Self::Pile => layers::repeat(v, false),
            Self::Group => layers::repeat(v, true),
            Self::Ends => layers::ends(v),
        }
    }
}
#[cfg(test)]
mod tests;
