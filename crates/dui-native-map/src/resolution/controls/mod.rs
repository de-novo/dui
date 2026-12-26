//! Select the state and content of native controls from ordered observations.
//! An index in a plan names the host's original widget, never a rebuilt copy.
use super::*;
mod accessories;
mod calendar;
mod direction;
mod routes;
mod slots;
mod state;
mod tabs;
#[cfg(test)]
mod tests;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    States,
    Block,
    Slots,
    EmptyText,
    SlotOrder,
    Problems,
    Selection,
    Mark,
    CalendarParts,
    CalendarSlots,
    CalendarDate,
    Accessories,
    Route,
    Bar,
    Top,
    Visibility,
    Listed,
    TabSide,
    Page,
    Dots,
    Direction,
    Sides,
}
impl Action {
    pub(super) fn read(self, v: &F) -> Option<F> {
        match self {
            Self::States => state::states(v),
            Self::Block => state::block(v),
            Self::Slots => Some(slots::slots(v)),
            Self::EmptyText => Some(slots::empty_text(v)),
            Self::SlotOrder => Some(slots::order(v)),
            Self::Problems => Some(slots::problems(v)),
            Self::Selection => slots::selection(v),
            Self::Mark => Some(slots::mark(v)),
            Self::CalendarParts => Some(calendar::parts(v)),
            Self::CalendarSlots => Some(calendar::slots(v)),
            Self::CalendarDate => calendar::date(v),
            Self::Accessories => accessories::arrange(v),
            Self::Route => Some(routes::facts(v)),
            Self::Bar => Some(routes::bar(v)),
            Self::Top => tabs::top(v),
            Self::Visibility => tabs::visibility(v),
            Self::Listed => Some(tabs::listed(v)),
            Self::TabSide => Some(tabs::side(v)),
            Self::Page => Some(tabs::page(v)),
            Self::Dots => tabs::dots(v),
            Self::Direction => direction::plan(v),
            Self::Sides => Some(direction::sides(v)),
        }
    }
}

fn word(v: &F) -> &str {
    last(v.text().unwrap_or_default())
}
fn problem(s: impl Into<String>) -> F {
    F::object([("problem", F::Text(s.into()))])
}
