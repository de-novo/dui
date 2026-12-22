//! Font-size keywords, the monospace default size and container-query units in the font
//! properties, resolved while the cascade freezes an element's font.

use super::{
    ComputedStyle, LayoutEnvironment, container_property_name, resolve_container_value,
    value_has_container_query, value_length_px,
};
use crate::measure::{FontMetrics, TextStyle};
use crate::style::{ContainerUnitBases, QueryContainerAxis, QueryContainers, container_query_unit};
use dui_core::source_model as sm;

/// The absolute-size keywords in table order (CSS Fonts 4 §2.5).
const KEYWORDS: [&str; 8] = [
    "xx-small",
    "x-small",
    "small",
    "medium",
    "large",
    "x-large",
    "xx-large",
    "xxx-large",
];
/// Row of `medium` in [`KEYWORDS`].
pub(super) const MEDIUM: usize = 3;

/// The reference engine's sizes for a 16px default font, measured in Chrome 159 with
/// `getComputedStyle`. The proportional and fixed-pitch defaults have their own rows.
const PROPORTIONAL_SIZES: [f64; 8] = [9.0, 10.0, 13.0, 16.0, 18.0, 24.0, 32.0, 48.0];
/// The same keywords when the only family is the generic `monospace`, whose default size
/// is 13px (HTML §15.3.4 leaves the fixed-pitch default to the user agent).
const MONOSPACE_SIZES: [f64; 8] = [9.0, 10.0, 12.0, 13.0, 16.0, 20.0, 26.0, 39.0];
/// `larger` and `smaller` multiply or divide the parent's size by this factor.
const RELATIVE_FACTOR: f64 = 1.2;

/// The parent font an element's font size is computed from.
#[derive(Clone, Copy, Debug)]
pub(super) struct ParentFont {
    pub specified: f64,
    pub absolute: bool,
    pub keyword: Option<usize>,
    pub monospace: bool,
}

/// An element's computed font size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FontSize {
    pub px: f64,
    pub absolute: bool,
    pub keyword: Option<usize>,
}

/// The family list is exactly the generic `monospace`. Only then does the reference
/// engine use its fixed-pitch default size; `monospace, monospace` and named fixed-pitch
/// families keep the proportional default (measured in Chrome 159).
pub(super) fn only_monospace(style: &ComputedStyle) -> bool {
    match style.values.get(&sm::StyleProperty::FontFamily) {
        Some(sm::StyleValue::Keyword { value }) => value.trim().eq_ignore_ascii_case("monospace"),
        _ => false,
    }
}

fn keyword_size(row: usize, monospace: bool) -> Option<f64> {
    let table = if monospace {
        &MONOSPACE_SIZES
    } else {
        &PROPORTIONAL_SIZES
    };
    table.get(row).copied()
}

/// Rescale a size that derives from the default font size when the family changes
/// between fixed-pitch and proportional. Chrome keeps sizes from absolute lengths and
/// re-reads keyword sizes from the other table.
fn rescale(px: f64, parent_monospace: bool, monospace: bool) -> f64 {
    let fixed = MONOSPACE_SIZES[MEDIUM];
    let proportional = PROPORTIONAL_SIZES[MEDIUM];
    match (parent_monospace, monospace) {
        (false, true) => px * fixed / proportional,
        (true, false) => px * proportional / fixed,
        (true, true) | (false, false) => px,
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
    if let Some(row) = KEYWORDS.iter().position(|keyword| *keyword == lower) {
        return keyword_size(row, monospace).map(|px| FontSize {
            px,
            absolute: false,
            keyword: Some(row),
        });
    }
    let factor = match lower.as_str() {
        "larger" => RELATIVE_FACTOR,
        "smaller" => 1.0 / RELATIVE_FACTOR,
        // CSS Fonts 4 §2.5: `math` scales by the math-depth change from the parent. The
        // model has no math depth, so the depth is the parent's and the size is inherited.
        "math" => return Some(inherited_size(parent, monospace)),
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
        inline: axis(containers.inline, env.width),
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

/// Units whose font-size value is relative to the parent's font (CSS Fonts 4 §2.5).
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
    )
}

fn parent_relative_value(value: &sm::StyleValue) -> bool {
    match value {
        sm::StyleValue::Length { unit, .. } => parent_relative_unit(*unit),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => [min, preferred, max]
            .iter()
            .any(|length| parent_relative_unit(length.unit)),
        sm::StyleValue::LengthExpression { expression } => {
            let mut found = false;
            expression.dimensions(&mut |_, unit| found |= parent_relative_unit(unit));
            found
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
    parent_specified: f64,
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

/// Freeze the font-dependent lengths that need the element's computed font size or a
/// container-query base: percentages of `letter-spacing` and `word-spacing` are of the
/// computed font size (CSS Text 4 §7.2, §7.3), and container-query units in the spacing
/// and line-height properties use the small viewport when no ancestor is a query container.
pub(super) fn freeze_font_lengths(
    style: &mut ComputedStyle,
    env: LayoutEnvironment,
    probe: &TextStyle,
) {
    let font_size = probe.font.size;
    let specified = style
        .font_size_evidence
        .map_or(font_size, |evidence| evidence.specified_px);
    for property in [
        sm::StyleProperty::LetterSpacing,
        sm::StyleProperty::WordSpacing,
        sm::StyleProperty::LineHeight,
        sm::StyleProperty::LineSpacing,
    ] {
        let Some(value) = style.values.get(&property).cloned() else {
            continue;
        };
        let px = match container_length(&value, env, specified, style.font_state.containers) {
            Some(Ok(px)) => Some(px),
            Some(Err(reason)) => {
                let name = container_property_name(property);
                style.values.remove(&property);
                push_unresolved(style, format!("{name}: {reason}"));
                None
            }
            None => match value {
                sm::StyleValue::Length {
                    value,
                    unit: sm::LengthUnit::Percent,
                } if matches!(
                    property,
                    sm::StyleProperty::LetterSpacing | sm::StyleProperty::WordSpacing
                ) =>
                {
                    Some(value * font_size / 100.0)
                }
                _ => None,
            },
        };
        if let Some(px) = px.filter(|px| px.is_finite()) {
            style.values.insert(
                property,
                sm::StyleValue::Length {
                    value: px,
                    unit: sm::LengthUnit::Px,
                },
            );
        }
    }
}

/// Whether the unit counts from the element, so that an inherited length has to be computed
/// before a child with another font or container reads it.
fn element_relative_unit(unit: sm::LengthUnit) -> bool {
    parent_relative_unit(unit) && unit != sm::LengthUnit::Percent || container_query_unit(unit)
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
    let font_size = super::specified_font_size_of(style, env, env.root_font_size);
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
/// metric to its size. `from-font` computes to that ratio. The specified size, which `em`
/// uses, is kept. Returns whether the used size changed.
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
        _ => {
            push_unresolved(
                style,
                "fontSizeAdjust: the text measurer gives no vertical ideographic advance for ic-height"
                    .to_owned(),
            );
            return false;
        }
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
    let evidence = style.font_size_evidence;
    let base = evidence.map_or(probe_size, |evidence| evidence.specified_px);
    let used = base * adjust / ratio;
    if !used.is_finite() || (used - probe_size).abs() <= 1e-9 {
        return false;
    }
    style.values.insert(
        sm::StyleProperty::FontSize,
        sm::StyleValue::Length {
            value: used,
            unit: sm::LengthUnit::Px,
        },
    );
    style.font_size_evidence = Some(sm::FontSizeEvidence {
        specified_px: base,
        computed_px: used,
        absolutely_sized: evidence.is_some_and(|evidence| evidence.absolutely_sized),
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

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
