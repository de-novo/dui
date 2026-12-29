//! Resolve native styles from declared rules and observed values. Selections
//! refer to host positions so source objects and callbacks stay on the host.
use crate::FactValue as F;
use serde::Deserialize;
mod appearance;
mod bindings;
mod choice;
mod colors;
mod companion;
mod controls;
mod modifiers;
mod order;
mod targets;
#[cfg(test)]
mod tests;
mod theme;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Family(appearance::Action),
    Control(controls::Action),
    Palette,
    Pair,
    Seed,
    Beside,
    Inside,
    Outside,
    Used,
    Root,
    Part,
    Take,
    Unread,
    Appearance,
    Arguments,
    Argument,
    Choose,
    Optional,
    Decision,
    Compound,
    Converted,
    Inert,
    Targets,
    BoxSizing,
    Highlights,
    Overrides,
    Precedence,
    Ordered,
    Assignments,
    Inherit,
    Modifiers,
}
impl Action {
    pub fn read(self, v: &F) -> Option<F> {
        match self {
            Self::Family(action) => action.read(v),
            Self::Control(action) => action.read(v),
            Self::Palette => colors::palette(v),
            Self::Pair => colors::pair(v),
            Self::Seed => colors::seed(v),
            Self::Beside => companion::beside(v),
            Self::Inside => companion::inside(v),
            Self::Outside => companion::outside(v),
            Self::Used => colors::used(v),
            Self::Root => theme::root(v),
            Self::Part => theme::part(v),
            Self::Take => theme::take(v),
            Self::Unread => theme::unread(v),
            Self::Appearance => choice::appearance(v),
            Self::Arguments => bindings::arguments(v),
            Self::Argument => bindings::argument(v),
            Self::Choose => bindings::choose(v),
            Self::Optional => bindings::optional(v),
            Self::Decision => bindings::decision(v),
            Self::Compound => bindings::compound(v),
            Self::Converted => bindings::converted(v),
            Self::Inert => bindings::inert(v),
            Self::Targets => targets::targets(v),
            Self::BoxSizing => targets::box_sizing(v),
            Self::Highlights => targets::highlights(v),
            Self::Overrides => order::overrides(v),
            Self::Precedence => order::precedence(v),
            Self::Ordered => order::ordered(v),
            Self::Assignments => order::assignments(v),
            Self::Inherit => order::inherit(v),
            Self::Modifiers => modifiers::compose(v),
        }
    }
}
fn text(s: &str) -> F {
    F::Text(s.to_owned())
}
fn pos(i: usize) -> Option<F> {
    Some(F::numeric(f64::from(u32::try_from(i).ok()?)))
}
fn flag(v: &F, k: &str) -> bool {
    v.at(k) == &F::Bool(true)
}
fn given<'a>(v: &'a F, k: &str) -> Option<&'a F> {
    v.field(k).filter(|a| **a != F::Null)
}
fn last(s: &str) -> &str {
    s.rsplit('.').next().unwrap_or(s)
}
fn merge(out: &mut F, v: &F) {
    for (k, item) in v.pairs() {
        out.put(k, item.clone());
    }
}
fn list(v: &F) -> &[F] {
    match v {
        F::Null => &[],
        F::List(items) => items,
        F::Bool(_) | F::Record(_) | F::Text(_) | F::Number(_) => std::slice::from_ref(v),
    }
}
fn names(v: &F) -> impl Iterator<Item = &str> {
    list(v).iter().filter_map(F::text)
}

fn declared(row: &F, field: &str) -> Option<&'static F> {
    crate::inputs::declarations::defining_rule(row.string("input")?)?
        .rest
        .get(field)
}
