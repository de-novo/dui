//! The used size of a replaced element in a line.

use super::{
    lengths::{
        ReplacedLength, definite_extreme_size_constraint, dimension_attribute, positive_pair,
        replaced_length, svg_dimension_attribute, unproven_replaced_size_reason,
    },
    natural_size::{image_natural_sides, replaced_intrinsic, svg_default_object_size},
};
use crate::{
    controls::InputKind,
    engine::{
        atomic_baseline,
        controls::{ControlIntrinsic, kind_of},
        inline::{
            edges::inline_box_extras,
            items::{InlineItem, PixelLimits, ReplacedInline},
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

// Initial measurement for a percentage without a natural width. Line
// fitting keeps the percentage and replaces this basis with the used width.
fn block_measurement_basis(
    element: &sm::Element,
    parent: &ComputedStyle,
    child: &ComputedStyle,
    env: LayoutEnvironment,
    child_font: f64,
) -> Option<f64> {
    use sm::StyleProperty as P;
    // An atomic subtree can supply a provisional pixel width during
    // shrink-to-fit layout. Do not treat that probe as an independent basis.
    let zero_min_field = keyword(&parent.values, P::Display) == Some("block")
        && physical_float_side(parent).is_none()
        && !matches!(
            keyword(&parent.values, P::Position),
            Some("absolute" | "fixed")
        )
        && matches!(
            kind_of(element),
            Some(InputKind::Text | InputKind::Search | InputKind::Number)
        )
        && matches!(
            replaced_length(child.values.get(&P::MinWidth), env, child_font),
            ReplacedLength::Px(0.0)
        )
        && ![P::MinHeight, P::MaxHeight, P::MaxWidth]
            .iter()
            .any(|p| child.values.contains_key(p));
    if !matches!(
        keyword(&parent.values, P::Display),
        Some("block" | "inline-block")
    ) || definite_extreme_size_constraint(parent)
        || (!zero_min_field && definite_extreme_size_constraint(child))
        || matches!(
            keyword(&child.values, P::Position),
            Some("absolute" | "fixed")
        )
        || physical_float_side(child).is_some()
    {
        return None;
    }
    let parent_font = specified_font_size_of(parent, env, env.root_font_size);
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
    // A field with an explicit zero minimum can contribute zero content
    // during measurement (CSS Sizing §5.2.2).
    if zero_min_field
        && matches!(
            replaced_length(parent.values.get(&P::Width), env, parent_font),
            ReplacedLength::Auto | ReplacedLength::Percent(_)
        )
    {
        return Some(0.0);
    }
    let mut width = non_percent_style_length_px(parent.values.get(&P::Width), env, parent_font)?;
    if keyword(&parent.values, P::BoxSizing) == Some("border-box") {
        let (start, end, _, _) = inline_box_extras(parent, env, parent_font);
        width -= start + end;
    }
    Some(width.max(0.0))
}

/// The placement and content evidence a replaced inline size query needs beyond the
/// element and its style: font metrics, padding-like extras, baseline offset, the
/// block parent style and any measured intrinsic content size.
pub(super) struct ReplacedInlineQuery<'a> {
    pub(super) font_size: f64,
    /// The horizontal and vertical space of the padding and borders.
    pub(super) extras: (f64, f64),
    pub(super) block_parent: Option<&'a ComputedStyle>,
    pub(super) control_intrinsic: Option<&'a ControlIntrinsic>,
}

/// The element whose size is worked out.
struct Sizing<'a> {
    element: &'a sm::Element,
    style: &'a ComputedStyle,
    env: LayoutEnvironment,
    query: ReplacedInlineQuery<'a>,
    /// The natural size in layout pixels.
    natural: Option<(f64, f64)>,
    /// The ratio that an automatic side follows.
    ratio: Option<f64>,
}

/// The sides of the content box as far as they are known.
struct Sides {
    width: Option<f64>,
    height: Option<f64>,
    /// The styles and attributes leave the side open.
    width_auto: bool,
    height_auto: bool,
    /// A percentage width that stays symbolic for line layout.
    percent_width: Option<f64>,
}

/// The smallest and largest sides the styles allow.
struct Limits {
    min_width: Option<f64>,
    max_width: Option<f64>,
    percent_max_width: Option<f64>,
    min_height: Option<f64>,
    max_height: Option<f64>,
}

/// A content size, of which the width can be a measure fallback.
struct Used {
    width: f64,
    height: f64,
    /// See [`ReplacedInline::width_axis_unproven`].
    width_axis_unproven: bool,
}

/// Used content size of an inline-level replaced element (CSS 2.1 §10.3.2, §10.4, §10.6.2,
/// §10.7; CSS Sizing 4 `aspect-ratio`). Percentages of the containing block width stay
/// symbolic for line layout. Anything that cannot be proven returns the reason.
pub(super) fn replaced_inline_size(
    element: &sm::Element,
    style: &ComputedStyle,
    env: LayoutEnvironment,
    query: ReplacedInlineQuery<'_>,
) -> Result<ReplacedInline, String> {
    if matches!(element.tag.as_str(), "input" | "textarea" | "select")
        && style
            .unresolved_values
            .contains_key(&sm::StyleProperty::Display)
    {
        return Err("form control display is not proven".to_owned());
    }
    if let Some(reason) = unproven_replaced_size_reason(element, style, env, query.font_size) {
        return Err(reason);
    }
    let natural = natural_size(element, style, env);
    let ratio = number(&style.values, sm::StyleProperty::AspectRatio)
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
        .or_else(|| natural_ratio(element, natural));
    let sizing = Sizing {
        element,
        style,
        env,
        query,
        natural,
        ratio,
    };
    let mut sides = sizing.specified_sides()?;
    sizing.fill_open_sides(&mut sides);
    if element.tag == "svg" {
        sizing.fill_open_svg_sides(&mut sides)?;
    }
    sizing.resolve_percent_width(&mut sides);
    let mut used = sizing.proven_size(&sides)?;
    let limits = sizing.limits()?;
    let ratio = (!used.width_axis_unproven)
        .then(|| ratio.or_else(|| (used.height > 0.0).then(|| used.width / used.height)))
        .flatten();
    limits.apply(&mut used, &sides, ratio);
    let (horizontal_extras, vertical_extras) = sizing.query.extras;
    Ok(ReplacedInline {
        width: used.width,
        height: used.height,
        ratio,
        height_auto: sides.height_auto,
        percent_width: sides.percent_width,
        percent_max_width: limits.percent_max_width,
        limits: PixelLimits {
            width: (limits.min_width, limits.max_width),
            height: (limits.min_height, limits.max_height),
        },
        border_box: sizing.border_box(),
        horizontal_extras: if used.width_axis_unproven {
            0.0
        } else {
            horizontal_extras
        },
        vertical_extras,
        width_axis_unproven: used.width_axis_unproven,
        margins: (0.0, 0.0),
        baseline: atomic_baseline::Replaced::default(),
        align: inline_align::Align::default(),
        parent_rise: 0.0,
    })
}

/// The natural size of an image or a canvas in layout pixels.
fn natural_size(
    element: &sm::Element,
    style: &ComputedStyle,
    env: LayoutEnvironment,
) -> Option<(f64, f64)> {
    let size = match element.tag.as_str() {
        "img" => {
            let (width, height) = image_natural_sides(element, style, env);
            positive_pair(width, height)
        }
        "canvas" => replaced_intrinsic(element, style, env),
        _ => None,
    };
    let zoom = positive_zoom(env.zoom);
    size.map(|(width, height)| (width * zoom, height * zoom))
}

/// Content-sized form controls carry independent intrinsic dimensions, not an
/// intrinsic ratio: an automatic height stays the content height at any width.
fn natural_ratio(element: &sm::Element, natural: Option<(f64, f64)>) -> Option<f64> {
    let sides = match element.tag.as_str() {
        "img" => natural.or_else(|| {
            positive_pair(
                number_prop(element, "width"),
                number_prop(element, "height"),
            )
        }),
        "svg" => natural.or_else(|| view_box_size(element)),
        "canvas" => natural,
        _ => None,
    };
    sides.map(|(width, height)| width / height)
}

fn view_box_size(element: &sm::Element) -> Option<(f64, f64)> {
    let view_box = element.props.get("viewBox").and_then(literal_expr)?;
    let parts: Vec<f64> = view_box
        .split(|ch: char| ch.is_whitespace() || ch == ',')
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .collect();
    (parts.len() == 4)
        .then(|| positive_pair(Some(parts[2]), Some(parts[3])))
        .flatten()
}

impl Sizing<'_> {
    fn border_box(&self) -> bool {
        keyword(&self.style.values, sm::StyleProperty::BoxSizing) == Some("border-box")
    }

    /// The content part of a side that the styles set to `px`.
    fn content(&self, px: f64, extras: f64) -> f64 {
        if self.border_box() {
            (px - extras).max(0.0)
        } else {
            px
        }
    }

    /// The length a style, or else a presentational attribute, sets.
    fn specified(&self, property: sm::StyleProperty, attribute: &str) -> ReplacedLength {
        let (env, font_size) = (self.env, self.query.font_size);
        if let Some(value) = self.style.values.get(&property) {
            return replaced_length(Some(value), env, font_size);
        }
        match self.element.tag.as_str() {
            "svg" => {
                svg_dimension_attribute(self.element, attribute, env, font_size).zoomed(env.zoom)
            }
            "img" => dimension_attribute(self.element, attribute).zoomed(env.zoom),
            _ => ReplacedLength::Auto,
        }
    }

    fn specified_sides(&self) -> Result<Sides, String> {
        let (horizontal_extras, vertical_extras) = self.query.extras;
        let mut percent_width = None;
        let width = match self.specified(sm::StyleProperty::Width, "width") {
            ReplacedLength::Px(px) => Some(self.content(px, horizontal_extras)),
            ReplacedLength::Auto => None,
            ReplacedLength::Percent(fraction) => {
                percent_width = Some(fraction);
                None
            }
            ReplacedLength::Unknown => return Err("width is not a proven length".to_owned()),
        };
        let height = match self.specified(sm::StyleProperty::Height, "height") {
            ReplacedLength::Px(px) => Some(self.content(px, vertical_extras)),
            ReplacedLength::Auto => None,
            ReplacedLength::Percent(_) | ReplacedLength::Unknown => {
                return Err("height is not a proven length".to_owned());
            }
        };
        Ok(Sides {
            width,
            height,
            width_auto: width.is_none(),
            height_auto: height.is_none(),
            percent_width,
        })
    }

    /// Fills open sides from the ratio, the natural size or the contents of a control.
    fn fill_open_sides(&self, sides: &mut Sides) {
        let control = self.query.control_intrinsic;
        if sides.width.is_none() {
            sides.width = sides
                .height
                .zip(self.ratio)
                .map(|(height, ratio)| height * ratio)
                .or(self.natural.map(|(width, _)| width))
                .or(control.and_then(|control| {
                    control
                        .width
                        .as_ref()
                        .ok()
                        .copied()
                        .or(control.fallback_width.filter(|_| self.ratio.is_none()))
                }));
        }
        if sides.height.is_none() {
            sides.height = sides
                .width
                .zip(self.ratio)
                .map(|(width, ratio)| width / ratio)
                .or(self.natural.map(|(_, height)| height))
                .or(control.and_then(|control| control.height.as_ref().ok().copied()));
        }
    }

    /// CSS Images 3 §4.3.1: with no intrinsic dimension for a missing axis, the axis
    /// comes from the 300×150 default object size. SVG 2 §8.12 makes the viewBox the
    /// intrinsic ratio; ratio-only unconstrained SVGs use the contain constraint.
    fn fill_open_svg_sides(&self, sides: &mut Sides) -> Result<(), String> {
        let zoom = positive_zoom(self.env.zoom);
        if sides.width.is_none() && sides.height.is_none() {
            let Some((default_width, default_height)) = svg_default_object_size(self.element)
            else {
                return Err("no intrinsic SVG size".to_owned());
            };
            // SVG 2 §8.12: a ratio-only SVG's automatic width negotiates as a percentage
            // width in normal flow. Keep it symbolic so line layout resolves it against the
            // containing block; shrink-to-fit atomic containers reject that circular proof.
            if self.ratio.is_some() && sides.percent_width.is_none() {
                sides.percent_width = Some(1.0);
            }
            sides.width = Some(default_width * zoom);
            sides.height = Some(default_height * zoom);
            return Ok(());
        }
        if sides.width.is_none() {
            sides.width = Some(300.0 * zoom);
        }
        if sides.height.is_none() {
            sides.height = sides
                .width
                .zip(self.ratio)
                .map(|(width, ratio)| width / ratio)
                .or(Some(150.0 * zoom));
        }
        Ok(())
    }

    /// Keeps `percent_width` for final fitting. This initial width is only the
    /// basis for measurement before the line is fitted to its containing block.
    fn resolve_percent_width(&self, sides: &mut Sides) {
        if sides.width.is_none()
            && !sides.height_auto
            && let (Some(fraction), Some(parent)) = (sides.percent_width, self.query.block_parent)
            && let Some(basis) = block_measurement_basis(
                self.element,
                parent,
                self.style,
                self.env,
                self.query.font_size,
            )
        {
            sides.width = Some(self.content(fraction * basis, self.query.extras.0));
        }
    }

    fn proven_size(&self, sides: &Sides) -> Result<Used, String> {
        let control = self.query.control_intrinsic;
        if sides.width.is_some()
            && sides.height.is_none()
            && let Some(Err(reason)) = control.map(|control| &control.height)
        {
            return Err(reason.clone());
        }
        match (sides.width, sides.height) {
            (Some(width), Some(height)) => Ok(Used {
                width,
                height,
                width_axis_unproven: false,
            }),
            (None, Some(height))
                if sides.percent_width.is_none()
                    && control.is_some_and(|control| control.width.is_err()) =>
            {
                // Keep the existing zero-width measure fallback, flagged as evidence
                // rather than as a proven intrinsic dimension. Ratio transfer would
                // make the proven height depend on that missing width.
                if self.ratio.is_some() {
                    return Err(
                        "control height depends on its unproven width through aspect-ratio"
                            .to_owned(),
                    );
                }
                Ok(Used {
                    width: 0.0,
                    height,
                    width_axis_unproven: true,
                })
            }
            _ => Err("no natural size and no definite CSS size".to_owned()),
        }
    }

    /// The length a limit sets, which must not be a percentage.
    fn definite(&self, property: sm::StyleProperty, extras: f64) -> Result<Option<f64>, String> {
        let value = self.style.values.get(&property);
        match replaced_length(value, self.env, self.query.font_size) {
            ReplacedLength::Px(px) => Ok(Some(self.content(px, extras))),
            ReplacedLength::Auto => Ok(None),
            ReplacedLength::Percent(_) | ReplacedLength::Unknown => {
                let name = serde_json::to_string(&property)
                    .unwrap_or_else(|_| "size".to_owned())
                    .trim_matches('"')
                    .to_owned();
                Err(format!("{name} is not a proven length"))
            }
        }
    }

    fn limits(&self) -> Result<Limits, String> {
        let (horizontal_extras, vertical_extras) = self.query.extras;
        let mut percent_max_width = None;
        let mut max_width = None;
        let value = self.style.values.get(&sm::StyleProperty::MaxWidth);
        match replaced_length(value, self.env, self.query.font_size) {
            ReplacedLength::Px(px) => max_width = Some(self.content(px, horizontal_extras)),
            ReplacedLength::Percent(fraction) => percent_max_width = Some(fraction),
            ReplacedLength::Auto => {}
            ReplacedLength::Unknown => return Err("max-width is not a proven length".to_owned()),
        }
        Ok(Limits {
            max_width,
            percent_max_width,
            min_width: self.definite(sm::StyleProperty::MinWidth, horizontal_extras)?,
            max_height: self.definite(sm::StyleProperty::MaxHeight, vertical_extras)?,
            min_height: self.definite(sm::StyleProperty::MinHeight, vertical_extras)?,
        })
    }
}

impl Limits {
    /// Keeps each side inside its limits. An automatic other side follows by the ratio.
    fn apply(&self, used: &mut Used, sides: &Sides, ratio: Option<f64>) {
        if !used.width_axis_unproven {
            let over = self.max_width.filter(|limit| used.width > *limit);
            used.limit_width(over, ratio.filter(|_| sides.height_auto));
            let under = self.min_width.filter(|limit| used.width < *limit);
            used.limit_width(under, ratio.filter(|_| sides.height_auto));
        }
        let over = self.max_height.filter(|limit| used.height > *limit);
        used.limit_height(over, ratio.filter(|_| sides.width_auto));
        let under = self.min_height.filter(|limit| used.height < *limit);
        used.limit_height(under, ratio.filter(|_| sides.width_auto));
    }
}

impl Used {
    fn limit_width(&mut self, limit: Option<f64>, ratio: Option<f64>) {
        let Some(limit) = limit else { return };
        self.width = limit;
        if let Some(ratio) = ratio {
            self.height = limit / ratio;
        }
    }

    fn limit_height(&mut self, limit: Option<f64>, ratio: Option<f64>) {
        let Some(limit) = limit else { return };
        self.height = limit;
        if let Some(ratio) = ratio {
            self.width = limit * ratio;
        }
    }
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
    let (width, height) = replaced.size_in(containing);
    replaced.width = width;
    replaced.height = height;
    replaced.percent_width = None;
    replaced.percent_max_width = None;
    Some(replaced)
}
