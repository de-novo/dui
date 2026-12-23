//! Math functions computed against the font and container sizes of an element.

use super::font_state::FontSizeState;
use super::length::resolve_inherited_length_px;
use crate::options::Viewport;
use dui_core::source_model as sm;

#[derive(Clone, Copy, Debug)]
struct InheritedMathValue {
    pub(in crate::cascade) value: f64,
    length_power: i32,
}

fn inherited_math_value(
    expression: &sm::LengthExpressionNode,
    property: sm::StyleProperty,
    reference_font_size: Option<FontSizeState>,
    root_font_size: Option<FontSizeState>,
    viewport: Option<Viewport>,
    depth: usize,
) -> Result<Option<InheritedMathValue>, String> {
    use sm::LengthExpressionNode as Node;
    if depth > 16 {
        return Err(
            "Cannot resolve inherited border-spacing because the calculation is too deep".into(),
        );
    }
    let same_type = |left: InheritedMathValue, right: InheritedMathValue| {
        left.length_power == right.length_power
    };
    match expression {
        Node::Number { value } => Ok(Some(InheritedMathValue {
            value: *value,
            length_power: 0,
        })),
        Node::Dimension { value, unit } => resolve_inherited_length_px(
            &sm::Length {
                value: *value,
                unit: *unit,
            },
            property,
            reference_font_size,
            root_font_size,
            viewport,
        )
        .map(|px| {
            px.map(|value| InheritedMathValue {
                value,
                length_power: 1,
            })
        }),
        Node::Sum { terms } => {
            let mut total: Option<InheritedMathValue> = None;
            for term in terms {
                let Some(next) = inherited_math_value(
                    term,
                    property,
                    reference_font_size,
                    root_font_size,
                    viewport,
                    depth + 1,
                )?
                else {
                    return Ok(None);
                };
                total = Some(match total {
                    Some(mut total) => {
                        if !same_type(total, next) {
                            return Err(
                                "Cannot resolve inherited border-spacing because the calculation types do not match"
                                    .into(),
                            );
                        }
                        total.value += next.value;
                        total
                    }
                    None => next,
                });
            }
            Ok(total)
        }
        Node::Negate { value } => {
            let Some(mut value) = inherited_math_value(
                value,
                property,
                reference_font_size,
                root_font_size,
                viewport,
                depth + 1,
            )?
            else {
                return Ok(None);
            };
            value.value = -value.value;
            Ok(Some(value))
        }
        Node::Product { factors } => {
            let mut total: Option<InheritedMathValue> = None;
            for factor in factors {
                let Some(next) = inherited_math_value(
                    factor,
                    property,
                    reference_font_size,
                    root_font_size,
                    viewport,
                    depth + 1,
                )?
                else {
                    return Ok(None);
                };
                total = Some(match total {
                    Some(mut total) => {
                        total.value *= next.value;
                        total.length_power += next.length_power;
                        total
                    }
                    None => next,
                });
            }
            Ok(total)
        }
        Node::Invert { value } => {
            let Some(mut value) = inherited_math_value(
                value,
                property,
                reference_font_size,
                root_font_size,
                viewport,
                depth + 1,
            )?
            else {
                return Ok(None);
            };
            value.value = 1.0 / value.value;
            value.length_power = -value.length_power;
            Ok(Some(value))
        }
        Node::Min { values } | Node::Max { values } => {
            let maximum = matches!(expression, Node::Max { .. });
            let mut result: Option<InheritedMathValue> = None;
            for value in values {
                let Some(next) = inherited_math_value(
                    value,
                    property,
                    reference_font_size,
                    root_font_size,
                    viewport,
                    depth + 1,
                )?
                else {
                    return Ok(None);
                };
                result = Some(match result {
                    Some(mut result) => {
                        if !same_type(result, next) {
                            return Err(
                                "Cannot resolve inherited border-spacing because the calculation types do not match"
                                    .into(),
                            );
                        }
                        result.value = if maximum {
                            result.value.max(next.value)
                        } else {
                            result.value.min(next.value)
                        };
                        result
                    }
                    None => next,
                });
            }
            Ok(result)
        }
        Node::Clamp {
            min,
            preferred,
            max,
        } => {
            let Some(min) = inherited_math_value(
                min,
                property,
                reference_font_size,
                root_font_size,
                viewport,
                depth + 1,
            )?
            else {
                return Ok(None);
            };
            let Some(preferred) = inherited_math_value(
                preferred,
                property,
                reference_font_size,
                root_font_size,
                viewport,
                depth + 1,
            )?
            else {
                return Ok(None);
            };
            let Some(max) = inherited_math_value(
                max,
                property,
                reference_font_size,
                root_font_size,
                viewport,
                depth + 1,
            )?
            else {
                return Ok(None);
            };
            if !same_type(min, preferred) || !same_type(min, max) {
                return Err(
                    "Cannot resolve inherited border-spacing because the calculation types do not match"
                        .into(),
                );
            }
            let value = if preferred.value <= min.value {
                min.value
            } else if preferred.value >= max.value {
                max.value
            } else {
                preferred.value
            };
            Ok(Some(InheritedMathValue {
                value,
                length_power: min.length_power,
            }))
        }
        Node::Anchor { .. } => {
            Err("Cannot resolve inherited border-spacing from an anchor box".into())
        }
    }
}

pub(super) fn inherited_math_length_px(
    expression: &sm::LengthExpressionNode,
    property: sm::StyleProperty,
    reference_font_size: Option<FontSizeState>,
    root_font_size: Option<FontSizeState>,
    viewport: Option<Viewport>,
) -> Result<Option<f64>, String> {
    let Some(value) = inherited_math_value(
        expression,
        property,
        reference_font_size,
        root_font_size,
        viewport,
        0,
    )?
    else {
        return Ok(None);
    };
    if value.length_power != 1 {
        return Err(
            "Cannot resolve inherited border-spacing because the calculation is not a length"
                .into(),
        );
    }
    Ok(Some(value.value))
}

pub(super) fn spacing_dimension(px: f64) -> sm::LengthExpressionNode {
    sm::LengthExpressionNode::Dimension {
        value: px,
        unit: sm::LengthUnit::Px,
    }
}

/// References a length calculation can resolve against at computed-value time.
/// Any basis left `None` keeps its terms symbolic, per CSS Values and Units 4
/// §10.11: a math function is computed only to the extent possible.
#[derive(Clone, Copy, Debug)]
pub(super) struct ComputedMathContext {
    /// The font size `em` resolves against: the parent font for `font-size`
    /// itself, the element's own font for every other property.
    pub(super) em_px: Option<f64>,
    /// The basis a percentage resolves against. Most length properties keep
    /// percentages symbolic at computed-value time because their basis is the
    /// containing block, which is layout information. Font-relative consumers
    /// pass the reference font size instead.
    pub(super) percent_px: Option<f64>,
    pub(super) root_px: Option<f64>,
    pub(in crate::cascade) viewport: Option<Viewport>,
}

/// One evaluated node: either a number with its unit signature, or a partially
/// simplified symbolic node for the parts whose basis is unproven.
#[derive(Clone, Debug)]
pub(super) enum ComputedMath {
    Numeric {
        value: f64,
        length_power: i32,
        percent_power: i32,
    },
    Symbolic(sm::LengthExpressionNode),
}

impl ComputedMath {
    fn scalar(value: f64) -> Self {
        ComputedMath::Numeric {
            value,
            length_power: 0,
            percent_power: 0,
        }
    }

    pub(in crate::cascade) fn length_px(value: f64) -> Self {
        ComputedMath::Numeric {
            value,
            length_power: 1,
            percent_power: 0,
        }
    }

    fn percentage(value: f64) -> Self {
        ComputedMath::Numeric {
            value,
            length_power: 0,
            percent_power: 1,
        }
    }

    fn same_signature(&self, other: &ComputedMath) -> bool {
        match (self, other) {
            (
                ComputedMath::Numeric {
                    length_power: left_length,
                    percent_power: left_percent,
                    ..
                },
                ComputedMath::Numeric {
                    length_power: right_length,
                    percent_power: right_percent,
                    ..
                },
            ) => left_length == right_length && left_percent == right_percent,
            _ => false,
        }
    }

    /// Re-embed a numeric outcome as a node inside a symbolic parent. Only the
    /// unit signatures a dimension or number literal can express are
    /// representable; anything else means the partial simplification cannot be
    /// written down faithfully and the original subtree must be kept.
    fn as_node(&self) -> Option<sm::LengthExpressionNode> {
        match self {
            ComputedMath::Numeric {
                value,
                length_power,
                percent_power,
            } => match (length_power, percent_power) {
                (1, 0) => Some(sm::LengthExpressionNode::Dimension {
                    value: *value,
                    unit: sm::LengthUnit::Px,
                }),
                (0, 1) => Some(sm::LengthExpressionNode::Dimension {
                    value: *value,
                    unit: sm::LengthUnit::Percent,
                }),
                (0, 0) => Some(sm::LengthExpressionNode::Number { value: *value }),
                _ => None,
            },
            ComputedMath::Symbolic(node) => Some(node.clone()),
        }
    }
}

fn normalize_math_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn eval_computed_math_dimension(
    value: f64,
    unit: sm::LengthUnit,
    context: &ComputedMathContext,
) -> ComputedMath {
    use sm::LengthUnit as U;
    let symbolic = || ComputedMath::Symbolic(sm::LengthExpressionNode::Dimension { value, unit });
    let px = |v: f64| ComputedMath::length_px(normalize_math_zero(v));
    match unit {
        U::Px | U::Dp => px(value),
        U::Pt => px(value * 96.0 / 72.0),
        U::Em => context.em_px.map_or_else(symbolic, |em| px(value * em)),
        U::Rem => context
            .root_px
            .map_or_else(symbolic, |root| px(value * root)),
        U::Percent => context.percent_px.map_or_else(
            || ComputedMath::percentage(normalize_math_zero(value)),
            |reference| px(value * reference / 100.0),
        ),
        U::Vw | U::Svw | U::Lvw | U::Dvw => context
            .viewport
            .map_or_else(symbolic, |vp| px(value * vp.width / 100.0)),
        U::Vh | U::Svh | U::Lvh | U::Dvh => context
            .viewport
            .and_then(|vp| vp.height)
            .map_or_else(symbolic, |height| px(value * height / 100.0)),
        U::Vmin => context
            .viewport
            .and_then(|vp| vp.height.map(|height| vp.width.min(height)))
            .map_or_else(symbolic, |edge| px(value * edge / 100.0)),
        U::Vmax => context
            .viewport
            .and_then(|vp| vp.height.map(|height| vp.width.max(height)))
            .map_or_else(symbolic, |edge| px(value * edge / 100.0)),
        U::Ch
        | U::Ex
        | U::Cap
        | U::Ic
        | U::Lh
        | U::Rlh
        | U::Rex
        | U::Rch
        | U::Rcap
        | U::Ric
        | U::Sp
        | U::Cqw
        | U::Cqh
        | U::Cqi
        | U::Cqb
        | U::Cqmin
        | U::Cqmax => symbolic(),
    }
}

/// Evaluate one math-expression node as far as computed-value-time references
/// allow. Numeric folding follows the CSS Values and Units 4 §10.9 type algebra:
/// sums, minima and maxima require one shared unit signature, products scale
/// signatures, and a percentage never mixes numerically with an absolute length
/// because the two bases differ.
pub(super) fn eval_computed_math(
    node: &sm::LengthExpressionNode,
    context: &ComputedMathContext,
    depth: usize,
) -> ComputedMath {
    use sm::LengthExpressionNode as Node;
    if depth > 16 {
        return ComputedMath::Symbolic(node.clone());
    }
    match node {
        Node::Dimension { value, unit } => eval_computed_math_dimension(*value, *unit, context),
        Node::Number { value } => ComputedMath::scalar(normalize_math_zero(*value)),
        Node::Negate { value } => match eval_computed_math(value, context, depth + 1) {
            ComputedMath::Numeric {
                value,
                length_power,
                percent_power,
            } => ComputedMath::Numeric {
                value: normalize_math_zero(-value),
                length_power,
                percent_power,
            },
            ComputedMath::Symbolic(inner) => ComputedMath::Symbolic(Node::Negate {
                value: Box::new(inner),
            }),
        },
        Node::Sum { terms } => {
            let evaluated: Vec<ComputedMath> = terms
                .iter()
                .map(|term| eval_computed_math(term, context, depth + 1))
                .collect();
            if evaluated
                .iter()
                .all(|term| matches!(term, ComputedMath::Numeric { .. }))
                && evaluated
                    .iter()
                    .all(|term| term.same_signature(&evaluated[0]))
            {
                let total = evaluated.iter().fold(0.0, |total, term| match term {
                    ComputedMath::Numeric { value, .. } => total + value,
                    ComputedMath::Symbolic(_) => total,
                });
                let ComputedMath::Numeric {
                    length_power,
                    percent_power,
                    ..
                } = evaluated[0]
                else {
                    return ComputedMath::Symbolic(node.clone());
                };
                return ComputedMath::Numeric {
                    value: normalize_math_zero(total),
                    length_power,
                    percent_power,
                };
            }
            let mut simplified = Vec::with_capacity(terms.len());
            for evaluated_term in &evaluated {
                let Some(reified) = evaluated_term.as_node() else {
                    return ComputedMath::Symbolic(node.clone());
                };
                simplified.push(reified);
            }
            ComputedMath::Symbolic(Node::Sum { terms: simplified })
        }
        Node::Product { factors } => {
            let evaluated: Vec<ComputedMath> = factors
                .iter()
                .map(|factor| eval_computed_math(factor, context, depth + 1))
                .collect();
            if evaluated
                .iter()
                .all(|factor| matches!(factor, ComputedMath::Numeric { .. }))
            {
                let mut value = 1.0;
                let mut length_power = 0;
                let mut percent_power = 0;
                for factor in &evaluated {
                    let ComputedMath::Numeric {
                        value: factor_value,
                        length_power: factor_length,
                        percent_power: factor_percent,
                    } = factor
                    else {
                        continue;
                    };
                    value *= factor_value;
                    length_power += factor_length;
                    percent_power += factor_percent;
                }
                return ComputedMath::Numeric {
                    value: normalize_math_zero(value),
                    length_power,
                    percent_power,
                };
            }
            // Multiply scalar factors through when exactly one non-scalar factor
            // remains; scalar multiplication never changes a unit signature.
            let mut scalar = 1.0;
            let mut scalars = 0usize;
            let mut rest: Vec<&ComputedMath> = Vec::new();
            for factor in &evaluated {
                match factor {
                    ComputedMath::Numeric {
                        value,
                        length_power: 0,
                        percent_power: 0,
                    } => {
                        scalar *= value;
                        scalars += 1;
                    }
                    _ => rest.push(factor),
                }
            }
            if scalars > 0 && rest.len() == 1 {
                match rest[0] {
                    ComputedMath::Numeric {
                        value,
                        length_power,
                        percent_power,
                    } => {
                        return ComputedMath::Numeric {
                            value: normalize_math_zero(value * scalar),
                            length_power: *length_power,
                            percent_power: *percent_power,
                        };
                    }
                    ComputedMath::Symbolic(inner) => {
                        if scalar == 1.0 {
                            return ComputedMath::Symbolic(inner.clone());
                        }
                        return ComputedMath::Symbolic(Node::Product {
                            factors: vec![
                                Node::Number {
                                    value: normalize_math_zero(scalar),
                                },
                                inner.clone(),
                            ],
                        });
                    }
                }
            }
            let mut simplified = Vec::with_capacity(evaluated.len());
            if scalars > 0 && scalar != 1.0 {
                simplified.push(Node::Number {
                    value: normalize_math_zero(scalar),
                });
            }
            for evaluated_factor in &evaluated {
                if scalars > 0
                    && matches!(
                        evaluated_factor,
                        ComputedMath::Numeric {
                            length_power: 0,
                            percent_power: 0,
                            ..
                        }
                    )
                {
                    continue;
                }
                let Some(reified) = evaluated_factor.as_node() else {
                    return ComputedMath::Symbolic(node.clone());
                };
                simplified.push(reified);
            }
            ComputedMath::Symbolic(Node::Product {
                factors: simplified,
            })
        }
        Node::Invert { value } => match eval_computed_math(value, context, depth + 1) {
            ComputedMath::Numeric {
                value,
                length_power,
                percent_power,
            } => ComputedMath::Numeric {
                value: 1.0 / value,
                length_power: -length_power,
                percent_power: -percent_power,
            },
            ComputedMath::Symbolic(inner) => ComputedMath::Symbolic(Node::Invert {
                value: Box::new(inner),
            }),
        },
        Node::Min { values } | Node::Max { values } => {
            let maximum = matches!(node, Node::Max { .. });
            let evaluated: Vec<ComputedMath> = values
                .iter()
                .map(|value| eval_computed_math(value, context, depth + 1))
                .collect();
            if evaluated
                .iter()
                .all(|value| matches!(value, ComputedMath::Numeric { .. }))
                && evaluated
                    .iter()
                    .all(|value| value.same_signature(&evaluated[0]))
            {
                let mut result = match &evaluated[0] {
                    ComputedMath::Numeric { value, .. } => *value,
                    ComputedMath::Symbolic(_) => 0.0,
                };
                for value in &evaluated[1..] {
                    let ComputedMath::Numeric { value: next, .. } = value else {
                        continue;
                    };
                    result = if maximum {
                        result.max(*next)
                    } else {
                        result.min(*next)
                    };
                }
                let ComputedMath::Numeric {
                    length_power,
                    percent_power,
                    ..
                } = evaluated[0]
                else {
                    return ComputedMath::Symbolic(node.clone());
                };
                return ComputedMath::Numeric {
                    value: normalize_math_zero(result),
                    length_power,
                    percent_power,
                };
            }
            let mut simplified = Vec::with_capacity(values.len());
            for evaluated_value in &evaluated {
                let Some(reified) = evaluated_value.as_node() else {
                    return ComputedMath::Symbolic(node.clone());
                };
                simplified.push(reified);
            }
            if maximum {
                ComputedMath::Symbolic(Node::Max { values: simplified })
            } else {
                ComputedMath::Symbolic(Node::Min { values: simplified })
            }
        }
        Node::Clamp {
            min,
            preferred,
            max,
        } => {
            let min_evaluated = eval_computed_math(min, context, depth + 1);
            let preferred_evaluated = eval_computed_math(preferred, context, depth + 1);
            let max_evaluated = eval_computed_math(max, context, depth + 1);
            if min_evaluated.same_signature(&preferred_evaluated)
                && preferred_evaluated.same_signature(&max_evaluated)
                && let (
                    ComputedMath::Numeric { value: lo, .. },
                    ComputedMath::Numeric { value: mid, .. },
                    ComputedMath::Numeric { value: hi, .. },
                ) = (&min_evaluated, &preferred_evaluated, &max_evaluated)
            {
                let ComputedMath::Numeric {
                    length_power,
                    percent_power,
                    ..
                } = min_evaluated
                else {
                    return ComputedMath::Symbolic(node.clone());
                };
                // CSS Values and Units 4 §10.10: clamp(MIN, VAL, MAX) is
                // max(MIN, min(VAL, MAX)); the minimum wins when the bounds are
                // not ordered.
                return ComputedMath::Numeric {
                    value: normalize_math_zero(lo.max(mid.min(*hi))),
                    length_power,
                    percent_power,
                };
            }
            let (Some(min_node), Some(preferred_node), Some(max_node)) = (
                min_evaluated.as_node(),
                preferred_evaluated.as_node(),
                max_evaluated.as_node(),
            ) else {
                return ComputedMath::Symbolic(node.clone());
            };
            ComputedMath::Symbolic(Node::Clamp {
                min: Box::new(min_node),
                preferred: Box::new(preferred_node),
                max: Box::new(max_node),
            })
        }
        // An anchor is known only after in-flow layout, so the calculation stays symbolic.
        Node::Anchor { .. } => ComputedMath::Symbolic(node.clone()),
    }
}

/// CSS Values and Units 4 §10.11 applied to one length calculation: evaluate
/// the expression against the proven computed-value-time references. A fully
/// numeric absolute result becomes a plain length, a fully numeric percentage
/// stays a percentage (its layout basis is unknown here), and a partially
/// symbolic result stays a length expression with only the unproven terms left
/// symbolic.
pub(super) fn computed_length_expression_value(
    expression: &sm::LengthExpressionNode,
    context: &ComputedMathContext,
) -> Option<sm::StyleValue> {
    match eval_computed_math(expression, context, 0) {
        ComputedMath::Numeric {
            value,
            length_power: 1,
            percent_power: 0,
        } if value.is_finite() => Some(sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        }),
        ComputedMath::Numeric {
            value,
            length_power: 0,
            percent_power: 1,
        } if value.is_finite() => Some(sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Percent,
        }),
        ComputedMath::Numeric { .. } => None,
        ComputedMath::Symbolic(simplified) => {
            if simplified == *expression {
                return None;
            }
            Some(sm::StyleValue::LengthExpression {
                expression: simplified,
            })
        }
    }
}

fn eval_computed_clamp_component(
    length: &sm::Length,
    context: &ComputedMathContext,
) -> ComputedMath {
    eval_computed_math_dimension(length.value, length.unit, context)
}

/// Evaluate the length calculation inside one declaration value against the
/// proven computed-value-time references, rewriting it in place. Only math
/// forms change: plain lengths keep their specified units, and anything whose
/// basis is unproven keeps its symbolic terms.
pub(super) fn evaluate_computed_math_value(
    value: &mut sm::StyleValue,
    context: &ComputedMathContext,
) {
    match value {
        sm::StyleValue::LengthExpression { expression } => {
            if let Some(evaluated) = computed_length_expression_value(expression, context) {
                *value = evaluated;
            }
        }
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            let components = [min.clone(), preferred.clone(), max.clone()];
            let evaluated = components
                .iter()
                .map(|component| eval_computed_clamp_component(component, context))
                .collect::<Vec<_>>();
            let mut rewritten = components.clone();
            let mut all_px = true;
            let mut px_values = [0.0; 3];
            for (index, outcome) in evaluated.iter().enumerate() {
                match outcome {
                    ComputedMath::Numeric {
                        value,
                        length_power: 1,
                        percent_power: 0,
                    } if value.is_finite() => {
                        rewritten[index] = sm::Length {
                            value: *value,
                            unit: sm::LengthUnit::Px,
                        };
                        px_values[index] = *value;
                    }
                    ComputedMath::Numeric {
                        value,
                        length_power: 0,
                        percent_power: 1,
                    } if value.is_finite() => {
                        rewritten[index] = sm::Length {
                            value: *value,
                            unit: sm::LengthUnit::Percent,
                        };
                        all_px = false;
                    }
                    _ => all_px = false,
                }
            }
            if all_px {
                // CSS Values and Units 4 §10.10: with every argument numeric the
                // clamp collapses to max(MIN, min(VAL, MAX)) at computed-value time.
                *value = sm::StyleValue::Length {
                    value: px_values[0].max(px_values[1].min(px_values[2])),
                    unit: sm::LengthUnit::Px,
                };
            } else if rewritten != components {
                *value = sm::StyleValue::Clamp {
                    min: rewritten[0].clone(),
                    preferred: rewritten[1].clone(),
                    max: rewritten[2].clone(),
                };
            }
        }
        sm::StyleValue::Token { resolved, .. } => {
            if let Some(inner) = resolved.as_deref_mut() {
                evaluate_computed_math_value(inner, context);
            }
        }
        sm::StyleValue::Length { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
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
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::Position { .. }
        | sm::StyleValue::Unresolved { .. } => {}
    }
}
