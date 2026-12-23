//! The height of a leaf with an aspect ratio.

use taffy::{
    BoxSizing, LayoutInput, LayoutOutput, MaybeResolve, ResolveOrZero, SizingMode, prelude::Style,
};

/// The solver ends with a height of at least the width by the ratio, whatever the style says.
/// A height of its own and the limits go before the ratio (CSS Sizing 4 §5.1).
pub(super) fn limited(
    mut output: LayoutOutput,
    inputs: LayoutInput,
    style: &Style,
) -> LayoutOutput {
    if style.aspect_ratio.is_none() || inputs.sizing_mode == SizingMode::ContentSize {
        return output;
    }
    let calc = |_, _| 0.0;
    let across = inputs.parent_size.width;
    let edges =
        style.padding.resolve_or_zero(across, calc) + style.border.resolve_or_zero(across, calc);
    let edges = edges.sum_axes().height;
    let outside = if style.box_sizing == BoxSizing::ContentBox {
        edges
    } else {
        0.0
    };
    let parent = inputs.parent_size;
    let own = style.size.maybe_resolve(parent, calc).height;
    let least = style.min_size.maybe_resolve(parent, calc).height;
    let most = style.max_size.maybe_resolve(parent, calc).height;
    let height = (inputs.known_dimensions.height)
        .or(own.map(|own| own + outside))
        .unwrap_or(output.size.height);
    output.size.height = height
        .min(most.map_or(f32::INFINITY, |most| most + outside))
        .max(least.map_or(0.0, |least| least + outside))
        .max(edges);
    output
}
