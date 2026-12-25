//! Inherited vector styles. Expansion copies a parent's inherited value onto an element
//! that has no declaration of its own (CSS Cascade 5 §7.2). For the styles only drawings
//! use, the copy records that it is inherited: a drawing leaves them to its own
//! inheritance, because an element a `use` instantiates takes them from the `use`, not
//! from where it is defined (SVG 2 §5.6.2). Inside a drawing the text color is one of them,
//! since `currentcolor` paints take it.

use dui_core::source_model as sm;

/// Whether an inherited copy of `property` records its inheritance: the inherited styles
/// that only drawings use, and the color `in_drawing`.
pub(super) fn recorded(property: sm::StyleProperty, in_drawing: bool) -> bool {
    use sm::StyleProperty as P;
    if property == P::Color {
        return in_drawing;
    }
    matches!(
        property,
        P::FillPaint
            | P::FillOpacity
            | P::FillRule
            | P::StrokePaint
            | P::StrokeWidth
            | P::StrokeLineCap
            | P::StrokeLineJoin
            | P::StrokeMiterlimit
            | P::StrokeDashArray
            | P::StrokeDashOffset
            | P::StrokeOpacity
            | P::ClipFillRule
            | P::PaintOrder
            | P::TextAnchor
            | P::DominantBaseline
            | P::EdgeRendering
            | P::VectorColorInterpolation
            | P::FilterColorSpace
            | P::PathMarkerStart
            | P::PathMarkerMid
            | P::PathMarkerEnd
    )
}
