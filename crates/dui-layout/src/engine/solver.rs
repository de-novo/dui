//! Runs the solver with the measurement of every leaf.

use super::{
    inline::{
        items::InlineToken,
        lines::{InlineMeasureOptions, measure_inline_tokens_with_indent},
    },
    leaf_context::{FloatRect, IntrinsicSize, LeafContext},
    output::LayoutError,
    ratio_leaf,
    text_style::container_fallback_line_height,
    text_width_rounding,
    tree_build::item_context::ItemContext,
};
use crate::measure::TextMeasurer;
use taffy::{
    AvailableSpace, Baselines, LayoutInput as TaffyInput, NodeId, TraversePartialTree,
    compute_leaf_layout,
    prelude::{Dimension, Position, Size, Style, TaffyTree},
};

pub(super) fn measure_block_cell(
    tree: &mut TaffyTree<LeafContext>,
    cell: NodeId,
    measurer: &mut dyn TextMeasurer,
) -> Result<(f64, f64), LayoutError> {
    // Intrinsic flex sizing uses a scroll item's basis directly. A definite
    // minimum still constrains its contribution. Clamp only for the probes:
    // changing the basis during final layout would redistribute free space.
    let mut restore = Vec::new();
    let mut pending = vec![cell];
    while let Some(parent) = pending.pop() {
        let row = ItemContext::children_of(tree.style(parent)?) == ItemContext::FlexRow;
        for child in tree.children(parent)? {
            let style = tree.style(child)?;
            if matches!(style.position, Position::Absolute | Position::Fixed) {
                continue;
            }
            if row
                && (style.overflow.x.is_scroll_container()
                    || style.overflow.y.is_scroll_container())
                && let Some(minimum) = Dimension::from(style.min_size.width).into_option()
                && style
                    .flex_basis
                    .into_option()
                    .is_some_and(|basis| basis < minimum)
            {
                let mut probe = style.clone();
                probe.flex_basis = Dimension::length(minimum);
                restore.push((child, style.clone()));
                tree.set_style(child, probe)?;
            }
            if tree.child_count(child) > 0 {
                pending.push(child);
            }
        }
    }
    let mut measure = |width| -> Result<f64, LayoutError> {
        compute_tree_layout(
            tree,
            cell,
            Size {
                width,
                height: AvailableSpace::MaxContent,
            },
            measurer,
        )?;
        Ok(f64::from(tree.layout(cell)?.size.width))
    };
    let min_content = measure(AvailableSpace::MinContent)?;
    let max_content = measure(AvailableSpace::MaxContent)?.max(min_content);
    for (child, style) in restore {
        tree.set_style(child, style)?;
    }
    Ok((min_content, max_content))
}

/// The size of an image or a control with the sides the solver knows.
fn intrinsic_size(
    context: &LeafContext,
    intrinsic: IntrinsicSize,
    known: Size<Option<f32>>,
    available: Size<AvailableSpace>,
) -> Size<f32> {
    // An unknown axis is not evidence. Controls keep main's
    // existing zero-box fallback in the measure result only;
    // their unresolved entry, not this fallback, is the fact.
    let natural_width = intrinsic.width.unwrap_or(0.0);
    let natural_height = intrinsic.height.unwrap_or(0.0);
    // A zero natural axis carries no aspect ratio. Keep the
    // independent axis, including zero, instead of transferring
    // a known width into the height of a control or vice versa.
    let ratio = if intrinsic.pair().is_some() && natural_width > 0.0 && natural_height > 0.0 {
        Some(natural_height / natural_width)
    } else {
        None
    };
    match (known.width, known.height) {
        (Some(width), Some(height)) => Size { width, height },
        (Some(width), None) => Size {
            width,
            height: ratio.map_or(natural_height as f32, |r| width * r as f32),
        },
        (None, Some(height)) => Size {
            width: ratio.map_or(natural_width as f32, |r| height / r as f32),
            height,
        },
        (None, None) => {
            let available_width = context
                .replaced_shrink_to_available
                .then(|| available.width.into_option().map(f64::from))
                .flatten()
                .filter(|width| width.is_finite() && *width >= 0.0);
            if intrinsic.only_ratio {
                // Its width is a share of a room that is not known here, which counts as zero.
                return Size::ZERO;
            }
            let width = available_width
                .map_or(natural_width, |limit| natural_width.min(limit))
                .max(0.0);
            Size {
                width: width as f32,
                height: ratio.map_or(natural_height, |r| width * r).max(0.0) as f32,
            }
        }
    }
}

/// The width that the text of a leaf is broken in.
#[derive(Clone, Copy)]
struct TextWidth {
    limit: Option<f64>,
    min_content: bool,
}

impl TextWidth {
    fn of(context: &LeafContext, available: Size<AvailableSpace>) -> Self {
        let min_content = !context.no_wrap && matches!(available.width, AvailableSpace::MinContent);
        // Text that is fitted to its line gets another height there, also when it does not wrap.
        let fitted = context
            .inline_tokens
            .first()
            .is_some_and(|first| first.fit.is_some());
        let limit = if context.no_wrap && !fitted {
            None
        } else if min_content {
            Some(0.0)
        } else {
            available.width.into_option().map(f64::from)
        };
        Self {
            limit: limit.map(|width| (width - context.measure_insets.width).max(0.0)),
            min_content,
        }
    }
}

/// The size of the broken tokens of a leaf.
fn token_size(
    context: &LeafContext,
    width: TextWidth,
    line_height: f64,
    floats: &[FloatRect],
    max_lines: Option<usize>,
) -> (f64, f64) {
    // Taffy has already subtracted padding and border from a definite
    // available width. That is exactly the block container's own
    // inline-axis inner size required by CSS Text 3 §8.1.
    let intrinsic = width.min_content || width.limit.is_none();
    let first_line_indent = context
        .text_indent
        .as_ref()
        .and_then(|indent| indent.px(width.limit, intrinsic))
        .unwrap_or(0.0);
    measure_inline_tokens_with_indent(
        &context.inline_tokens,
        width.limit,
        width.min_content,
        context.no_wrap,
        line_height,
        floats,
        InlineMeasureOptions {
            first_line_indent,
            max_lines,
            strut: Some(context.container_strut),
        },
    )
}

/// The size of the text of a leaf. `shrinks` is a box that is as wide as its text.
fn text_size(
    context: &LeafContext,
    available: Size<AvailableSpace>,
    shrinks: bool,
    measurer: &mut dyn TextMeasurer,
) -> (f64, f64) {
    let width = TextWidth::of(context, available);
    let line_height =
        container_fallback_line_height(&context.style, context.container_normal_line_height);
    let min_height = f64::from(context.min_lines) * line_height;
    if context.inline_tokens.is_empty() {
        let mut measured = measurer.measure(&context.text, &context.style, width.limit);
        if width.min_content && measured.width > 0.0 {
            measured = measurer.measure(&context.text, &context.style, Some(measured.width));
        }
        return (measured.width, measured.height.max(min_height));
    }
    let floats = &context.float_rects;
    let (mut used, height) = token_size(context, width, line_height, floats, context.max_lines);
    // CSS 2.1 §10.3.5: the preferred width breaks no line, so the floats stand beside the text.
    if !width.min_content && width.limit.is_none() && used > 0.0 {
        used += context.floats_on_line;
    }
    // The end of a cut text takes the room of its line, not only that of the words that fit.
    let cut = || {
        context.fills_last_line && token_size(context, width, line_height, floats, None).1 > height
    };
    if shrinks
        && !width.min_content
        && (!context.longest_line || cut())
        && let Some(limit) = width.limit
    {
        // The longest wrapped line can be shorter than the available
        // width. Shrink-to-fit clamps max-content, not that line. Width counts every
        // line; only the discarded height would stop at the clamp point.
        let natural = TextWidth {
            limit: None,
            min_content: false,
        };
        let (natural, _) = token_size(context, natural, line_height, &[], context.max_lines);
        // A percentage of the line counts as `auto` in the width of the box around it (CSS
        // Sizing 3 §5.2.1), so the line that is filled by one says nothing about that width.
        let filled = |token: &InlineToken| {
            (token.replaced).is_some_and(|own| own.own_width_unknown || own.percent_width.is_some())
        };
        if context.inline_tokens.iter().any(filled) {
            let smallest = TextWidth {
                limit: Some(0.0),
                min_content: true,
            };
            used = token_size(context, smallest, line_height, &[], context.max_lines).0;
        }
        used = used.max(natural.min(limit));
    }
    (used, height.max(min_height))
}

/// The size of the content of a leaf with the sides the solver knows.
fn leaf_size(
    context: &LeafContext,
    known: Size<Option<f32>>,
    available: Size<AvailableSpace>,
    style: &Style,
    measurer: &mut dyn TextMeasurer,
) -> Size<f32> {
    let known = context.contained_known(known);
    if context.contained_size.is_some()
        && let Size {
            width: Some(width),
            height: Some(height),
        } = known
    {
        return Size { width, height };
    }
    if !context.no_content
        && let Some(intrinsic) = context.intrinsic
    {
        return intrinsic_size(context, intrinsic, known, available);
    }
    let (width, height) = if context.no_content {
        (0.0, 0.0)
    } else {
        let shrinks = known.width.is_none()
            && (style.size.width == Dimension::fit_content() || style.size.width.is_auto());
        let (width, height) = text_size(context, available, shrinks, measurer);
        let room = available.width.into_option().map(f64::from);
        (
            text_width_rounding::within(width, context.width_unit, room),
            if context.whole_height {
                text_width_rounding::up(height, 1.0)
            } else {
                height
            },
        )
    };
    Size {
        width: known
            .width
            .unwrap_or((layout_units(width) + context.measure_insets.width) as f32),
        height: known
            .height
            .unwrap_or((height + context.measure_insets.height) as f32),
    }
}

/// The width of a box around its text: Chrome lays out in units of 1/64 px and rounds the
/// width of the text up to them, so that the text always fits.
pub(super) fn layout_units(width: f64) -> f64 {
    text_width_rounding::up(width, 1.0 / 64.0)
}

pub(super) fn compute_tree_layout(
    tree: &mut TaffyTree<LeafContext>,
    root: NodeId,
    available: Size<AvailableSpace>,
    measurer: &mut dyn TextMeasurer,
) -> Result<(), LayoutError> {
    tree.compute_layout_with_measure(
        root,
        available,
        |inputs: TaffyInput, _node, context, style| {
            let own = context.as_ref();
            let first_line = own.and_then(|own| own.first_baseline);
            let control = own.and_then(|own| own.control_baseline);
            let output = compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, available| {
                    context.map_or(Size::zero(), |context| {
                        leaf_size(context, known, available, style, measurer)
                    })
                },
            );
            let mut output = ratio_leaf::limited(output, inputs, style);
            let height = output.size.height;
            let in_control = || {
                let below = control?.below(f64::from(height), 0.0);
                Some(height - below as f32)
            };
            let first = first_line.or_else(in_control);
            if first.is_some() {
                output.baselines = Baselines::from_first(first);
            }
            output
        },
    )
    .map_err(|error| LayoutError(error.to_string()))
}
