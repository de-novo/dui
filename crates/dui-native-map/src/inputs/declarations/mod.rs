//! Resolve values and combinations of style declarations independently of
//! host objects. Source attachment and SDK callbacks stay with the caller.
use super::{F, shapes};
use serde::Deserialize;

mod catalog;
mod compound;
mod groups;
mod projection;
mod rejected;
mod shadows;
mod sources;
mod typed;
mod values;
mod winners;
mod write;

pub use typed::AREA;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Bind,
    Missed,
    Finish,
    Properties,
    Sources,
    Write,
    Gap,
    Rejected,
    Group,
    Value,
    Context,
    Winners,
    Inventory,
    Mirror,
}

impl Action {
    pub fn read(self, input: &F) -> Option<F> {
        match self {
            Self::Bind => compound::bind(input),
            Self::Missed => compound::missed(input),
            Self::Finish => compound::finish(input),
            Self::Properties => catalog::properties(input.text()?),
            Self::Sources => sources::plan(input),
            Self::Write => write::convert(input),
            Self::Gap => catalog::gap(input.text()?),
            Self::Rejected => rejected::plan(input),
            Self::Group => write::group(input),
            Self::Value => values::convert(input),
            Self::Context => winners::context(input),
            Self::Winners => winners::select(input, false),
            Self::Inventory => winners::select(input, true),
            Self::Mirror => winners::mirror(input),
        }
    }
}

pub(crate) fn defining_rule(input: &str) -> Option<&'static crate::foundation::rules::Rule> {
    catalog::lookup(input)
}

fn position(index: usize) -> Option<F> {
    Some(F::numeric(f64::from(u32::try_from(index).ok()?)))
}
fn text(s: &str) -> F {
    F::Text(s.to_owned())
}
fn yes(v: &F, key: &str) -> bool {
    v.at(key) == &F::Bool(true)
}
fn number(v: &F) -> Option<f64> {
    v.number().filter(|x| x.is_finite())
}
fn only(v: &F, keys: &[&str]) -> Option<()> {
    (v.is_object()
        && v.pairs()
            .iter()
            .all(|(key, _)| keys.contains(&key.as_str())))
    .then_some(())
}
fn length(n: f64, unit: &str) -> F {
    F::object([("value", F::numeric(n)), ("unit", text(unit))])
}
fn pair(x: F, y: F) -> F {
    F::object([("x", x), ("y", y)])
}
fn transform(ops: Vec<F>) -> F {
    F::object([("kind", text("transforms")), ("operations", F::List(ops))])
}
fn scale(x: f64, y: f64) -> F {
    F::object([("scale", pair(F::numeric(x), F::numeric(y)))])
}
#[cfg(test)]
mod tests;
