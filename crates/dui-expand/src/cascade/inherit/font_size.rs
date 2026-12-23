//! The computed font size of an element, with the user agent's minimum sizes.

use super::computed_math::{
    ComputedMath, ComputedMathContext, computed_length_expression_value, eval_computed_math,
};
use super::font_state::{FontInheritanceEnv, FontSizeState};
use super::length::{length_unit_compounds_on_inheritance, resolve_inherited_length_px};
use crate::cascade::calc::evaluate_font_calc_text;
use crate::cascade::font_size;
use dui_core::source_model as sm;

/// CSS Fonts 3 §3.5 makes absolute-size keywords entries in a user-agent table and
/// relative-size keywords relative to the parent's specified font-size input. The
/// reference engine's 16px-medium table is the long-standing HTML table measured on
/// neutral fixtures; other user defaults stay unknown rather than guessing how the
/// agent scales that table. Its `larger`/`smaller` interpolation factor is 1.2 in
/// both directions. The returned boolean is Chromium's absolutely-sized provenance:
/// even the named "absolute-size" keywords are not absolutely sized for the smart
/// logical minimum, while relative keywords copy the parent's bit.
fn font_size_keyword_specified(
    keyword: &str,
    parent_font_size: Option<FontSizeState>,
    base_initial_font_size: f64,
) -> Result<Option<(f64, bool)>, String> {
    let lower = keyword.to_ascii_lowercase();
    if lower == "medium" {
        return Ok(Some((base_initial_font_size, false)));
    }
    let absolute = match lower.as_str() {
        "xx-small" => Some(9.0),
        "x-small" => Some(10.0),
        "small" => Some(13.0),
        "large" => Some(18.0),
        "x-large" => Some(24.0),
        "xx-large" => Some(32.0),
        "xxx-large" => Some(48.0),
        _ => None,
    };
    if let Some(px) = absolute {
        if (base_initial_font_size - 16.0).abs() <= 1e-9 {
            return Ok(Some((px, false)));
        }
        return Err(
            "absolute font-size keyword depends on the user agent font-size table".to_owned(),
        );
    }
    let factor = match lower.as_str() {
        "larger" => 1.2,
        "smaller" => 1.0 / 1.2,
        _ => return Ok(None),
    };
    parent_font_size
        .and_then(|parent| {
            let specified = parent.specified * factor;
            (specified.is_finite() && specified >= 0.0)
                .then_some((specified, parent.absolutely_sized))
        })
        .map(Some)
        .ok_or_else(|| "relative font-size keyword requires a proven parent font size".to_owned())
}

/// Chromium propagates the absolutely-sized bit through non-math font-relative
/// font sizes. Absolute lengths, root-relative lengths, and viewport lengths are
/// absolute for minimum-font purposes.
fn font_size_length_absolutely_sized(
    unit: sm::LengthUnit,
    parent_font_size: Option<FontSizeState>,
) -> bool {
    match unit {
        sm::LengthUnit::Em
        | sm::LengthUnit::Percent
        | sm::LengthUnit::Ch
        | sm::LengthUnit::Ex
        | sm::LengthUnit::Cap
        | sm::LengthUnit::Ic
        | sm::LengthUnit::Lh
        | sm::LengthUnit::Rlh
        | sm::LengthUnit::Rex
        | sm::LengthUnit::Rch
        | sm::LengthUnit::Rcap
        | sm::LengthUnit::Ric => parent_font_size
            .map(|parent| parent.absolutely_sized)
            .unwrap_or(false),
        sm::LengthUnit::Px
        | sm::LengthUnit::Dp
        | sm::LengthUnit::Pt
        | sm::LengthUnit::Rem
        | sm::LengthUnit::Vw
        | sm::LengthUnit::Svw
        | sm::LengthUnit::Lvw
        | sm::LengthUnit::Dvw
        | sm::LengthUnit::Vh
        | sm::LengthUnit::Svh
        | sm::LengthUnit::Lvh
        | sm::LengthUnit::Dvh
        | sm::LengthUnit::Vmin
        | sm::LengthUnit::Vmax
        | sm::LengthUnit::Cqw
        | sm::LengthUnit::Cqh
        | sm::LengthUnit::Cqi
        | sm::LengthUnit::Cqb
        | sm::LengthUnit::Cqmin
        | sm::LengthUnit::Cqmax
        | sm::LengthUnit::Sp => true,
    }
}

fn font_size_context_value(
    original: &sm::StyleValue,
    state: FontSizeState,
    compounds_on_inheritance: bool,
) -> sm::StyleValue {
    if compounds_on_inheritance || (state.computed - state.specified).abs() > 1e-9 {
        sm::StyleValue::Length {
            value: state.computed,
            unit: sm::LengthUnit::Px,
        }
    } else {
        original.clone()
    }
}

fn unresolved_inherited_value(from: &sm::StyleSource, reason: String) -> sm::StyleValue {
    sm::StyleValue::Unresolved {
        text: from.text.clone(),
        reason,
        refinement: None,
    }
}

pub(super) fn is_css_math_expression(text: &str) -> bool {
    let lower = text.trim_start().to_ascii_lowercase();
    ["calc(", "min(", "max(", "clamp("]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
}

/// Recover the font-size math expression from either the unresolved value itself or
/// the source declaration text. Declaration splitting is the shared CSS parser's
/// balanced splitter, not delimiter guessing.
fn font_size_math_text(value: &sm::StyleValue, from: &sm::StyleSource) -> Option<String> {
    if let sm::StyleValue::Unresolved { text, .. } = value
        && is_css_math_expression(text)
    {
        return Some(text.trim().to_owned());
    }
    for declaration in dui_css::split_declarations(&from.text) {
        let Some((property, raw_value)) = declaration.split_once(':') else {
            continue;
        };
        if !property.trim().eq_ignore_ascii_case("font-size") {
            continue;
        }
        let (raw_value, _) = dui_css::syntax::split_declaration_importance(raw_value.trim());
        let raw_value = raw_value.trim();
        if is_css_math_expression(raw_value) {
            return Some(raw_value.to_owned());
        }
    }
    let trimmed = from.text.trim().trim_end_matches(';').trim();
    is_css_math_expression(trimmed).then(|| trimmed.to_owned())
}

/// Compute Chromium's dual font-size state for one winning declaration in the element's own
/// font family.
pub(super) fn compute_font_size_inherited(
    value: &sm::StyleValue,
    from: &sm::StyleSource,
    parent_font_size: Option<FontSizeState>,
    env: FontInheritanceEnv,
    depth: usize,
) -> (sm::StyleValue, Option<FontSizeState>) {
    let computed = compute_proportional_font_size(value, from, parent_font_size, env, depth);
    font_size::fit_declared(value, computed, parent_font_size, env)
}

/// Compute Chromium's dual font-size state for one winning declaration. `specified`
/// remains the reference for descendant `em`, percentage font sizes, and relative
/// keywords even when the inherited/`getComputedStyle` value is raised by a minimum.
fn compute_proportional_font_size(
    value: &sm::StyleValue,
    from: &sm::StyleSource,
    parent_font_size: Option<FontSizeState>,
    env: FontInheritanceEnv,
    depth: usize,
) -> (sm::StyleValue, Option<FontSizeState>) {
    let FontInheritanceEnv {
        root_font_size,
        base_initial_font_size,
        viewport,
        minimums,
        monospace: _,
    } = env;
    if depth > 8 {
        return (
            unresolved_inherited_value(
                from,
                "Token recursion while computing inherited font size".into(),
            ),
            None,
        );
    }
    match value {
        sm::StyleValue::Token { resolved, .. } => match resolved.as_deref() {
            Some(inner) => {
                compute_proportional_font_size(inner, from, parent_font_size, env, depth + 1)
            }
            None => (value.clone(), None),
        },
        sm::StyleValue::Keyword { value: keyword } => {
            match font_size_keyword_specified(keyword, parent_font_size, base_initial_font_size) {
                Ok(Some((specified, absolutely_sized))) => {
                    let Some(state) = FontSizeState::new(specified, absolutely_sized, minimums)
                    else {
                        return (value.clone(), None);
                    };
                    (
                        sm::StyleValue::Length {
                            value: state.computed,
                            unit: sm::LengthUnit::Px,
                        },
                        Some(state),
                    )
                }
                Ok(None) => (value.clone(), None),
                Err(reason) => (unresolved_inherited_value(from, reason), None),
            }
        }
        sm::StyleValue::Length {
            value: amount,
            unit,
        } => {
            let length = sm::Length {
                value: *amount,
                unit: *unit,
            };
            match resolve_inherited_length_px(
                &length,
                sm::StyleProperty::FontSize,
                parent_font_size,
                root_font_size,
                viewport,
            ) {
                Ok(Some(specified)) if specified.is_finite() => {
                    // Extraction may fold a single-term math function such as
                    // `calc(.25em)` into a plain length. The declared math function still
                    // decides Chromium's provenance: length-typed math is absolutely sized,
                    // and only a percentage-typed result follows the percentage path.
                    let declared_math = font_size_math_text(value, from).is_some();
                    let absolutely_sized = if declared_math && *unit != sm::LengthUnit::Percent {
                        true
                    } else {
                        font_size_length_absolutely_sized(*unit, parent_font_size)
                    };
                    let Some(state) = FontSizeState::new(specified, absolutely_sized, minimums)
                    else {
                        return (value.clone(), None);
                    };
                    (
                        font_size_context_value(
                            value,
                            state,
                            length_unit_compounds_on_inheritance(*unit),
                        ),
                        Some(state),
                    )
                }
                Ok(_) => (value.clone(), None),
                Err(reason) => (unresolved_inherited_value(from, reason), None),
            }
        }
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            let percentage_typed = [min, preferred, max]
                .into_iter()
                .all(|part| part.unit == sm::LengthUnit::Percent);
            let resolved = [min, preferred, max].map(|part| {
                resolve_inherited_length_px(
                    part,
                    sm::StyleProperty::FontSize,
                    parent_font_size,
                    root_font_size,
                    viewport,
                )
            });
            let [min, preferred, max] = resolved;
            match (min, preferred, max) {
                (Ok(Some(lo)), Ok(Some(mid)), Ok(Some(hi)))
                    if lo.is_finite() && mid.is_finite() && hi.is_finite() =>
                {
                    let specified = mid.min(hi).max(lo);
                    // clamp() is a math function. A purely percentage-typed calculation is
                    // the sole exception that follows the percentage provenance path.
                    let absolutely_sized = if percentage_typed {
                        parent_font_size
                            .map(|parent| parent.absolutely_sized)
                            .unwrap_or(false)
                    } else {
                        true
                    };
                    let Some(state) = FontSizeState::new(specified, absolutely_sized, minimums)
                    else {
                        return (value.clone(), None);
                    };
                    (font_size_context_value(value, state, true), Some(state))
                }
                (Err(reason), _, _) | (_, Err(reason), _) | (_, _, Err(reason)) => {
                    (unresolved_inherited_value(from, reason), None)
                }
                _ => (value.clone(), None),
            }
        }
        sm::StyleValue::Unresolved { .. } => {
            if let Some(text) = font_size_math_text(value, from)
                && let Some((specified, percentage_typed)) = evaluate_font_calc_text(
                    &text,
                    false,
                    parent_font_size,
                    root_font_size,
                    viewport,
                )
            {
                let absolutely_sized = if percentage_typed {
                    parent_font_size
                        .map(|parent| parent.absolutely_sized)
                        .unwrap_or(false)
                } else {
                    true
                };
                if let Some(state) = FontSizeState::new(specified, absolutely_sized, minimums) {
                    return (
                        sm::StyleValue::Length {
                            value: state.computed,
                            unit: sm::LengthUnit::Px,
                        },
                        Some(state),
                    );
                }
            }
            (value.clone(), None)
        }
        sm::StyleValue::LengthExpression { expression } => {
            // CSS Fonts 4 §2.5: the computed value of font-size is an absolute
            // length. `em` and percentage terms resolve against the parent font,
            // `rem` against the root font, and viewport units against the proven
            // viewport; everything else stays symbolic per CSS Values 4 §10.11.
            let context = ComputedMathContext {
                em_px: parent_font_size.map(|parent| parent.specified),
                percent_px: parent_font_size.map(|parent| parent.specified),
                root_px: root_font_size.map(|root| root.specified),
                viewport,
            };
            // Chromium's percentage-typed exception: a calculation whose numeric
            // type is a homogeneous percentage follows the percentage provenance
            // path rather than the absolute one. Classify with the font references
            // removed so only genuinely percentage-typed calculations qualify.
            let percentage_typed = matches!(
                eval_computed_math(
                    expression,
                    &ComputedMathContext {
                        em_px: None,
                        percent_px: None,
                        root_px: root_font_size.map(|root| root.specified),
                        viewport,
                    },
                    0,
                ),
                ComputedMath::Numeric {
                    length_power: 0,
                    percent_power: 1,
                    ..
                }
            );
            if let ComputedMath::Numeric {
                value: specified,
                length_power: 1,
                percent_power: 0,
            } = eval_computed_math(expression, &context, 0)
                && specified.is_finite()
                && specified >= 0.0
            {
                let absolutely_sized = if percentage_typed {
                    parent_font_size
                        .map(|parent| parent.absolutely_sized)
                        .unwrap_or(false)
                } else {
                    true
                };
                if let Some(state) = FontSizeState::new(specified, absolutely_sized, minimums) {
                    return (
                        sm::StyleValue::Length {
                            value: state.computed,
                            unit: sm::LengthUnit::Px,
                        },
                        Some(state),
                    );
                }
            }
            if let Some(simplified) = computed_length_expression_value(expression, &context) {
                return (simplified, None);
            }
            (value.clone(), None)
        }
        sm::StyleValue::Number { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Position { .. } => (value.clone(), None),
    }
}
