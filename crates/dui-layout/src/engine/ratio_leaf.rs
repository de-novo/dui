//! The height of a leaf with an aspect ratio.

use taffy::{
    BoxSizing, LayoutInput, LayoutOutput, MaybeResolve, ResolveOrZero, SizingMode,
    prelude::{Size, Style},
};

/// The solver ends with a height of at least the width by the ratio, whatever the style says.
/// A height of its own and the limits go before the ratio (CSS Sizing 4 §5.1). It also takes
/// the height from the width that the style gives before that width meets its own limits,
/// while the ratio asks for the limited one.
pub(super) fn limited(
    mut output: LayoutOutput,
    inputs: LayoutInput,
    style: &Style,
) -> LayoutOutput {
    let Some(ratio) = style.aspect_ratio else {
        return output;
    };
    if inputs.sizing_mode == SizingMode::ContentSize {
        return output;
    }
    let calc = |_, _| 0.0;
    let across = inputs.parent_size.width;
    let edges =
        style.padding.resolve_or_zero(across, calc) + style.border.resolve_or_zero(across, calc);
    let Size {
        width: side_edges,
        height: edges,
    } = edges.sum_axes();
    let (beside, outside) = if style.box_sizing == BoxSizing::ContentBox {
        (side_edges, edges)
    } else {
        (0.0, 0.0)
    };
    let parent = inputs.parent_size;
    let own = style.size.maybe_resolve(parent, calc);
    let limited_width = output.size.width;
    let from_width = own
        .width
        .filter(|width| (width + beside - limited_width).abs() > 0.01)
        .map(|_| ((limited_width - beside) / ratio).max(0.0) + outside);
    let least = style.min_size.maybe_resolve(parent, calc).height;
    let most = style.max_size.maybe_resolve(parent, calc).height;
    let height = (inputs.known_dimensions.height)
        .or(own.height.map(|own| own + outside))
        .or(from_width)
        .unwrap_or(output.size.height);
    output.size.height = height
        .min(most.map_or(f32::INFINITY, |most| most + outside))
        .max(least.map_or(0.0, |least| least + outside))
        .max(edges);
    output
}
