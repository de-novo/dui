//! The offset of a relatively positioned box from its place in the flow (CSS 2 §9.4.3).
//!
//! The box is drawn moved, but the boxes around it are laid out as if it were not: a
//! relatively positioned float shortens the lines beside its unmoved place.

/// The relative offset `(x, y)` taffy applied to a box, in CSS px. `top` wins over
/// `bottom` and `left` over `right`; a percentage or an unresolved length counts as zero.
pub(super) fn of(style: &taffy::Style) -> (f64, f64) {
    if style.position != taffy::Position::Relative {
        return (0.0, 0.0);
    }
    let length = |value: taffy::LengthPercentageAuto| {
        value
            .resolve_to_option(f32::NAN, |_, _| f32::NAN)
            .filter(|value| value.is_finite())
            .map(f64::from)
    };
    let inset = style.inset;
    let x = length(inset.left)
        .or_else(|| length(inset.right).map(|right| -right))
        .unwrap_or(0.0);
    let y = length(inset.top)
        .or_else(|| length(inset.bottom).map(|bottom| -bottom))
        .unwrap_or(0.0);
    (x, y)
}
