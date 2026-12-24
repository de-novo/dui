//! The content box of a solver result.

pub(super) fn layout_content_width(layout: &taffy::Layout) -> f64 {
    (f64::from(layout.size.width)
        - f64::from(layout.border.left)
        - f64::from(layout.border.right)
        - f64::from(layout.padding.left)
        - f64::from(layout.padding.right))
    .max(0.0)
}

pub(super) fn layout_content_height(layout: &taffy::Layout) -> f64 {
    (f64::from(layout.size.height)
        - f64::from(layout.border.top)
        - f64::from(layout.border.bottom)
        - f64::from(layout.padding.top)
        - f64::from(layout.padding.bottom))
    .max(0.0)
}
