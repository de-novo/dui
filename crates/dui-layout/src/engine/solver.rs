//! Runs the solver with the measurement of every leaf.

use super::{
    inline::lines::{InlineMeasureOptions, measure_inline_tokens_with_indent},
    leaf_context::LeafContext,
    output::LayoutError,
    text_style::container_fallback_line_height,
    tree_build::item_context::ItemContext,
};
use crate::measure::{TextMeasure, TextMeasurer};
use taffy::{
    AvailableSpace, LayoutInput as TaffyInput, NodeId, TraversePartialTree, compute_leaf_layout,
    prelude::{Dimension, Position, Size, TaffyTree},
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
            compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known_dimensions, available_space| {
                    let Some(context) = context else {
                        return Size::zero();
                    };
                    let known_dimensions = context.contained_known(known_dimensions);
                    if context.contained_size.is_some()
                        && let Size {
                            width: Some(width),
                            height: Some(height),
                        } = known_dimensions
                    {
                        return Size { width, height };
                    }
                    if context.no_content {
                        return Size {
                            width: known_dimensions
                                .width
                                .unwrap_or(context.measure_insets.width as f32),
                            height: known_dimensions
                                .height
                                .unwrap_or(context.measure_insets.height as f32),
                        };
                    }
                    if let Some(intrinsic) = context.intrinsic {
                        // An unknown axis is not evidence. Controls keep main's
                        // existing zero-box fallback in the measure result only;
                        // their unresolved entry, not this fallback, is the fact.
                        let natural_width = intrinsic.width.unwrap_or(0.0);
                        let natural_height = intrinsic.height.unwrap_or(0.0);
                        // A zero natural axis carries no aspect ratio. Keep the
                        // independent axis, including zero, instead of transferring
                        // a known width into the height of a control or vice versa.
                        let ratio = (intrinsic.pair().is_some()
                            && natural_width > 0.0
                            && natural_height > 0.0)
                            .then(|| natural_height / natural_width);
                        return match (known_dimensions.width, known_dimensions.height) {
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
                                    .then(|| available_space.width.into_option().map(f64::from))
                                    .flatten()
                                    .filter(|width| width.is_finite() && *width >= 0.0);
                                let width = available_width
                                    .map_or(natural_width, |limit| natural_width.min(limit))
                                    .max(0.0);
                                Size {
                                    width: width as f32,
                                    height: ratio.map_or(natural_height, |r| width * r).max(0.0)
                                        as f32,
                                }
                            }
                        };
                    }
                    let min_content = !context.no_wrap
                        && matches!(available_space.width, AvailableSpace::MinContent);
                    let width_limit = if context.no_wrap {
                        None
                    } else if min_content {
                        Some(0.0)
                    } else {
                        available_space.width.into_option().map(f64::from)
                    };
                    let width_limit =
                        width_limit.map(|width| (width - context.measure_insets.width).max(0.0));
                    let fallback_line_height = container_fallback_line_height(
                        &context.style,
                        context.container_normal_line_height,
                    );
                    // Taffy has already subtracted padding and border from a definite
                    // available width. That is exactly the block container's own
                    // inline-axis inner size required by CSS Text 3 §8.1.
                    let indent_basis = width_limit;
                    let indent_intrinsic = min_content || width_limit.is_none();
                    let first_line_indent = context
                        .text_indent
                        .as_ref()
                        .and_then(|indent| indent.px(indent_basis, indent_intrinsic))
                        .unwrap_or(0.0);
                    let mut measured = if context.inline_tokens.is_empty() {
                        measurer.measure(&context.text, &context.style, width_limit)
                    } else {
                        let (width, height) = measure_inline_tokens_with_indent(
                            &context.inline_tokens,
                            width_limit,
                            min_content,
                            context.no_wrap,
                            fallback_line_height,
                            &context.float_rects,
                            InlineMeasureOptions {
                                first_line_indent,
                                max_lines: context.max_lines,
                                strut: Some(context.container_strut),
                            },
                        );
                        TextMeasure {
                            width,
                            height,
                            ascent: fallback_line_height * 0.8,
                        }
                    };
                    if (style.size.width == Dimension::fit_content() || style.size.width.is_auto())
                        && known_dimensions.width.is_none()
                        && !min_content
                        && !context.longest_line
                        && let Some(limit) = width_limit
                        && !context.inline_tokens.is_empty()
                    {
                        // The longest wrapped line can be shorter than the available
                        // width. Shrink-to-fit clamps max-content, not that line.
                        let natural_indent = context
                            .text_indent
                            .as_ref()
                            .and_then(|indent| indent.px(None, true))
                            .unwrap_or(0.0);
                        let (natural, _) = measure_inline_tokens_with_indent(
                            &context.inline_tokens,
                            None,
                            false,
                            context.no_wrap,
                            fallback_line_height,
                            &[],
                            // Width counts every line; only the discarded height
                            // would stop at the clamp point.
                            InlineMeasureOptions {
                                first_line_indent: natural_indent,
                                max_lines: context.max_lines,
                                strut: Some(context.container_strut),
                            },
                        );
                        measured.width = measured.width.max(natural.min(limit));
                    }
                    // The token pass already gives the min-content height of the
                    // tokens it broke; a whole-string remeasure would measure the source
                    // text, not the masked and hyphenated text the line shows.
                    if min_content && measured.width > 0.0 && context.inline_tokens.is_empty() {
                        measured =
                            measurer.measure(&context.text, &context.style, Some(measured.width));
                    }
                    measured.height = measured
                        .height
                        .max(f64::from(context.min_lines) * fallback_line_height);
                    Size {
                        width: known_dimensions
                            .width
                            .unwrap_or((measured.width + context.measure_insets.width) as f32),
                        height: known_dimensions
                            .height
                            .unwrap_or((measured.height + context.measure_insets.height) as f32),
                    }
                },
            )
        },
    )
    .map_err(|error| LayoutError(error.to_string()))
}
