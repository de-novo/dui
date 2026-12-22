//! Owns one parsed declaration with its cascade rank.

use dui_core::source_model as m;

pub(super) struct Rule<'a> {
    pub(super) selectors: &'a str,
    pub(super) layer: usize,
    pub(super) uncertain: bool,
    pub(super) when: Option<m::Condition>,
    pub(super) name: &'a str,
    pub(super) important: bool,
    pub(super) value: &'a str,
    pub(super) fill_context: Option<String>,
    pub(super) theme_sensitive: bool,
    pub(super) source: m::StyleSource,
    pub(super) cascade_order: usize,
    pub(super) order_tied: bool,
    pub(super) order_group: u32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct RegisteredVar<'a> {
    pub(super) initial_value: Option<&'a str>,
    pub(super) inherits: bool,
}

pub(super) type CascadeRank = (bool, usize, u32, usize);

pub(super) fn cascade_rank(rule: &Rule<'_>, specificity: u32) -> CascadeRank {
    // Cascade layers reverse their order for important declarations. Unlayered important
    // declarations are consequently below every layered important declaration, while
    // unlayered normal declarations remain above every layered normal declaration.
    let layer = if rule.important {
        usize::MAX.saturating_sub(rule.layer.saturating_add(1))
    } else {
        rule.layer
    };
    (rule.important, layer, specificity, rule.cascade_order)
}

pub(super) fn tied_best_value_conflict<T: Copy + PartialEq>(items: &[(CascadeRank, T)]) -> bool {
    let Some(best) = items.iter().map(|(rank, _)| *rank).max() else {
        return false;
    };
    let mut tied = items
        .iter()
        .filter(|(rank, _)| *rank == best)
        .map(|(_, value)| *value);
    let Some(first) = tied.next() else {
        return false;
    };
    tied.any(|value| value != first)
}

pub(super) fn tied_best_rule_conflict(items: &[(CascadeRank, &Rule<'_>)]) -> bool {
    let Some(best) = items.iter().map(|(rank, _)| *rank).max() else {
        return false;
    };
    let mut tied = items
        .iter()
        .filter(|(rank, _)| *rank == best)
        .map(|(_, rule)| rule.value);
    let Some(first) = tied.next() else {
        return false;
    };
    tied.any(|value| value != first)
}
