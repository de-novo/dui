//! The inherited model properties.

use dui_core::source_model as sm;

const TYPED_INHERITED_PROPERTIES: [sm::StyleProperty; 37] = [
    sm::StyleProperty::FontFamily,
    sm::StyleProperty::FontSize,
    sm::StyleProperty::Color,
    sm::StyleProperty::ScrollbarColor,
    sm::StyleProperty::FontStyle,
    sm::StyleProperty::FontWeight,
    sm::StyleProperty::LetterSpacing,
    sm::StyleProperty::WordSpacing,
    sm::StyleProperty::TextShadow,
    sm::StyleProperty::LineHeight,
    sm::StyleProperty::TextAlign,
    sm::StyleProperty::TextTransform,
    sm::StyleProperty::WhiteSpace,
    sm::StyleProperty::WordBreak,
    sm::StyleProperty::OverflowWrap,
    sm::StyleProperty::Visibility,
    sm::StyleProperty::TabSize,
    sm::StyleProperty::TextIndent,
    sm::StyleProperty::LineBreakStrategy,
    sm::StyleProperty::CaptionSide,
    sm::StyleProperty::BorderSpacing,
    sm::StyleProperty::ListStyleType,
    sm::StyleProperty::ListStyleImage,
    sm::StyleProperty::ListStylePosition,
    sm::StyleProperty::TextUnderlineOffset,
    sm::StyleProperty::TextUnderlinePosition,
    sm::StyleProperty::TextDecorationSkipInk,
    sm::StyleProperty::FillPaint,
    sm::StyleProperty::FillOpacity,
    sm::StyleProperty::StrokePaint,
    sm::StyleProperty::StrokeWidth,
    sm::StyleProperty::StrokeLineCap,
    sm::StyleProperty::StrokeLineJoin,
    sm::StyleProperty::StrokeMiterlimit,
    sm::StyleProperty::StrokeDashArray,
    sm::StyleProperty::StrokeDashOffset,
    sm::StyleProperty::StrokeOpacity,
];

/// Every inherited model property. The font family comes first because the default font size
/// depends on it, and the font size next because other inherited lengths are computed
/// against it.
pub(super) fn inherited_properties() -> impl Iterator<Item = sm::StyleProperty> {
    TYPED_INHERITED_PROPERTIES.into_iter().chain(
        sm::SIMPLE_STYLES
            .iter()
            .filter(|style| style.inherited)
            .map(|style| style.property),
    )
}

pub(crate) fn is_inherited_property(property: sm::StyleProperty) -> bool {
    property.simple().map_or_else(
        || TYPED_INHERITED_PROPERTIES.contains(&property),
        |style| style.inherited,
    )
}
