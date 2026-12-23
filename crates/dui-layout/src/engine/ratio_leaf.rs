//! The size of a leaf with an aspect ratio.

use taffy::{
    AbsoluteAxis, AvailableSpace, BoxSizing, LayoutInput, LayoutOutput, MaybeResolve,
    ResolveOrZero, SizingMode,
    prelude::{Size, Style},
};

/// A width or a height with its limits, of the border box.
struct Extent {
    own: Option<f32>,
    least: Option<f32>,
    most: f32,
}

impl Extent {
    fn of(style: &Style, axis: AbsoluteAxis, parent: Size<Option<f32>>, outside: f32) -> Self {
        let calc = |_, _| 0.0;
        let outer = |value: Option<f32>| value.map(|value| value + outside);
        Self {
            own: outer(style.size.maybe_resolve(parent, calc).get_abs(axis)),
            least: outer(style.min_size.maybe_resolve(parent, calc).get_abs(axis)),
            most: outer(style.max_size.maybe_resolve(parent, calc).get_abs(axis))
                .unwrap_or(f32::INFINITY),
        }
    }

    fn limit(&self, value: f32) -> f32 {
        value.min(self.most).max(self.least.unwrap_or(0.0))
    }
}

/// The solver ends with a height of at least the width by the ratio, whatever the style says.
/// A height of its own and the limits go before the ratio (CSS Sizing 4 §5.1).
pub(super) fn limited(
    mut output: LayoutOutput,
    inputs: LayoutInput,
    style: &Style,
) -> LayoutOutput {
    let Some(ratio) = style.aspect_ratio else {
        return output;
    };
    let calc = |_, _| 0.0;
    let across = inputs.parent_size.width;
    let edges =
        style.padding.resolve_or_zero(across, calc) + style.border.resolve_or_zero(across, calc);
    let edges = edges.sum_axes();
    let outside = if style.box_sizing == BoxSizing::ContentBox {
        edges
    } else {
        Size::ZERO
    };
    if inputs.sizing_mode == SizingMode::ContentSize {
        for main in [AbsoluteAxis::Horizontal, AbsoluteAxis::Vertical] {
            if let Some(least) = suggested(inputs, style, main, ratio, outside) {
                match main {
                    AbsoluteAxis::Horizontal => output.size.width = output.size.width.max(least),
                    AbsoluteAxis::Vertical => output.size.height = output.size.height.max(least),
                }
            }
        }
        return output;
    }
    let height = Extent::of(
        style,
        AbsoluteAxis::Vertical,
        inputs.parent_size,
        outside.height,
    );
    let own = inputs.known_dimensions.height.or(height.own);
    output.size.height = height
        .limit(own.unwrap_or(output.size.height))
        .max(edges.height);
    output
}

/// The least size that the other side gives a flex item through the ratio: the solver asks for
/// it with the content alone (Flexbox §4.5, content size suggestion).
fn suggested(
    inputs: LayoutInput,
    style: &Style,
    main: AbsoluteAxis,
    ratio: f32,
    outside: Size<f32>,
) -> Option<f32> {
    if inputs.known_dimensions.get_abs(main).is_some()
        || inputs.available_space.get_abs(main) != AvailableSpace::MinContent
    {
        return None;
    }
    let cross = main.other_axis();
    let other = Extent::of(style, cross, inputs.parent_size, outside.get_abs(cross));
    // Without any size of its own a known side is that of a stretched item. Otherwise it is
    // what the solver made of the main size, which the item need not get.
    let stretched = inputs
        .known_dimensions
        .get_abs(cross)
        .filter(|_| style.size.get_abs(main).is_auto());
    let known = other
        .own
        .or(stretched)
        .map(|own| other.limit(own))
        .or(other.least)?;
    let inner = (known - outside.get_abs(cross)).max(0.0);
    let through = match main {
        AbsoluteAxis::Horizontal => inner * ratio,
        AbsoluteAxis::Vertical => inner / ratio,
    };
    Some(through + outside.get_abs(main))
}
