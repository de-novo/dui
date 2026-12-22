//! Owns whether the media condition of a rule holds.

use dui_core::source_model as m;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum ConditionState {
    Yes,
    No,
    Maybe,
}

pub(super) fn condition_state(
    when: Option<&m::Condition>,
    scheme: Option<m::ColorScheme>,
    width: Option<u32>,
) -> ConditionState {
    let Some(when) = when else {
        return ConditionState::Yes;
    };
    if when.highlight.is_some() {
        return ConditionState::No;
    }
    if when.interaction.is_some() || when.expr.is_some() || when.equals.is_some() {
        return ConditionState::Maybe;
    }
    let mut state = ConditionState::Yes;
    if let Some(required) = when.color_scheme {
        match scheme {
            Some(current) if current == required => {}
            Some(_) => return ConditionState::No,
            None => state = ConditionState::Maybe,
        }
    }
    let width_matches = |boundary: m::Length, maximum: bool| {
        let width = width?;
        if boundary.unit != m::LengthUnit::Px {
            return None;
        }
        let width = width as f64;
        Some(if maximum {
            width <= boundary.value
        } else {
            width >= boundary.value
        })
    };
    for (boundary, maximum) in [(&when.min_width, false), (&when.max_width, true)] {
        if let Some(boundary) = boundary {
            match width_matches(boundary.clone(), maximum) {
                Some(true) => {}
                Some(false) => return ConditionState::No,
                None => state = ConditionState::Maybe,
            }
        }
    }
    state
}

const UNCONDITIONAL: m::Condition = m::Condition {
    min_width: None,
    max_width: None,
    interaction: None,
    color_scheme: None,
    expr: None,
    equals: None,
    highlight: None,
};

pub(super) fn constrains(when: &m::Condition) -> bool {
    *when != UNCONDITIONAL
}

/// `base` restricted to one color theme, or `None` when it already requires the other one.
pub(super) fn scheme_condition(
    base: Option<&m::Condition>,
    scheme: m::ColorScheme,
) -> Option<m::Condition> {
    let mut out = base.cloned().unwrap_or(UNCONDITIONAL);
    if out.color_scheme.is_some_and(|current| current != scheme) {
        return None;
    }
    out.color_scheme = Some(scheme);
    Some(out)
}
