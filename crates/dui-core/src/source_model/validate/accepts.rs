//! Which style values each property accepts.

use super::value_type::{Scalar, ValueType};
use crate::source_model::clip_shape::{ClipShape, ClipShapeClip, ClipShapeReferenceBox};
use crate::source_model::fill::{FillBox, FillLayer};
use crate::source_model::length::LengthUnit;
use crate::source_model::property::StyleProperty;
use crate::source_model::value::StyleValue;

/// Which values a property takes. Unresolved values are accepted everywhere.
pub(crate) fn accepts(property: StyleProperty, value: &StyleValue) -> bool {
    if let Some(style) = property.simple() {
        return style.accepts(value);
    }
    if matches!(value, StyleValue::Unresolved { .. }) {
        return true;
    }
    match ValueType::of(property) {
        ValueType::Scalar(scalar) => accepts_scalar(property, scalar, value),
        ValueType::BackdropFilters => {
            accepts_scalar(property, Scalar::LENGTH, value)
                || matches!(value, StyleValue::Filters { .. })
        }
        structured => accepts_structured(structured, value),
    }
}

const NONE: &[&str] = &["none", "inherit"];
const AUTO: &[&str] = &["auto", "inherit"];
const INHERIT: &[&str] = &["inherit"];

fn accepts_structured(value_type: ValueType, value: &StyleValue) -> bool {
    let keyword = |allowed: &[&str]| matches!(value, StyleValue::Keyword { value } if allowed.contains(&value.as_str()));
    match value_type {
        ValueType::Scalar(_) | ValueType::BackdropFilters => false,
        ValueType::Tracks => matches!(value, StyleValue::Tracks { .. }),
        ValueType::GridAreas => {
            matches!(value, StyleValue::GridAreas { rows } if crate::source_model::grid_template_area_rects(rows).is_ok())
                || keyword(NONE)
        }
        ValueType::GridLineStart => {
            integer(value).is_some_and(|line| line >= 1.0) || accepts_named_grid_line(value)
        }
        ValueType::GridLineEnd => {
            integer(value).is_some_and(|line| line != 0.0) || accepts_named_grid_line(value)
        }
        ValueType::GridSpan => integer(value).is_some_and(|span| span >= 1.0) || keyword(INHERIT),
        ValueType::Transforms => matches!(value, StyleValue::Transforms { .. }),
        ValueType::FillLayers => {
            matches!(value, StyleValue::FillLayers { layers } if layers.iter().all(is_background_layer))
        }
        ValueType::ForegroundLayers => {
            matches!(value, StyleValue::FillLayers { layers } if layers.iter().all(is_background_layer))
                || keyword(NONE)
        }
        ValueType::MaskLayers => {
            matches!(value, StyleValue::FillLayers { layers } if layers.iter().all(is_mask_layer))
        }
        ValueType::Filters => matches!(value, StyleValue::Filters { .. }),
        ValueType::ListImage => matches!(value, StyleValue::Image { .. }) || keyword(NONE),
        // CSS Borders 4 §border-shape: one or two basic shapes, each with an optional box.
        ValueType::BorderShape => {
            matches!(value, StyleValue::ClipShape { clips } if (1..=2).contains(&clips.len()) && clips.iter().all(is_basic_shape))
                || keyword(NONE)
        }
        // A ray is a path, not an area, so it clips nothing.
        ValueType::ClipShape => {
            matches!(value, StyleValue::ClipShape { clips } if clips.iter().all(|clip| !matches!(clip.shape, ClipShape::Ray(_))))
                || keyword(INHERIT)
        }
        ValueType::OffsetPath => {
            // A box path is drawn in shares of a box, which an offset path does not have here.
            matches!(value, StyleValue::ClipShape { clips } if clips.len() == 1 && !matches!(clips[0].shape, ClipShape::BoxPath(_)))
                || keyword(NONE)
        }
        ValueType::WrapShape => {
            matches!(value, StyleValue::ClipShape { clips } if clips.len() == 1 && clips.iter().all(is_float_area))
                // CSS Shapes 1 §6.1: the alpha of an image or a gradient.
                || matches!(value, StyleValue::Image { .. })
                || keyword(NONE)
        }
        ValueType::Rectangle => {
            matches!(value, StyleValue::ClipShape { clips } if clips.len() == 1 && clips.iter().all(is_view_box))
                || keyword(NONE)
        }
        ValueType::ImageSlice => matches!(value, StyleValue::ImageSlice { .. }) || keyword(NONE),
        ValueType::ScrollbarColor => {
            matches!(value, StyleValue::ScrollbarColor { .. }) || keyword(AUTO)
        }
        // Both union properties are inherited (CSS Fonts 4 marks every input
        // inherited), so the renderer resolves an `inherit` request against
        // the parent chain like any other inherited property.
        ValueType::FontFeatures => {
            matches!(value, StyleValue::FontFeatures { .. }) || keyword(INHERIT)
        }
        ValueType::FontVariationAxes => {
            matches!(value, StyleValue::FontVariationAxes { .. }) || keyword(INHERIT)
        }
        ValueType::NineSlice => matches!(value, StyleValue::NineSlice { .. }) || keyword(NONE),
        ValueType::Reflection => matches!(value, StyleValue::Reflection { .. }) || keyword(NONE),
        ValueType::DashPattern => matches!(value, StyleValue::DashPattern { .. }) || keyword(NONE),
        ValueType::TextShadows => {
            matches!(value, StyleValue::TextShadows { .. }) || keyword(INHERIT)
        }
        ValueType::BorderSpacing => {
            matches!(value, StyleValue::BorderSpacing { .. }) || keyword(INHERIT)
        }
        ValueType::Position => matches!(value, StyleValue::Position { .. }) || keyword(INHERIT),
        ValueType::BackgroundClip => keyword(&[
            "border-box",
            "padding-box",
            "content-box",
            "text",
            "inherit",
        ]),
        ValueType::TextDecorationLine => {
            matches!(value, StyleValue::Keyword { value } if canonical_ordered_keywords(value, &["underline", "overline", "line-through"]))
                || keyword(NONE)
        }
        ValueType::UnderlinePosition => {
            matches!(value, StyleValue::Keyword { value } if underline_position_keywords(value))
                || keyword(INHERIT)
        }
    }
}

fn accepts_scalar(property: StyleProperty, scalar: Scalar, value: &StyleValue) -> bool {
    use StyleProperty as P;
    let percent = !matches!(
        property,
        P::ColumnWidth | P::TabSize | P::OutlineWidth | P::OutlineOffset
    );
    match value {
        StyleValue::Length { value, unit } => {
            scalar.length
                && (percent || *unit != LengthUnit::Percent)
                && (!matches!(property, P::TabSize | P::OutlineWidth | P::StrokeWidth)
                    || (value.is_finite() && *value >= 0.0))
        }
        StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            let lengths = [min, preferred, max];
            scalar.length
                && (percent
                    || lengths
                        .iter()
                        .all(|length| length.unit != LengthUnit::Percent))
                && (!matches!(property, P::TabSize | P::OutlineWidth)
                    || lengths.iter().all(|length| length.value >= 0.0))
        }
        StyleValue::LengthExpression { expression } => {
            scalar.length
                && (!matches!(property, P::ColumnWidth | P::TabSize)
                    || !expression.contains_percentage())
        }
        StyleValue::Number { value } => scalar.number && accepts_number(property, *value),
        StyleValue::Color { .. } => scalar.color,
        StyleValue::Keyword { value } => {
            value == "inherit"
                || scalar
                    .keywords
                    .is_none_or(|allowed| allowed.contains(&value.as_str()))
        }
        StyleValue::Unresolved { .. } => true,
        StyleValue::BorderSpacing { .. }
        | StyleValue::TextShadows { .. }
        | StyleValue::Tracks { .. }
        | StyleValue::GridAreas { .. }
        | StyleValue::GridLine { .. }
        | StyleValue::Transforms { .. }
        | StyleValue::FillLayers { .. }
        | StyleValue::Filters { .. }
        | StyleValue::Image { .. }
        | StyleValue::ClipShape { .. }
        | StyleValue::ScrollbarColor { .. }
        | StyleValue::FontFeatures { .. }
        | StyleValue::FontVariationAxes { .. }
        | StyleValue::DashPattern { .. }
        | StyleValue::NineSlice { .. }
        | StyleValue::ImageSlice { .. }
        | StyleValue::Reflection { .. }
        | StyleValue::Position { .. }
        | StyleValue::Token { .. } => false,
    }
}

fn accepts_number(property: StyleProperty, value: f64) -> bool {
    use StyleProperty as P;
    let non_negative = value.is_finite() && value >= 0.0;
    (!matches!(property, P::Order | P::ZIndex) || value.fract() == 0.0)
        && (!matches!(property, P::AspectRatio) || (value.is_finite() && value > 0.0))
        && (!matches!(property, P::TabSize | P::Zoom | P::StrokeMiterlimit) || non_negative)
        && (!matches!(property, P::ColumnCount | P::MaxLines)
            || (value.is_finite() && value >= 1.0 && value.fract() == 0.0))
        && (!matches!(property, P::FillOpacity | P::StrokeOpacity)
            || (non_negative && value <= 1.0))
}

fn integer(value: &StyleValue) -> Option<f64> {
    if let StyleValue::Number { value } = value
        && value.is_finite()
        && value.fract() == 0.0
    {
        Some(*value)
    } else {
        None
    }
}

fn accepts_named_grid_line(value: &StyleValue) -> bool {
    if let StyleValue::GridLine { name, index, span } = value {
        return crate::source_model::is_valid_grid_line_name(name)
            && match (*span, *index) {
                (true, Some(n)) => n >= 1,
                (false, Some(n)) => n != 0,
                (_, None) => true,
            };
    }
    matches!(value, StyleValue::Keyword { value } if AUTO.contains(&value.as_str()) || grid_span_keyword(value))
}

fn is_background_layer(layer: &FillLayer) -> bool {
    layer.mode.is_none()
        && layer.composite.is_none()
        && layer.clip != Some(FillBox::NoClip)
        && layer.origin != Some(FillBox::NoClip)
}

fn is_mask_layer(layer: &FillLayer) -> bool {
    layer.blend_mode.is_none() && layer.origin != Some(FillBox::NoClip)
}

fn is_basic_shape(clip: &ClipShapeClip) -> bool {
    match clip.shape {
        ClipShape::Inset(_)
        | ClipShape::Xywh(_)
        | ClipShape::Rect(_)
        | ClipShape::Circle(_)
        | ClipShape::Ellipse(_)
        | ClipShape::Polygon(_)
        | ClipShape::Path(_)
        | ClipShape::BoxPath(_) => true,
        ClipShape::Box(_) | ClipShape::Ray(_) => false,
    }
}

/// CSS Shapes 1 §6.1: a float area is an area, so a ray, which is a path, is no
/// float shape; nor are the SVG boxes, which a float does not have.
fn is_float_area(clip: &ClipShapeClip) -> bool {
    wrap_shape_box(clip.reference_box)
        && match &clip.shape {
            ClipShape::Box(shaped) => wrap_shape_box(Some(shaped.shaped_box)),
            ClipShape::Inset(_)
            | ClipShape::Xywh(_)
            | ClipShape::Rect(_)
            | ClipShape::Circle(_)
            | ClipShape::Ellipse(_)
            | ClipShape::Polygon(_)
            | ClipShape::Path(_) => true,
            ClipShape::BoxPath(_) | ClipShape::Ray(_) => false,
        }
}

/// CSS Images 5 §object-view-box: a <basic-shape-rect> with no box.
fn is_view_box(clip: &ClipShapeClip) -> bool {
    clip.reference_box.is_none()
        && matches!(
            clip.shape,
            ClipShape::Inset(_) | ClipShape::Xywh(_) | ClipShape::Rect(_)
        )
}

pub(super) fn accepts_refinement(property: StyleProperty, value: &StyleValue) -> bool {
    if accepts(property, value) {
        return true;
    }
    property == StyleProperty::TextDecorationThickness
        && matches!(
            value,
            StyleValue::Keyword { value } if value == "auto" || value == "from-font"
        )
}

fn underline_position_keywords(value: &str) -> bool {
    let tokens = value.split_ascii_whitespace().collect::<Vec<_>>();
    match tokens.as_slice() {
        ["auto"] | ["from-font"] | ["under"] | ["left"] | ["right"] => true,
        [base, side] => matches!(*base, "from-font" | "under") && matches!(*side, "left" | "right"),
        _ => false,
    }
}

fn canonical_ordered_keywords(value: &str, order: &[&str]) -> bool {
    let tokens = value.split_ascii_whitespace().collect::<Vec<_>>();
    if tokens.is_empty() || tokens.len() > order.len() {
        return false;
    }
    let mut position = 0usize;
    for token in tokens {
        let Some(found) = order.iter().position(|candidate| *candidate == token) else {
            return false;
        };
        if found < position {
            return false;
        }
        position = found + 1;
    }
    true
}

fn grid_span_keyword(value: &str) -> bool {
    value
        .strip_prefix("span ")
        .and_then(|span| span.parse::<i32>().ok())
        .is_some_and(|span| span >= 1)
}

/// `<shape-box>` of CSS Shapes 1 §6.1: the four CSS boxes. Absent is the margin box.
fn wrap_shape_box(reference: Option<ClipShapeReferenceBox>) -> bool {
    use ClipShapeReferenceBox as B;
    match reference {
        None | Some(B::MarginBox | B::BorderBox | B::PaddingBox | B::ContentBox) => true,
        Some(B::FillBox | B::StrokeBox | B::ViewBox) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::accepts;
    use crate::source_model::{StyleProperty, StyleValue};

    #[test]
    fn zoom_accepts_only_nonnegative_finite_numbers_or_inherit() {
        for value in [0.0, 0.5, 1.0, 2.0] {
            assert!(accepts(StyleProperty::Zoom, &StyleValue::Number { value }));
        }
        assert!(!accepts(
            StyleProperty::Zoom,
            &StyleValue::Number { value: -0.5 }
        ));
        assert!(accepts(
            StyleProperty::Zoom,
            &StyleValue::Keyword {
                value: "inherit".to_owned()
            }
        ));
    }

    #[test]
    fn word_spacing_takes_a_length_or_a_part_of_the_font_size() {
        // CSS Text 4 §8.1: a percentage counts from the used font size.
        use crate::source_model::LengthUnit;
        let accepts_unit = |unit| {
            accepts(
                StyleProperty::WordSpacing,
                &StyleValue::Length { value: -1., unit },
            )
        };
        assert!(accepts_unit(LengthUnit::Px));
        assert!(accepts_unit(LengthUnit::Percent));
    }

    #[test]
    fn outline_values_follow_their_css_ui_value_types() {
        use crate::source_model::LengthUnit;
        let length = |value, unit| StyleValue::Length { value, unit };
        let keyword = |value: &str| StyleValue::Keyword {
            value: value.to_owned(),
        };
        assert!(accepts(
            StyleProperty::OutlineColor,
            &StyleValue::Color {
                value: "#112233".into(),
                css: None,
            }
        ));
        for style in [
            "none", "dotted", "dashed", "solid", "double", "groove", "ridge", "inset", "outset",
        ] {
            assert!(accepts(StyleProperty::OutlineStyle, &keyword(style)));
        }
        for width in ["thin", "medium", "thick"] {
            assert!(!accepts(StyleProperty::OutlineWidth, &keyword(width)));
        }
        assert!(accepts(
            StyleProperty::OutlineWidth,
            &length(2.0, LengthUnit::Px)
        ));
        assert!(accepts(
            StyleProperty::OutlineOffset,
            &length(-2.0, LengthUnit::Px)
        ));
        assert!(accepts(StyleProperty::OutlineStyle, &keyword("inherit")));
        assert!(accepts(StyleProperty::OutlineStyle, &keyword("auto")));
        assert!(!accepts(StyleProperty::OutlineColor, &keyword("auto")));
        assert!(!accepts(StyleProperty::OutlineColor, &keyword("invert")));
        assert!(!accepts(
            StyleProperty::OutlineWidth,
            &length(-1.0, LengthUnit::Px)
        ));
        assert!(!accepts(
            StyleProperty::OutlineWidth,
            &length(10.0, LengthUnit::Percent)
        ));
        assert!(!accepts(
            StyleProperty::OutlineOffset,
            &length(10.0, LengthUnit::Percent)
        ));
    }

    #[test]
    fn a_clip_shape_can_be_inherited() {
        let keyword = |value: &str| StyleValue::Keyword {
            value: value.into(),
        };
        assert!(accepts(StyleProperty::ClipShape, &keyword("inherit")));
        assert!(!accepts(StyleProperty::ClipShape, &keyword("circle")));
    }
}
