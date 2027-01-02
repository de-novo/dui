//! Font-size keywords, the monospace default size and container-query units in the font
//! properties, resolved while the cascade freezes an element's font.

use super::container_units::{
    length_evidence::{container_property_name, value_has_container_query},
    resolution::resolve_container_value,
};
use crate::{
    measure::FontMetrics,
    style::{
        ComputedStyle, ContainerUnitBases, LayoutEnvironment, QueryContainerAxis, QueryContainers,
        container_query_unit, value_length_px,
    },
};
use dui_core::{
    font_size::{self as rules, MEDIUM, RELATIVE_FACTOR, keyword_row, keyword_size, rescale},
    source_model as sm,
};

/// The parent font an element's font size is computed from.
#[derive(Clone, Copy, Debug)]
pub(super) struct ParentFont {
    pub specified: f64,
    pub absolute: bool,
    pub keyword: Option<usize>,
    pub monospace: bool,
    /// The factor of `math` ([`super::math::depth::font_scale`]).
    pub math_scale: f64,
}

/// An element's computed font size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FontSize {
    pub px: f64,
    pub absolute: bool,
    pub keyword: Option<usize>,
}

/// Whether the element's only family is the generic `monospace`.
pub(super) fn only_monospace(style: &ComputedStyle) -> bool {
    match style.values.get(&sm::StyleProperty::FontFamily) {
        Some(sm::StyleValue::Keyword { value }) => rules::only_monospace(value),
        _ => false,
    }
}

/// The font size an element inherits without declaring one.
pub(super) fn inherited_size(parent: ParentFont, monospace: bool) -> FontSize {
    if let Some(row) = parent.keyword
        && let Some(px) = keyword_size(row, monospace)
    {
        return FontSize {
            px,
            absolute: false,
            keyword: Some(row),
        };
    }
    FontSize {
        px: if parent.absolute {
            parent.specified
        } else {
            rescale(parent.specified, parent.monospace, monospace)
        },
        absolute: parent.absolute,
        keyword: None,
    }
}

/// A keyword font size. `None` means the value is not a font-size keyword.
pub(super) fn keyword(value: &str, parent: ParentFont, monospace: bool) -> Option<FontSize> {
    let lower = value.to_ascii_lowercase();
    if let Some(row) = keyword_row(&lower) {
        return keyword_size(row, monospace).map(|px| FontSize {
            px,
            absolute: false,
            keyword: Some(row),
        });
    }
    let factor = match lower.as_str() {
        "larger" => RELATIVE_FACTOR,
        "smaller" => 1.0 / RELATIVE_FACTOR,
        // CSS Fonts 4 §2.5: `math` scales by the math-depth change from the parent.
        "math" if parent.math_scale == 1.0 => return Some(inherited_size(parent, monospace)),
        "math" => parent.math_scale,
        _ => return None,
    };
    Some(relative(parent.specified * factor, parent, monospace))
}

/// A size computed from the parent's size: `em`, percentages, other font-relative units
/// and `larger`/`smaller`.
pub(super) fn relative(px: f64, parent: ParentFont, monospace: bool) -> FontSize {
    FontSize {
        px: if parent.absolute {
            px
        } else {
            rescale(px, parent.monospace, monospace)
        },
        absolute: parent.absolute,
        keyword: None,
    }
}

/// The base of one container-query unit for a font property of this element, or why it
/// is unknown. Without a query container on an axis the unit uses the small viewport.
pub(super) fn container_bases(
    containers: QueryContainers,
    env: LayoutEnvironment,
) -> ContainerUnitBases {
    let axis = |state: QueryContainerAxis, viewport: f64| match state {
        QueryContainerAxis::None => Some(viewport / 100.0),
        QueryContainerAxis::Sized(unit) => Some(unit),
        QueryContainerAxis::Present | QueryContainerAxis::Unknown => None,
    };
    ContainerUnitBases {
        inline: axis(containers.inline, env.unit_width()),
        block: axis(containers.block, env.height),
    }
}

pub(super) const CONTAINER_FONT_REASON: &str =
    "container-query units in a font property need the query container's size before layout";

/// Resolve a container-query length of a font property against the bases. `Err` keeps
/// the value unresolved with its reason.
pub(super) fn container_length(
    value: &sm::StyleValue,
    env: LayoutEnvironment,
    font_size: f64,
    containers: QueryContainers,
) -> Option<Result<f64, String>> {
    if !value_has_container_query(value) {
        return None;
    }
    let bases = container_bases(containers, env);
    Some(
        resolve_container_value(value, env, font_size, bases)
            .filter(|px| px.is_finite())
            .ok_or_else(|| CONTAINER_FONT_REASON.to_owned()),
    )
}

/// Units whose font-size value keeps the provenance of the parent's size: Chrome rescales it
/// when the family changes to or from the fixed-pitch one. The units of the root font count
/// too, all but `rem`.
fn parent_relative_unit(unit: sm::LengthUnit) -> bool {
    matches!(
        unit,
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
            | sm::LengthUnit::Ric
    )
}

/// Whether a font size counts from the parent's size. Math does only when all of it is
/// percentages; with any length in it Chrome takes the result as an absolute size.
fn parent_relative_value(value: &sm::StyleValue) -> bool {
    match value {
        sm::StyleValue::Length { unit, .. } => parent_relative_unit(*unit),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => [min, preferred, max]
            .iter()
            .all(|length| length.unit == sm::LengthUnit::Percent),
        sm::StyleValue::LengthExpression { expression } => {
            let mut percentages = true;
            expression.dimensions(&mut |_, unit| percentages &= unit == sm::LengthUnit::Percent);
            percentages
        }
        sm::StyleValue::Token { resolved, .. } => {
            resolved.as_deref().is_some_and(parent_relative_value)
        }
        sm::StyleValue::Unresolved { refinement, .. } => {
            refinement.as_deref().is_some_and(parent_relative_value)
        }
        sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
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
        | sm::StyleValue::Position { .. } => false,
    }
}

fn push_unresolved(style: &mut ComputedStyle, message: String) {
    if !style.unresolved.contains(&message) {
        style.unresolved.push(message);
    }
}

/// Compute the element's font size and freeze it as an absolute length beside its
/// dual-state evidence. `parent_env` carries the parent's font metrics, against which
/// font-relative units in `font-size` resolve.
pub(super) fn resolve_font_size(
    style: &mut ComputedStyle,
    inherited: &ComputedStyle,
    parent_env: LayoutEnvironment,
    (parent_specified, math_scale): (f64, f64),
) {
    let document_parent = !inherited.values.contains_key(&sm::StyleProperty::FontSize);
    // The document root's font size is `medium` unless the document proves otherwise:
    // dui only knows it as the root font size, which is 16px for the medium default.
    let document_medium = (parent_env.root_font_size - 16.0).abs() <= 1e-9;
    let parent = ParentFont {
        specified: parent_specified,
        absolute: if document_parent {
            !document_medium
        } else {
            inherited
                .font_size_evidence
                .is_some_and(|evidence| evidence.absolutely_sized)
        },
        keyword: if document_parent {
            document_medium.then_some(MEDIUM)
        } else {
            inherited.font_state.keyword
        },
        monospace: only_monospace(inherited),
        math_scale,
    };
    let monospace = only_monospace(style);
    let size = if !style.font_state.declared {
        if monospace == parent.monospace {
            // Inherited unchanged: the frozen parent value and evidence already apply.
            return;
        }
        Some(inherited_size(parent, monospace))
    } else if let Some(evidence) = style.font_size_evidence {
        // Expansion already computed this declaration.
        style.font_state.keyword = None;
        style.values.insert(
            sm::StyleProperty::FontSize,
            sm::StyleValue::Length {
                value: evidence.computed_px,
                unit: sm::LengthUnit::Px,
            },
        );
        return;
    } else {
        match style.values.get(&sm::StyleProperty::FontSize).cloned() {
            Some(sm::StyleValue::Keyword { value }) => keyword(&value, parent, monospace),
            Some(value) => {
                let px = match container_length(
                    &value,
                    parent_env,
                    parent_specified,
                    style.font_state.containers,
                ) {
                    Some(Ok(px)) => Some(px),
                    Some(Err(reason)) => {
                        push_unresolved(style, format!("fontSize: {reason}"));
                        None
                    }
                    None => value_length_px(&value, parent_env, parent_specified, parent_specified),
                };
                px.map(|px| {
                    if parent_relative_value(&value) {
                        relative(px, parent, monospace)
                    } else {
                        FontSize {
                            px,
                            absolute: true,
                            keyword: None,
                        }
                    }
                })
            }
            None => None,
        }
    };
    style.font_state.keyword = size.and_then(|size| size.keyword);
    let Some(size) = size.filter(|size| size.px.is_finite() && size.px >= 0.0) else {
        return;
    };
    // Computed font sizes are absolute lengths. Freezing the winning value both prevents
    // font-relative units from being reinterpreted against the element's own metrics
    // later and keeps inheritance from applying `em` a second time.
    style.values.insert(
        sm::StyleProperty::FontSize,
        sm::StyleValue::Length {
            value: size.px,
            unit: sm::LengthUnit::Px,
        },
    );
    style.font_size_evidence = Some(sm::FontSizeEvidence {
        specified_px: size.px,
        computed_px: size.px,
        absolutely_sized: size.absolute,
    });
}

/// Compute the container-query lengths of the spacing and line-height properties, or report
/// why their base is not known. Percentages of `letter-spacing` and `word-spacing` stay: each
/// element that inherits them counts them from its own font size (CSS Text 4 §7.2, §7.3).
pub(super) fn freeze_font_lengths(style: &mut ComputedStyle, env: LayoutEnvironment) {
    let (specified, _) = super::text_style::font_size_state_of(style, env, env.root_font_size);
    for property in [
        sm::StyleProperty::LetterSpacing,
        sm::StyleProperty::WordSpacing,
        sm::StyleProperty::LineHeight,
        sm::StyleProperty::LineSpacing,
    ] {
        let Some(value) = style.values.get(&property).cloned() else {
            continue;
        };
        let Some(length) = container_length(&value, env, specified, style.font_state.containers)
        else {
            continue;
        };
        match length {
            Ok(px) if !has_percentage(&value) => {
                style.values.insert(
                    property,
                    sm::StyleValue::Length {
                        value: px,
                        unit: sm::LengthUnit::Px,
                    },
                );
            }
            // `freeze_inherited_lengths` computes the container units beside a percentage.
            Ok(_) => {}
            Err(reason) => {
                let name = container_property_name(property);
                style.values.remove(&property);
                push_unresolved(style, format!("{name}: {reason}"));
            }
        }
    }
}

fn has_percentage(value: &sm::StyleValue) -> bool {
    match value {
        sm::StyleValue::Length { unit, .. } => *unit == sm::LengthUnit::Percent,
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => [min, preferred, max]
            .iter()
            .any(|length| length.unit == sm::LengthUnit::Percent),
        sm::StyleValue::LengthExpression { expression } => {
            let mut found = false;
            expression.dimensions(&mut |_, unit| found |= unit == sm::LengthUnit::Percent);
            found
        }
        _ => false,
    }
}

/// Whether the unit counts from the element, so that an inherited length has to be computed
/// before a child with another font or container reads it.
fn element_relative_unit(unit: sm::LengthUnit) -> bool {
    matches!(
        unit,
        sm::LengthUnit::Em
            | sm::LengthUnit::Ch
            | sm::LengthUnit::Ex
            | sm::LengthUnit::Cap
            | sm::LengthUnit::Ic
            | sm::LengthUnit::Lh
    ) || container_query_unit(unit)
}

/// The expression with its element-relative lengths in pixels. Percentages stay.
fn frozen_expression(
    expression: &sm::LengthExpressionNode,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<sm::LengthExpressionNode> {
    use sm::LengthExpressionNode as Node;
    let frozen = |node: &Node| frozen_expression(node, env, font_size);
    let all = |nodes: &[Node]| nodes.iter().map(frozen).collect::<Option<Vec<_>>>();
    Some(match expression {
        Node::Dimension { value, unit } if element_relative_unit(*unit) => Node::Dimension {
            value: value_length_px(
                &sm::StyleValue::Length {
                    value: *value,
                    unit: *unit,
                },
                env,
                font_size,
                0.0,
            )?,
            unit: sm::LengthUnit::Px,
        },
        Node::Dimension { .. } | Node::Number { .. } => expression.clone(),
        Node::Sum { terms } => Node::Sum { terms: all(terms)? },
        Node::Product { factors } => Node::Product {
            factors: all(factors)?,
        },
        Node::Negate { value } => Node::Negate {
            value: Box::new(frozen(value)?),
        },
        Node::Invert { value } => Node::Invert {
            value: Box::new(frozen(value)?),
        },
        Node::Min { values } => Node::Min {
            values: all(values)?,
        },
        Node::Max { values } => Node::Max {
            values: all(values)?,
        },
        Node::Clamp {
            min,
            preferred,
            max,
        } => Node::Clamp {
            min: Box::new(frozen(min)?),
            preferred: Box::new(frozen(preferred)?),
            max: Box::new(frozen(max)?),
        },
        Node::Round {
            strategy,
            value,
            step,
        } => Node::Round {
            strategy: *strategy,
            value: Box::new(frozen(value)?),
            step: Box::new(frozen(step)?),
        },
        // The anchor is measured where the value is used; its fallback is a length.
        Node::Anchor {
            size,
            name,
            side,
            fallback,
        } => Node::Anchor {
            size: *size,
            name: name.clone(),
            side: side.clone(),
            fallback: match fallback {
                Some(fallback) => Some(Box::new(frozen(fallback)?)),
                None => None,
            },
        },
    })
}

/// Compute the inherited lengths of an element (CSS Cascade 4 §inheriting): a child inherits
/// the pixels, not the `em` or `cqw` that would count from its own font or container.
/// A length whose unit is unknown stays as it is and is reported later.
pub(super) fn freeze_inherited_lengths(style: &mut ComputedStyle, env: LayoutEnvironment) {
    let env = env.without_zoom();
    let font_size = super::text_style::specified_font_size_of(style, env, env.root_font_size);
    let frozen_length = |length: &sm::Length| {
        if !element_relative_unit(length.unit) {
            return Some(length.clone());
        }
        let value = sm::StyleValue::Length {
            value: length.value,
            unit: length.unit,
        };
        Some(sm::Length {
            value: value_length_px(&value, env, font_size, 0.0)?,
            unit: sm::LengthUnit::Px,
        })
    };
    for (property, value) in &mut style.values {
        if !crate::style::inherited(*property) {
            continue;
        }
        let frozen = match value {
            sm::StyleValue::Length { value, unit } => frozen_length(&sm::Length {
                value: *value,
                unit: *unit,
            })
            .map(|length| sm::StyleValue::Length {
                value: length.value,
                unit: length.unit,
            }),
            sm::StyleValue::Clamp {
                min,
                preferred,
                max,
            } => match (
                frozen_length(min),
                frozen_length(preferred),
                frozen_length(max),
            ) {
                (Some(min), Some(preferred), Some(max)) => Some(sm::StyleValue::Clamp {
                    min,
                    preferred,
                    max,
                }),
                _ => None,
            },
            sm::StyleValue::LengthExpression { expression } => {
                frozen_expression(expression, env, font_size)
                    .map(|expression| sm::StyleValue::LengthExpression { expression })
            }
            sm::StyleValue::BorderSpacing {
                horizontal,
                vertical,
            } => frozen_expression(horizontal, env, font_size)
                .zip(frozen_expression(vertical, env, font_size))
                .map(|(horizontal, vertical)| sm::StyleValue::BorderSpacing {
                    horizontal,
                    vertical,
                }),
            _ => None,
        };
        if let Some(frozen) = frozen {
            *value = frozen;
        }
    }
}

/// Apply `fontSizeAdjust` (CSS Fonts 5 §2.6): the used font size becomes the base size
/// times the adjust value divided by the first available font's own ratio of the chosen
/// metric to its size. `from-font` computes to that ratio. The computed size stays: `em`,
/// percentages and children count from it. Returns whether the used size changed.
pub(super) fn apply_size_adjust(
    style: &mut ComputedStyle,
    metrics: FontMetrics,
    probe_size: f64,
) -> bool {
    let adjust = match style.values.get(&sm::StyleProperty::FontSizeAdjust) {
        Some(sm::StyleValue::Number { value }) => Some(*value),
        Some(sm::StyleValue::Keyword { value }) if value == "from-font" => None,
        Some(_) | None => return false,
    };
    let metric = match style.values.get(&sm::StyleProperty::FontSizeAdjustMetric) {
        Some(sm::StyleValue::Keyword { value }) => value.as_str(),
        Some(_) | None => "ex-height",
    };
    let measure = match metric {
        "ex-height" => metrics.x_height,
        "cap-height" => metrics.cap_height,
        "ch-width" => metrics.zero_advance,
        "ic-width" => metrics.water_advance,
        "ic-height" => metrics.water_height,
        _ => None,
    };
    let Some(ratio) = measure
        .filter(|_| probe_size > 0.0)
        .map(|measure| measure / probe_size)
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
    else {
        push_unresolved(
            style,
            format!("fontSizeAdjust: the first available font gives no {metric} metric"),
        );
        return false;
    };
    let Some(adjust) = adjust else {
        style.values.insert(
            sm::StyleProperty::FontSizeAdjust,
            sm::StyleValue::Number { value: ratio },
        );
        return false;
    };
    // The probe already includes zoom and text scaling. Store only the ratio
    // so the next text style applies those factors exactly once.
    let scale = adjust / ratio;
    if !(probe_size * scale).is_finite() || (scale - 1.0).abs() <= 1e-9 {
        return false;
    }
    style.font_state.size_adjust_scale = Some(scale);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::{KEYWORDS, MONOSPACE_SIZES, PROPORTIONAL_SIZES};

    #[test]
    fn size_adjust_preserves_the_probe_scale_and_resolves_from_font_once() {
        let mut style = ComputedStyle::default();
        let property = sm::StyleProperty::FontSizeAdjust;
        let metrics = FontMetrics {
            x_height: Some(20.0),
            ..Default::default()
        };
        style.values.insert(
            property,
            sm::StyleValue::Keyword {
                value: "from-font".into(),
            },
        );
        assert!(!apply_size_adjust(&mut style, metrics, 40.0));
        assert_eq!(
            style.values.get(&property),
            Some(&sm::StyleValue::Number { value: 0.5 })
        );
        assert_eq!(style.font_state.size_adjust_scale, None);
        style
            .values
            .insert(property, sm::StyleValue::Number { value: 0.25 });
        assert!(apply_size_adjust(&mut style, metrics, 40.0));
        assert_eq!(style.font_state.size_adjust_scale, Some(0.5));
    }

    fn parent(
        specified: f64,
        absolute: bool,
        keyword: Option<usize>,
        monospace: bool,
    ) -> ParentFont {
        ParentFont {
            specified,
            absolute,
            keyword,
            monospace,
            math_scale: 1.0,
        }
    }

    #[test]
    fn keyword_tables_follow_the_family() {
        let document = parent(16.0, false, Some(MEDIUM), false);
        let sizes = |monospace| {
            KEYWORDS
                .iter()
                .map(|word| keyword(word, document, monospace).map_or(f64::NAN, |size| size.px))
                .collect::<Vec<_>>()
        };
        assert_eq!(sizes(false), PROPORTIONAL_SIZES);
        assert_eq!(sizes(true), MONOSPACE_SIZES);
    }

    #[test]
    fn monospace_rescales_only_default_derived_sizes() {
        // Values measured in Chrome 159: a monospace child of a 2em parent is 26px, of
        // a 20px parent 20px, of a `large` parent 16px, and `1em` of that parent 14.625px.
        let two_em = parent(32.0, false, None, false);
        assert_eq!(inherited_size(two_em, true).px, 26.0);
        assert_eq!(
            inherited_size(parent(20.0, true, None, false), true).px,
            20.0
        );
        let large = parent(18.0, false, Some(4), false);
        assert_eq!(inherited_size(large, true).px, 16.0);
        assert_eq!(relative(18.0, large, true).px, 14.625);
        let larger = keyword("larger", two_em, true);
        assert!(matches!(larger, Some(size) if (size.px - 31.2).abs() < 1e-9));
        // Back to a proportional family below a monospace element: 16px and 2em = 32px.
        let mono = parent(13.0, false, Some(MEDIUM), true);
        assert_eq!(inherited_size(mono, false).px, 16.0);
        assert_eq!(
            relative(26.0, parent(13.0, false, None, true), false).px,
            32.0
        );
        assert!(matches!(keyword("math", mono, true), Some(size) if size.px == 13.0));
    }
}
