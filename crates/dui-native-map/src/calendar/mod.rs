//! Calendar preparation from explicit UTC instants, locale facts and rule data.
//! The host alone constructs dates, resolves zones and formats localized words.
use crate::{FactValue as F, foundation::number::js_text};
use serde::Deserialize;

mod display;
mod grid;
mod locale;
mod presentation;
mod requests;
mod source;
mod values;
mod wheel_text;
mod wheels;

const DAY: f64 = 86_400_000.0;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Named,
    Written,
    Weekdays,
    WeekStart,
    EnteredDate,
    DateInput,
    Readers,
    Start,
    TimerRequests,
    ClosedMonths,
    WeekNames,
    EnteredTexts,
    ClockRequest,
    ClockText,
    EntryRequest,

    WheelRules,
    WheelText,
    YearText,
    Places,
    Following,
    Scalar,
    End,
    Days,
    Around,
    Week,
    Decorations,
    Closed,
    Years,
    Wheels,
    Numbers,
    Rule,
    Display,
    Range,
    Shown,
    Skeleton,
    Clock,
    Duration,
    Parts,
    Fields,
    Entry,
}

impl Action {
    pub fn read(self, v: &F) -> Option<F> {
        match self {
            Self::Named => wheels::named(v),
            Self::Written => locale::written(v),
            Self::Weekdays => locale::weekdays(v),
            Self::WeekStart => Some(num(v.number()? % 7.)),
            Self::EnteredDate => locale::entered(v),
            Self::DateInput => source::input(v),
            Self::Readers => Some(requests::readers()),
            Self::Start => requests::start(v),
            Self::TimerRequests => requests::timer(v),
            Self::ClosedMonths => requests::closed(v),
            Self::WeekNames => requests::names(v),
            Self::EnteredTexts => source::entered_texts(v),
            Self::ClockRequest => source::clock_request(v),
            Self::ClockText => source::clock_text(v),
            Self::EntryRequest => source::entry_request(v),

            Self::WheelRules => wheels::rules(v),
            Self::WheelText => wheel_text::present(v),
            Self::YearText => wheel_text::year(v),
            Self::Places => wheel_text::places(v),
            Self::Following => grid::following(v),
            Self::Scalar => values::read(v),
            Self::End => values::end(v),
            Self::Days => grid::days(v),
            Self::Around => grid::around(v),
            Self::Week => grid::week(v),
            Self::Decorations => grid::decorations(v),
            Self::Closed => grid::closed(v),
            Self::Years => grid::years(v),
            Self::Wheels => wheels::columns(v),
            Self::Numbers => wheels::numbers(v),
            Self::Display => display::plan(v),
            Self::Rule => presentation::rule(v),
            Self::Range => presentation::range(v),
            Self::Shown => presentation::shown(v),
            Self::Skeleton => presentation::skeleton(v.text()?),
            Self::Clock => presentation::clock(v),
            Self::Duration => presentation::duration(v),
            Self::Parts => Some(presentation::parts(v.number()?)),
            Self::Fields => presentation::fields(v),
            Self::Entry => presentation::entry(v),
        }
    }
}

fn yes(v: &F, key: &str) -> bool {
    v.at(key) == &F::Bool(true)
}
fn n(v: &F, key: &str) -> Option<f64> {
    v.at(key).number()
}
fn num(value: f64) -> F {
    F::numeric(value)
}
fn text(value: &str) -> F {
    F::Text(value.to_owned())
}
fn slot(value: F) -> F {
    F::List(vec![value])
}
fn index(at: usize) -> Option<F> {
    Some(num(f64::from(u32::try_from(at).ok()?)))
}
fn numbered(name: &str, at: usize) -> String {
    if at == 0 {
        name.to_owned()
    } else {
        format!("{name}-{}", at + 1)
    }
}
fn put(out: &mut F, key: &str, value: Option<f64>) {
    if let Some(value) = value {
        out.put(key, num(value));
    }
}
fn padded(value: f64, width: usize) -> F {
    F::Text(format!("{:0>width$}", js_text(value)))
}

#[cfg(test)]
mod tests;
