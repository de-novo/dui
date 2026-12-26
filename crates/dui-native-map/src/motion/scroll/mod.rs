//! Resolve a scroll view's resting place, scrollers and movement. The host
//! retains the actual child views, identifiers and timeline phase values.
use super::{F, Read, arguments, curves, gap, number, prepare, rule, text};
use serde::Deserialize;

mod effects;
mod places;
mod position;
mod timeline;
mod views;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Indicators,
    Scrollers,
    Position,
    Move,
    Transition,
    Overscroll,
}

impl Action {
    pub(super) fn read(self, input: &F) -> Read<F> {
        match self {
            Self::Indicators => views::indicators(input),
            Self::Scrollers => views::scrollers(input),
            Self::Position => Ok(position::plan(input).unwrap_or(F::Null)),
            Self::Move => places::movement(input),
            Self::Transition => timeline::transition(input),
            Self::Overscroll => effects::plan(input),
        }
    }
}

fn pair(name: &str, value: F) -> F {
    F::List(vec![text(name), value])
}

fn last(v: &F) -> Option<&str> {
    v.text()?.rsplit('.').next()
}

fn axis(v: &F) -> Option<&'static str> {
    match v.field("axis").map(F::text) {
        None | Some(Some("vertical")) => Some("y"),
        Some(Some("horizontal")) => Some("x"),
        _ => None,
    }
}

fn timing(ms: f64) -> F {
    F::object([("durationMs", number(ms)), ("fill", text("both"))])
}

#[cfg(test)]
mod tests;
