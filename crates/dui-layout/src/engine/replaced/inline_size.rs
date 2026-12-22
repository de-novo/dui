//! The used size of a replaced element in a line.

use super::{
    lengths::{
        ReplacedLength, definite_extreme_size_constraint, dimension_attribute, positive_pair,
        replaced_length, svg_dimension_attribute, unproven_replaced_size_reason,
    },
    natural_size::{image_natural_sides, replaced_intrinsic, svg_default_object_size},
};
use crate::{
    engine::{
        atomic_baseline,
        controls::ControlIntrinsic,
        inline::{
            edges::inline_box_extras,
            items::{InlineItem, ReplacedInline},
        },
        inline_align,
        model_text::{literal_expr, number_prop},
        style_values::{keyword, non_percent_style_length_px, number, physical_float_side},
        text_style::specified_font_size_of,
        zoom::positive_zoom,
    },
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model as sm;

// When a replaced element lacks a natural width, a percentage can still
// be resolved in a definite block. Reject a circular basis and any padding
// or border we cannot subtract before the line's used width is available.
fn definite_block_content_width(
    parent: &ComputedStyle,
    child: &ComputedStyle,
    env: LayoutEnvironment,
    child_font: f64,
) -> Option<f64> {
    use sm::StyleProperty as P;
    if !matches!(
        keyword(&parent.values, P::Display),
        Some("block" | "inline-block")
    ) || definite_extreme_size_constraint(parent)
        || definite_extreme_size_constraint(child)
        || matches!(
            keyword(&child.values, P::Position),
            Some("absolute" | "fixed")
        )
        || physical_float_side(child).is_some()
    {
        return None;
    }
    let parent_font = specified_font_size_of(parent, env, env.root_font_size);
    let mut width = non_percent_style_length_px(parent.values.get(&P::Width), env, parent_font)?;
    for (style, font) in [(parent, parent_font), (child, child_font)] {
        if style.unresolved.iter().any(|reason| {
            crate::unresolved_entry_property(reason).is_none_or(crate::property_affects_geometry)
        }) {
            return None;
        }
        for prop in [
            P::PaddingStart,
            P::PaddingEnd,
            P::BorderLeftWidth,
            P::BorderRightWidth,
            P::PaddingTop,
            P::PaddingBottom,
            P::BorderTopWidth,
            P::BorderBottomWidth,
        ] {
            if let Some(value) = style.values.get(&prop) {
                non_percent_style_length_px(Some(value), env, font)?;
            }
        }
    }
    if keyword(&parent.values, P::BoxSizing) == Some("border-box") {
        let (start, end, _, _) = inline_box_extras(parent, env, parent_font);
        width -= start + end;
    }
    Some(width.max(0.0))
}

/// Used content size of an inline-level replaced element (CSS 2.1 §10.3.2, §10.4, §10.6.2,
/// §10.7; CSS Sizing 4 `aspect-ratio`). Percentages of the containing block width stay
/// symbolic for line layout. Anything that cannot be proven returns the reason.
/// The placement and content evidence a replaced inline size query needs beyond the
/// element and its style: font metrics, padding-like extras, baseline offset, the
/// block parent style and any measured intrinsic content size.
pub(super) struct ReplacedInlineQuery<'a> {
    pub(in crate::engine) font_size: f64,
    pub(in crate::engine) extras: (f64, f64),
    pub(in crate::engine) block_parent: Option<&'a ComputedStyle>,
    pub(in crate::engine) control_intrinsic: Option<&'a ControlIntrinsic>,
}

pub(super) fn replaced_inline_size(
    element: &sm::Element,
    style: &ComputedStyle,
    env: LayoutEnvironment,
    query: ReplacedInlineQuery<'_>,
) -> Result<ReplacedInline, String> {
    let ReplacedInlineQuery {
        font_size,
        extras,
        block_parent,
        control_intrinsic,
    } = query;
    let (horizontal_extras, vertical_extras) = extras;
    let tag = element.tag.as_str();
    if matches!(tag, "input" | "textarea" | "select")
        && style
            .unresolved_values
            .contains_key(&sm::StyleProperty::Display)
    {
        return Err("form control display is not proven".to_owned());
    }
    let presentational = matches!(tag, "img" | "svg");
    let zoom = positive_zoom(env.zoom);
    let scale_natural = |(width, height): (f64, f64)| (width * zoom, height * zoom);
    let natural = match tag {
        "img" => {
            let (width, height) = image_natural_sides(element, style, env);
            positive_pair(width, height).map(scale_natural)
        }
        "canvas" => replaced_intrinsic(element, style, env).map(scale_natural),
        _ => None,
    };
    let attribute_ratio = match tag {
        "img" => positive_pair(
            number_prop(element, "width"),
            number_prop(element, "height"),
        ),
        "svg" => element
            .props
            .get("viewBox")
            .and_then(literal_expr)
            .and_then(|view_box| {
                let parts: Vec<f64> = view_box
                    .split(|ch: char| ch.is_whitespace() || ch == ',')
                    .filter(|part| !part.is_empty())
                    .filter_map(|part| part.parse().ok())
                    .collect();
                (parts.len() == 4)
                    .then(|| positive_pair(Some(parts[2]), Some(parts[3])))
                    .flatten()
            }),
        _ => None,
    };
    // Content-sized form controls carry independent intrinsic dimensions, not an
    // intrinsic ratio: an automatic height stays the content height at any width.
    let natural_ratio = if matches!(tag, "img" | "canvas" | "svg") {
        natural.or(attribute_ratio).map(|(w, h)| w / h)
    } else {
        None
    };
    let ratio = number(&style.values, sm::StyleProperty::AspectRatio)
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
        .or(natural_ratio);
    if let Some(reason) = unproven_replaced_size_reason(element, style, env, font_size) {
        return Err(reason);
    }
    let specified = |property: sm::StyleProperty, attribute: &str| match style.values.get(&property)
    {
        Some(value) => replaced_length(Some(value), env, font_size),
        None if presentational => {
            let attribute_length = if tag == "svg" {
                svg_dimension_attribute(element, attribute, env, font_size)
            } else {
                dimension_attribute(element, attribute)
            };
            attribute_length.zoomed(env.zoom)
        }
        None => ReplacedLength::Auto,
    };
    let border_box = keyword(&style.values, sm::StyleProperty::BoxSizing) == Some("border-box");
    let content = |px: f64, extras: f64| {
        if border_box {
            (px - extras).max(0.0)
        } else {
            px
        }
    };
    let mut percent_width = None;
    let mut width = match specified(sm::StyleProperty::Width, "width") {
        ReplacedLength::Px(px) => Some(content(px, horizontal_extras)),
        ReplacedLength::Auto => None,
        ReplacedLength::Percent(fraction) => {
            percent_width = Some(fraction);
            None
        }
        ReplacedLength::Unknown => return Err("width is not a proven length".to_owned()),
    };
    let width_auto = width.is_none();
    let mut height = match specified(sm::StyleProperty::Height, "height") {
        ReplacedLength::Px(px) => Some(content(px, vertical_extras)),
        ReplacedLength::Auto => None,
        ReplacedLength::Percent(_) | ReplacedLength::Unknown => {
            return Err("height is not a proven length".to_owned());
        }
    };
    let height_auto = height.is_none();
    let control_width = control_intrinsic.and_then(|control| control.width.as_ref().ok().copied());
    let control_height =
        control_intrinsic.and_then(|control| control.height.as_ref().ok().copied());
    if width.is_none() {
        width = height
            .zip(ratio)
            .map(|(height, ratio)| height * ratio)
            .or(natural.map(|(width, _)| width))
            .or(control_width);
    }
    if height.is_none() {
        height = width
            .zip(ratio)
            .map(|(width, ratio)| width / ratio)
            .or(natural.map(|(_, height)| height))
            .or(control_height);
    }
    if tag == "svg" {
        // CSS Images 3 §4.3.1: with no intrinsic dimension for a missing axis, the axis
        // comes from the 300×150 default object size. SVG 2 §8.12 makes the viewBox the
        // intrinsic ratio; ratio-only unconstrained SVGs use the contain constraint.
        if width.is_none() && height.is_none() {
            let Some((default_width, default_height)) =
                svg_default_object_size(element).map(scale_natural)
            else {
                return Err("no intrinsic SVG size".to_owned());
            };
            // SVG 2 §8.12: a ratio-only SVG's automatic width negotiates as a percentage
            // width in normal flow. Keep it symbolic so line layout resolves it against the
            // containing block; shrink-to-fit atomic containers reject that circular proof.
            if ratio.is_some() && percent_width.is_none() {
                percent_width = Some(1.0);
            }
            width = Some(default_width);
            height = Some(default_height);
        } else {
            if width.is_none() {
                width = Some(300.0 * zoom);
            }
            if height.is_none() {
                height = width
                    .zip(ratio)
                    .map(|(width, ratio)| width / ratio)
                    .or(Some(150.0 * zoom));
            }
        }
    }
    // Keep percent_width for final fitting. This initial width is only the
    // basis for measurement before the line is fitted to its containing block.
    if width.is_none()
        && !height_auto
        && let (Some(fraction), Some(parent)) = (percent_width, block_parent)
        && let Some(basis) = definite_block_content_width(parent, style, env, font_size)
    {
        width = Some(content(fraction * basis, horizontal_extras));
    }
    if width.is_some()
        && height.is_none()
        && let Some(Err(reason)) = control_intrinsic.map(|control| &control.height)
    {
        return Err(reason.clone());
    }
    let mut width_axis_unproven = false;
    let (mut width, mut height) = match (width, height) {
        (Some(width), Some(height)) => (width, height),
        (None, Some(height))
            if percent_width.is_none()
                && control_intrinsic.is_some_and(|control| control.width.is_err()) =>
        {
            // Keep the existing zero-width measure fallback, flagged as evidence
            // rather than as a proven intrinsic dimension. Ratio transfer would
            // make the proven height depend on that missing width.
            if ratio.is_some() {
                return Err(
                    "control height depends on its unproven width through aspect-ratio".to_owned(),
                );
            }
            width_axis_unproven = true;
            (0.0, height)
        }
        _ => return Err("no natural size and no definite CSS size".to_owned()),
    };
    let mut percent_max_width = None;
    let mut max_width = None;
    match replaced_length(
        style.values.get(&sm::StyleProperty::MaxWidth),
        env,
        font_size,
    ) {
        ReplacedLength::Px(px) => max_width = Some(content(px, horizontal_extras)),
        ReplacedLength::Percent(fraction) => percent_max_width = Some(fraction),
        ReplacedLength::Auto => {}
        ReplacedLength::Unknown => return Err("max-width is not a proven length".to_owned()),
    }
    let definite = |property: sm::StyleProperty, extras: f64| -> Result<Option<f64>, String> {
        match replaced_length(style.values.get(&property), env, font_size) {
            ReplacedLength::Px(px) => Ok(Some(content(px, extras))),
            ReplacedLength::Auto => Ok(None),
            ReplacedLength::Percent(_) | ReplacedLength::Unknown => {
                let name = serde_json::to_string(&property)
                    .unwrap_or_else(|_| "size".to_owned())
                    .trim_matches('"')
                    .to_owned();
                Err(format!("{name} is not a proven length"))
            }
        }
    };
    let min_width = definite(sm::StyleProperty::MinWidth, horizontal_extras)?;
    let max_height = definite(sm::StyleProperty::MaxHeight, vertical_extras)?;
    let min_height = definite(sm::StyleProperty::MinHeight, vertical_extras)?;
    let ratio = (!width_axis_unproven)
        .then(|| ratio.or_else(|| (height > 0.0).then(|| width / height)))
        .flatten();
    if !width_axis_unproven {
        if let Some(limit) = max_width.filter(|limit| width > *limit) {
            width = limit;
            if height_auto && let Some(ratio) = ratio {
                height = width / ratio;
            }
        }
        if let Some(limit) = min_width.filter(|limit| width < *limit) {
            width = limit;
            if height_auto && let Some(ratio) = ratio {
                height = width / ratio;
            }
        }
    }
    if let Some(limit) = max_height.filter(|limit| height > *limit) {
        height = limit;
        if width_auto && let Some(ratio) = ratio {
            width = height * ratio;
        }
    }
    if let Some(limit) = min_height.filter(|limit| height < *limit) {
        height = limit;
        if width_auto && let Some(ratio) = ratio {
            width = height * ratio;
        }
    }
    Ok(ReplacedInline {
        width,
        height,
        ratio,
        height_auto,
        percent_width,
        percent_max_width,
        border_box,
        horizontal_extras: if width_axis_unproven {
            0.0
        } else {
            horizontal_extras
        },
        vertical_extras,
        width_axis_unproven,
        margins: (0.0, 0.0),
        baseline: atomic_baseline::Replaced::default(),
        align: inline_align::Align::default(),
        parent_rise: 0.0,
    })
}

/// Resolve a replaced child's percentage width against an atomic inline ancestor whose
/// own width is definite. CSS 2.1 §10.1 makes the ancestor's content-box width the
/// containing-block width, and §10.3.2 resolves the percentage there rather than against
/// the outer line. `border_box_width` is normalized to the ancestor's border box, so the
/// content width is always that width less horizontal padding and border.
pub(super) fn definite_atomic_replaced_size(
    mut replaced: ReplacedInline,
    items: &[InlineItem],
    containing_item: Option<usize>,
) -> Option<ReplacedInline> {
    let container = containing_item
        .and_then(|index| items.get(index))
        .filter(|item| item.atomic)?;
    let border_width = container.border_box_width?;
    let containing =
        (border_width - container.horizontal_start - container.horizontal_end).max(0.0);
    let content = |fraction: f64| {
        let px = fraction * containing;
        if replaced.border_box {
            (px - replaced.horizontal_extras).max(0.0)
        } else {
            px
        }
    };
    let mut width = replaced.percent_width.map_or(replaced.width, content);
    if let Some(fraction) = replaced.percent_max_width {
        width = width.min(content(fraction));
    }
    let height = match replaced.ratio {
        Some(ratio) if replaced.height_auto => width / ratio,
        _ => replaced.height,
    };
    replaced.width = width;
    replaced.height = height;
    replaced.percent_width = None;
    replaced.percent_max_width = None;
    Some(replaced)
}
