//! Adds a replaced element to the inline content around it.

use super::{
    inline_size::{ReplacedInlineQuery, definite_atomic_replaced_size, replaced_inline_size},
    lengths::{REPLACED_SIZE_UNKNOWN, definite_extreme_size_constraint},
};
use crate::{
    engine::{
        anchor, atomic_baseline, bidi, controls,
        controls::form_control_intrinsic_size,
        element_style::default_display,
        image_crop, image_resolution,
        inline::{
            display::block_level_display,
            edges::{
                inline_box_extras, inline_edges, inline_item_physical_margins,
                inline_padding_contains_percentage, push_inline_percentage_padding_unknown,
            },
            floats::{can_extract_atomic_replaced_float, push_float_inside_inline_unknown},
            items::{InlineChar, InlineItem, ReplacedInline},
        },
        inline_align,
        reasons::push_unresolved_once,
        style_values::{keyword, physical_float_side},
        text_style::{specified_font_size_of, text_style},
        zoom::positive_zoom,
    },
    measure::TextMeasurer,
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model as sm;

/// The box a replaced element is in.
pub(in crate::engine) struct ReplacedParent<'a> {
    pub(in crate::engine) style: &'a ComputedStyle,
    pub(in crate::engine) env: LayoutEnvironment,
    /// The inline box around the element, and whether the element is its direct child.
    pub(in crate::engine) inline: Option<(usize, bool)>,
}

pub(in crate::engine) fn append_replaced(
    element: &sm::Element,
    style: &ComputedStyle,
    env: LayoutEnvironment,
    items: &mut Vec<InlineItem>,
    chars: &mut Vec<InlineChar>,
    parent: ReplacedParent<'_>,
    measurer: &mut dyn TextMeasurer,
) {
    let ReplacedParent {
        style: parent_style,
        env: parent_env,
        inline,
    } = parent;
    let containing_item = inline.map(|(index, _)| index);
    let direct_child_of_item = inline.is_some_and(|(_, direct)| direct);
    let block_parent = inline.is_none().then_some(parent_style);
    let display = keyword(&style.values, sm::StyleProperty::Display)
        .unwrap_or_else(|| default_display(&element.tag));
    if display == "none" {
        return;
    }
    let item_text_style = text_style(style, env);
    let font_size = specified_font_size_of(style, env, env.root_font_size);
    let (horizontal_start, horizontal_end, vertical_start, vertical_end) =
        inline_box_extras(style, env, font_size);
    let mut unresolved = style.unresolved.clone();
    if inline_padding_contains_percentage(&style.values) {
        push_inline_percentage_padding_unknown(&mut unresolved);
    }
    let (align, reason) = inline_align::Align::of(style, env, parent_style, parent_env, measurer);
    unresolved.extend(reason);
    let nested_in_atomic = containing_item.is_some_and(|item| items[item].atomic);
    // CSS 2.1 §10.3.4 determines the width of a block-level replaced element as for an
    // inline replaced element, and §10.6.2 uses one height rule for both. A block-level
    // replaced child of an atomic inline box is inside that box's independent formatting
    // context, so it does not split the outer inline box (CSS 2.1 §9.2.1.1). The inline
    // item only seeds the parent-line measurement here; the atomic subtree's independent
    // block/flex/grid layout is the placement proof. Outside an atomic inline box a
    // block-level child must have been split into block layout instead; if it reaches this
    // path its participation is unknown.
    let control_intrinsic = controls::sized(element, style)
        .then(|| form_control_intrinsic_size(element, style, env, measurer));
    let size = if matches!(display, "inline" | "inline-block")
        || (nested_in_atomic && direct_child_of_item && block_level_display(display))
    {
        replaced_inline_size(
            element,
            style,
            env,
            ReplacedInlineQuery {
                font_size,
                extras: (
                    horizontal_start + horizontal_end,
                    vertical_start + vertical_end,
                ),
                block_parent,
                control_intrinsic: control_intrinsic.as_ref(),
            },
        )
    } else {
        Err(format!("display {display} inside inline content"))
    };
    let replaced = match size {
        Ok(replaced) if nested_in_atomic && replaced.percent_width.is_some() => {
            if !definite_extreme_size_constraint(style)
                && let Some(resolved) =
                    definite_atomic_replaced_size(replaced, items, containing_item)
            {
                Some(resolved)
            } else {
                unresolved.push(format!(
                    "{REPLACED_SIZE_UNKNOWN}: percentage width inside an atomic inline box"
                ));
                None
            }
        }
        Ok(replaced) => {
            if replaced.width_axis_unproven
                && let Some(Err(reason)) = control_intrinsic.as_ref().map(|control| &control.width)
            {
                push_unresolved_once(
                    &mut unresolved,
                    &format!("{REPLACED_SIZE_UNKNOWN}: width: {reason}"),
                );
            }
            Some(replaced)
        }
        Err(reason) => {
            unresolved.push(format!("{REPLACED_SIZE_UNKNOWN}: {reason}"));
            None
        }
    };
    if physical_float_side(style).is_some() {
        let extracted = replaced.as_ref().is_some_and(|replaced| {
            can_extract_atomic_replaced_float(
                style,
                replaced,
                env,
                font_size,
                items,
                chars,
                containing_item.filter(|_| direct_child_of_item),
            )
        });
        if extracted {
            if let Some(container) = containing_item
                && let Some(subtree) = items[container].subtree.as_mut()
            {
                subtree.out_of_flow.push(sm::Node::Element(element.clone()));
            }
            return;
        }
        if let Some(container) = containing_item.filter(|container| !items[*container].atomic) {
            push_float_inside_inline_unknown(&mut items[container].unresolved);
        }
        if containing_item.is_none_or(|container| !items[container].atomic) {
            push_float_inside_inline_unknown(&mut unresolved);
        }
    }
    // Padding and borders alone cannot prove an axis of a native control.
    // In particular they must not turn an unresolved control width into a
    // visible box. A proven axis keeps its own extras.
    let control_width_unproven = replaced
        .as_ref()
        .is_none_or(|replaced| replaced.width_axis_unproven);
    let control_height_unproven = replaced.is_none();
    let (horizontal_start, horizontal_end, vertical_start, vertical_end) =
        if matches!(element.tag.as_str(), "input" | "textarea" | "select") {
            (
                if control_width_unproven {
                    0.0
                } else {
                    horizontal_start
                },
                if control_width_unproven {
                    0.0
                } else {
                    horizontal_end
                },
                if control_height_unproven {
                    0.0
                } else {
                    vertical_start
                },
                if control_height_unproven {
                    0.0
                } else {
                    vertical_end
                },
            )
        } else {
            (
                horizontal_start,
                horizontal_end,
                vertical_start,
                vertical_end,
            )
        };
    let mut edges = inline_edges(style, env, font_size);
    if matches!(element.tag.as_str(), "input" | "textarea" | "select") {
        if control_width_unproven {
            for edges in [&mut edges.border, &mut edges.padding] {
                (edges.left, edges.right) = (0.0, 0.0);
            }
        }
        if control_height_unproven {
            for edges in [&mut edges.border, &mut edges.padding] {
                (edges.top, edges.bottom) = (0.0, 0.0);
            }
        }
    }
    let margins = inline_item_physical_margins(style, env, font_size);
    if let Err(reason) = &margins {
        unresolved.push(reason.clone());
    }
    let (margin_left, margin_right, margin_top, margin_bottom) =
        margins.unwrap_or((0.0, 0.0, 0.0, 0.0));
    let replaced = replaced.map(|replaced| ReplacedInline {
        margins: (margin_top, margin_bottom),
        baseline: atomic_baseline::Replaced::of(
            element,
            &item_text_style,
            (vertical_start, vertical_end),
            positive_zoom(env.zoom),
            measurer,
        ),
        ..replaced
    });
    let image_view_box = image_crop::of_image(element, style, env, &mut unresolved);
    image_resolution::check(element, style, &mut unresolved);
    items.push(InlineItem {
        id: element.id.clone(),
        tag: Some(element.tag.clone()),
        unresolved,
        image_view_box,
        atomic: true,
        container: containing_item.filter(|item| items[*item].atomic),
        parent: containing_item,
        edges,
        clone_edges: false,
        positioned: None,
        contains: crate::containing_block::positioned_container(
            &style.values,
            &style.unresolved_values,
            crate::containing_block::HolderKind::Atomic,
        ),
        anchor_names: anchor::names(keyword(&style.values, sm::StyleProperty::AnchorName)),
        display: display.to_owned(),
        position: keyword(&style.values, sm::StyleProperty::Position).map(str::to_owned),
        horizontal_start,
        horizontal_end,
        vertical_start,
        vertical_end,
        vertical_extras: vertical_start + vertical_end,
        content_box: keyword(&style.values, sm::StyleProperty::BoxSizing) != Some("border-box"),
        margin_left,
        margin_right,
        margin_top,
        margin_bottom,
        vertical_align: keyword(&style.values, sm::StyleProperty::VerticalAlign).map(str::to_owned),
        effective_zoom: env.zoom,
        paint_transform: crate::transform::TransformStyle::of(&style.values, env, font_size, false),
        content_area: None,
        intrinsic: Some(replaced.map_or((0.0, 0.0), |replaced| (replaced.width, replaced.height))),
        replaced,
        border_box_width: None,
        border_box_height: None,
        percent_height_basis: None,
        cross_start_items: false,
        resolved_percent_height: None,
        inline_content_ascent: 0.0,
        inline_content_descent: 0.0,
        inline_content_line_height: 0.0,
        subtree: None,
        style: item_text_style.clone(),
        align,
        leading: inline_align::Leading::default(),
        rise: 0.0,
        group: None,
        around: None,
        annotation: None,
        ruby: false,
        text_lift: 0.0,
        bidi: bidi::Controls::default(),
    });
    chars.push(InlineChar {
        side: None,
        bidi: Default::default(),
        edge: None,
        rules: Default::default(),
        glyph: Default::default(),
        hyphen_after: None,
        tab: None,
        break_all: false,
        ch: '\u{fffc}',
        item: Some(items.len() - 1),
        node_id: None,
        list_marker: false,
        style: item_text_style,
    });
}
