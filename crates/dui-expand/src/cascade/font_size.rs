//! Font sizes that count from the user agent's default size, which is smaller when the only
//! family is the generic `monospace`, and font lengths that only layout can compute.

use crate::cascade::inherit::font_state::{FontInheritanceEnv, FontSizeState, InheritedContext};
use crate::cascade::inherit::length::container_unit;
use dui_core::font_size as rules;
use dui_core::source_model as sm;

/// The keyword a font-size value stands for, also behind a token.
fn keyword(value: &sm::StyleValue, depth: usize) -> Option<&str> {
    match value {
        sm::StyleValue::Keyword { value } => Some(value),
        sm::StyleValue::Token { resolved, .. } if depth <= 8 => {
            keyword(resolved.as_deref()?, depth + 1)
        }
        _ => None,
    }
}

/// Whether the element's only family is the generic `monospace`. `context` holds the family
/// the element computed or inherited.
pub(super) fn only_monospace(context: &InheritedContext) -> bool {
    context
        .get(&sm::StyleProperty::FontFamily)
        .and_then(|(families, _)| keyword(families, 0))
        .is_some_and(rules::only_monospace)
}

pub(super) fn pixels(state: FontSizeState) -> sm::StyleValue {
    sm::StyleValue::Length {
        value: state.computed,
        unit: sm::LengthUnit::Px,
    }
}

/// Fit a declared size to the element's family. A keyword reads the row of its family's
/// table, and a size that counts from the default is rescaled when the parent's family has
/// the other default. Sizes that come from an absolute length stay.
pub(super) fn fit_declared(
    value: &sm::StyleValue,
    (computed, state): (sm::StyleValue, Option<FontSizeState>),
    parent: Option<FontSizeState>,
    env: FontInheritanceEnv,
) -> (sm::StyleValue, Option<FontSizeState>) {
    let Some(state) = state else {
        return (computed, None);
    };
    let monospace = env.monospace;
    let row = keyword(value, 0).and_then(rules::keyword_row);
    let specified = match row {
        // The keyword table is only known for the usual default size.
        Some(row) if usual_default(env) => rules::keyword_size(row, monospace),
        Some(_) => Some(rules::rescale(state.specified, false, monospace)),
        None if state.absolutely_sized => Some(state.specified),
        None => Some(rules::rescale(
            state.specified,
            parent.is_some_and(|parent| parent.monospace),
            monospace,
        )),
    }
    .unwrap_or(state.specified);
    if specified == state.specified {
        let state = FontSizeState {
            keyword: row,
            monospace,
            ..state
        };
        return (computed, Some(state));
    }
    match FontSizeState::new(specified, state.absolutely_sized, env.minimums) {
        Some(fitted) => {
            let fitted = FontSizeState {
                keyword: row,
                monospace,
                ..fitted
            };
            (pixels(fitted), Some(fitted))
        }
        None => (computed, Some(state)),
    }
}

fn usual_default(env: FontInheritanceEnv) -> bool {
    (env.base_initial_font_size - 16.0).abs() <= 1e-9
}

/// The size an element inherits, when its family has another default size than the parent's.
/// `None` when the parent's size passes down unchanged.
pub(super) fn refit_inherited(
    parent: Option<FontSizeState>,
    env: FontInheritanceEnv,
) -> Option<(sm::StyleValue, FontSizeState)> {
    let parent = parent?;
    let monospace = env.monospace;
    if parent.monospace == monospace {
        return None;
    }
    let specified = match parent.keyword {
        Some(row) if usual_default(env) => rules::keyword_size(row, monospace)?,
        _ if parent.absolutely_sized => parent.specified,
        _ => rules::rescale(parent.specified, parent.monospace, monospace),
    };
    let state = FontSizeState {
        keyword: parent.keyword,
        monospace,
        ..FontSizeState::new(specified, parent.absolutely_sized, env.minimums)?
    };
    Some((pixels(state), state))
}

/// The initial size, `medium`, in the element's family.
pub(super) fn initial(env: FontInheritanceEnv) -> Option<FontSizeState> {
    let specified = rules::rescale(env.base_initial_font_size, false, env.monospace);
    Some(FontSizeState {
        keyword: Some(rules::MEDIUM),
        monospace: env.monospace,
        ..FontSizeState::new(specified, false, env.minimums)?
    })
}

/// Whether an inherited value has to be left to layout: it counts in container-query units,
/// whose base is only known there, or it is `font-size-adjust: from-font`, which computes to
/// a ratio of the declaring element's own font. Written on a descendant, either would be
/// computed again from the descendant's containers or font, so the declaration is left out
/// and layout passes the computed value down. The same goes for `font-size: math`, which
/// scales by the script sizes of the parent's font, and for a `math-depth` that is a step from
/// the parent's.
pub(super) fn computed_by_layout(property: sm::StyleProperty, value: &sm::StyleValue) -> bool {
    if property == sm::StyleProperty::FontSizeAdjust {
        return keyword(value, 0).is_some_and(|value| value.eq_ignore_ascii_case("from-font"));
    }
    if property == sm::StyleProperty::MathDepth {
        return keyword(value, 0).is_some();
    }
    if property == sm::StyleProperty::FontSize && keyword(value, 0) == Some("math") {
        return true;
    }
    has_container_unit(value, 0)
}

fn has_container_unit(value: &sm::StyleValue, depth: usize) -> bool {
    match value {
        sm::StyleValue::Length { unit, .. } => container_unit(*unit),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => [min, preferred, max]
            .iter()
            .any(|length| container_unit(length.unit)),
        sm::StyleValue::LengthExpression { expression } => {
            let mut found = false;
            expression.dimensions(&mut |_, unit| found |= container_unit(unit));
            found
        }
        sm::StyleValue::Token {
            resolved: Some(resolved),
            ..
        } if depth <= 8 => has_container_unit(resolved, depth + 1),
        _ => false,
    }
}
