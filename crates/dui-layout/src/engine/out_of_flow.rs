//! Lays out positioned boxes whose containing block is inside inline content.

use super::{
    atomic_inline::probe::inline_subtree_model,
    inline::item_bounds::{InlineBlockLayout, inline_item_bounds_with_items_and_indent},
    layout_pass::{Layout, layout_impl},
    output::{LayoutError, LayoutInput},
    root_sizing::RootSizing,
    tree_build::builder::Builder,
    units,
    zoom::unzoomed_used_length,
};
use crate::style::{ComputedStyle, LayoutEnvironment};
use dui_core::source_model as sm;
use std::collections::BTreeSet;

pub(super) fn prepare_inline_out_of_flow(builder: &mut Builder<'_>) -> Result<(), LayoutError> {
    struct Job {
        record_index: usize,
        item_index: usize,
        model: sm::SourceModel,
        input: LayoutInput,
        inherited: ComputedStyle,
        env: LayoutEnvironment,
        positioned: bool,
    }
    let mut jobs = Vec::new();
    for (record_index, record) in builder.records.iter().enumerate() {
        if !record.inline_items.iter().any(|item| {
            item.subtree
                .as_ref()
                .is_some_and(|subtree| !subtree.out_of_flow.is_empty())
                || item.holds_positioned_children()
        }) {
            continue;
        }
        let layout = builder
            .tree
            .layout(record.taffy)
            .map_err(|error| LayoutError(error.to_string()))?;
        let border_left = f64::from(layout.border.left);
        let padding_left = f64::from(layout.padding.left);
        let content_width = (f64::from(layout.size.width)
            - border_left
            - f64::from(layout.border.right)
            - padding_left
            - f64::from(layout.padding.right))
        .max(0.0);
        let container_line_height = record.container_strut.line_height();
        let first_line_indent = builder
            .tree
            .get_node_context(record.taffy)
            .and_then(|context| {
                context
                    .text_indent
                    .as_ref()
                    .and_then(|indent| indent.px(Some(content_width), false))
            })
            .unwrap_or(0.0);
        let bounds = inline_item_bounds_with_items_and_indent(
            &record.inline_tokens,
            &record.inline_items,
            InlineBlockLayout {
                width: content_width,
                container_line_height,
                align: record.line_align(),
                no_wrap: record.inline_no_wrap,
                floats: builder
                    .tree
                    .get_node_context(record.taffy)
                    .map(|context| context.float_rects.as_slice())
                    .unwrap_or(&[]),
                first_line_indent,
                strut: Some(record.container_strut),
            },
        );
        for (item_index, item) in record.inline_items.iter().enumerate() {
            if let Some(positioned) = item.positioned.as_ref()
                && item.holds_positioned_children()
                && let Some((left, top, right, bottom)) = bounds.get(item_index).copied().flatten()
            {
                let size = |value: f64| sm::StyleValue::Length {
                    value: unzoomed_used_length(value.max(0.0), positioned.env.zoom),
                    unit: sm::LengthUnit::Px,
                };
                let keyword = |value: &str| sm::StyleValue::Keyword {
                    value: value.to_owned(),
                };
                let model = inline_subtree_model(
                    positioned.element.clone(),
                    vec![
                        (sm::StyleProperty::Display, keyword("block")),
                        (sm::StyleProperty::BoxSizing, keyword("border-box")),
                        (sm::StyleProperty::Width, size(right - left)),
                        (sm::StyleProperty::Height, size(bottom - top)),
                    ],
                );
                let input = LayoutInput {
                    component: "inline-subtree".to_owned(),
                    width: positioned.env.width,
                    height: positioned.env.height,
                    root_font_size: Some(positioned.env.root_font_size),
                    font_scale: Some(positioned.env.font_scale),
                    zoom: Some(positioned.inherited_zoom),
                    color_scheme: Some(
                        if positioned.env.dark { "dark" } else { "light" }.to_owned(),
                    ),
                };
                jobs.push(Job {
                    record_index,
                    item_index,
                    model,
                    input,
                    inherited: positioned.inherited.clone(),
                    env: positioned.env,
                    positioned: true,
                });
                continue;
            }
            let Some(subtree) = item.subtree.as_ref() else {
                continue;
            };
            if subtree.out_of_flow.is_empty() || subtree.root.is_some() {
                continue;
            }
            let Some((left, top, right, bottom)) = bounds.get(item_index).copied().flatten() else {
                continue;
            };
            let border_width = (right - left).max(0.0);
            let border_height = (bottom - top).max(0.0);
            let horizontal_extras = item.horizontal_start + item.horizontal_end;
            let vertical_extras = item.vertical_start + item.vertical_end;
            let width = if subtree.content_box {
                (border_width - horizontal_extras).max(0.0)
            } else {
                border_width
            };
            let height = if subtree.content_box {
                (border_height - vertical_extras).max(0.0)
            } else {
                border_height
            };
            let mut element = subtree.element.clone();
            element.children = subtree.out_of_flow.clone();
            let model = inline_subtree_model(
                element,
                vec![
                    (
                        sm::StyleProperty::Width,
                        sm::StyleValue::Length {
                            value: unzoomed_used_length(width, subtree.env.zoom),
                            unit: sm::LengthUnit::Px,
                        },
                    ),
                    (
                        sm::StyleProperty::Height,
                        sm::StyleValue::Length {
                            value: unzoomed_used_length(height, subtree.env.zoom),
                            unit: sm::LengthUnit::Px,
                        },
                    ),
                ],
            );
            let input = LayoutInput {
                component: "inline-subtree".to_owned(),
                width: subtree.env.width,
                height: subtree.env.height,
                root_font_size: Some(subtree.env.root_font_size),
                font_scale: Some(subtree.env.font_scale),
                zoom: Some(subtree.inherited_zoom),
                color_scheme: Some(if subtree.env.dark { "dark" } else { "light" }.to_owned()),
            };
            jobs.push(Job {
                record_index,
                item_index,
                model,
                input,
                inherited: subtree.inherited.clone(),
                env: subtree.env,
                positioned: false,
            });
        }
    }
    for job in jobs {
        let Layout {
            tree,
            facts,
            mut transforms,
        } = layout_impl(
            &job.model,
            &job.input,
            &mut *builder.measurer,
            &BTreeSet::new(),
            true,
            RootSizing {
                outer: Some(units::Outer::of(&job.inherited, job.env)),
                ..RootSizing::viewport(&job.input)
            },
        )?;
        if job.positioned {
            if let Some(positioned) = builder
                .records
                .get_mut(job.record_index)
                .and_then(|record| record.inline_items.get_mut(job.item_index))
                .and_then(|item| item.positioned.as_mut())
            {
                // The root stands in for the inline box, which takes no transform.
                transforms.remove(&tree.root.id);
                positioned.transforms = transforms;
                positioned.laid_out = Some((tree.root.x, tree.root.y, tree.root.children));
            }
            builder.inline_facts.extend(facts);
            continue;
        }
        // Extracted floats are removed from the inline contents before the atomic box is
        // measured. That is sound only while they do not increase the box's automatic or
        // min-height bottom; otherwise the independent formatting context would have been
        // taller (CSS 2.1 §10.6.7) and the measured size used for the subtree was wrong.
        let float_overflows = tree.root.children.iter().any(|child| {
            facts.get(&child.id).is_some_and(|fact| {
                fact.float.is_some()
                    && child.y + child.height + fact.margin.bottom
                        > tree.root.y + tree.root.height + 0.01
            })
        });
        if let Some(item) = builder
            .records
            .get_mut(job.record_index)
            .and_then(|record| record.inline_items.get_mut(job.item_index))
            && let Some(subtree) = item.subtree.as_mut()
        {
            if float_overflows {
                let reason =
                    "float: float height inside an atomic inline box is not proven".to_owned();
                if !item.unresolved.contains(&reason) {
                    item.unresolved.push(reason);
                }
            }
            subtree.root = Some(Box::new(tree.root));
            subtree.transforms = transforms;
        }
        builder.inline_facts.extend(facts);
    }
    Ok(())
}
