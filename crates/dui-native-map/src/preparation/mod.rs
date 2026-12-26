//! Turn observed widget and SDK values into writes or references to
//! original host objects. No locale, source or callback is synthesized here.
use crate::{FactValue as F, foundation::number::js_text};
use serde::Deserialize;
mod clocks;
mod dates;
mod formats;
mod language;
mod shapes;
mod symbols;
mod widgets;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Pieces,
    Runs,
    Output,
    Steps,
    EvenTicks,
    StepTicks,
    FormatRows,
    FormatFacts,
    FormatWord,
    Pattern,
    Clock,
    Elapsed,
    Digits,
    Language,
    LocaleNames,
    ClockFormat,
    Word,
    WordSlots,
    Clear,
    Insets,
    Shape,
    Corners,
    Container,
    Capsule,
    Symbol,
    Messages,
    Allowed,
    Timer,
}
impl Action {
    pub fn read(self, v: &F) -> Option<F> {
        match self {
            Self::Pieces => widgets::inline(v, true),
            Self::Runs => widgets::inline(v, false),
            Self::Output => widgets::output(v),
            Self::Steps => widgets::steps(v),
            Self::EvenTicks => widgets::ticks(v, true),
            Self::StepTicks => widgets::ticks(v, false),
            Self::FormatRows => formats::rows(v),
            Self::FormatFacts => formats::facts(v, false),
            Self::FormatWord => formats::facts(v, true),
            Self::Pattern => clocks::pattern(v),
            Self::Clock => clocks::select(v),
            Self::Elapsed => clocks::elapsed(v),
            Self::Digits => clocks::digits(v),
            Self::Language => language::resolve(v),
            Self::LocaleNames => language::names(v),
            Self::ClockFormat => language::clock(v.text()?),
            Self::Word => language::word(v),
            Self::WordSlots => language::slots(v),
            Self::Clear => shapes::clear(v),
            Self::Insets => shapes::insets(v),
            Self::Shape => shapes::shape(v),
            Self::Corners => shapes::corners(v),
            Self::Container => shapes::container(v),
            Self::Capsule => shapes::capsule(v),
            Self::Symbol => symbols::configuration(v),
            Self::Messages => dates::messages(v),
            Self::Allowed => dates::allowed(v),
            Self::Timer => dates::timer(v),
        }
    }
}

fn flag(v: &F, key: &str) -> bool {
    v.at(key) == &F::Bool(true)
}
fn text(s: &str) -> F {
    F::Text(s.to_owned())
}
fn num(x: f64) -> F {
    F::numeric(x)
}
fn index(at: usize) -> Option<F> {
    Some(num(f64::from(u32::try_from(at).ok()?)))
}
fn last(s: &str) -> &str {
    s.rsplit('.').next().unwrap_or(s)
}
fn node(v: &F) -> bool {
    v.string("type").is_some()
}
fn list(v: &F) -> &[F] {
    match v {
        F::Null => &[],
        F::List(items) => items,
        F::Bool(_) | F::Number(_) | F::Text(_) | F::Record(_) => std::slice::from_ref(v),
    }
}
fn slot(v: F) -> F {
    F::List(vec![v])
}
fn merge(out: &mut F, rest: &F) {
    for (k, v) in rest.pairs() {
        out.put(k, v.clone());
    }
}
fn holding(pairs: &[(&str, bool)]) -> F {
    let mut out = F::object([]);
    for &(key, yes) in pairs {
        if yes {
            out.put(key, num(1.));
        }
    }
    out
}
fn writes(slots: F, numbers: F) -> F {
    F::object([("slots", slots), ("numbers", numbers)])
}

#[cfg(test)]
mod tests;
