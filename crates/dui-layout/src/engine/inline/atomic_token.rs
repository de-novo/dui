//! The token of an atomic inline box: its contents measured as one unbreakable part of the line.

use super::{
    collect::{atomic_inline_display, atomic_root},
    display::block_level_display,
    floats::inline_item_within,
    items::{InlineChar, InlineItem, InlineSegment, InlineToken},
    tokens::measured_token,
};
use crate::{
    engine::{
        atomic_baseline,
        atomic_inline::{
            contribution::Contribution,
            height_basis::AtomicOuterHeightBasis,
            known::KnownLayouts,
            probe::{
                AtomicInlineProbeInput, AtomicLayout, apply_resolved_atomic_child_heights,
                inline_atomic_subtree_probe,
            },
        },
        element_style::{compute_element_style, replaced_element_tag},
        inline_align,
    },
    measure::TextMeasurer,
};

/// The outermost atomic box that is or holds an item, if any.
pub(super) fn atomic_box_root(items: &[InlineItem], item: usize) -> Option<usize> {
    Some(atomic_root(items, item)).filter(|root| items[*root].atomic)
}

/// The atomic box a character is in, if any.
pub(super) fn atomic_box_of(items: &[InlineItem], part: &InlineChar) -> Option<usize> {
    part.item.and_then(|item| atomic_box_root(items, item))
}

/// Nested replaced elements are part of the containing atomic inline box (CSS 2.1
/// §9.2.2/§10.8): they contribute their used object size to the container's line
/// content instead of measuring U+FFFC as glyph text. Returns whether one of them is
/// block-level.
fn size_nested_replaced(token: &mut InlineToken, items: &[InlineItem], index: usize) -> bool {
    let mut has_block = false;
    for segment in &mut token.segments {
        let Some(segment_item) = segment.item.filter(|segment_item| *segment_item != index) else {
            continue;
        };
        let nested = &items[segment_item];
        if let Some((width, height)) = nested.intrinsic {
            has_block |= nested.replaced.is_some() && block_level_display(&nested.display);
            segment.text.clear();
            segment.width = width + nested.horizontal_start + nested.horizontal_end;
            segment.height = height + nested.vertical_extras;
            segment.ascent = 0.0;
            segment.layout_ascent = segment.height;
            segment.layout_descent = 0.0;
        }
    }
    has_block
}

/// Collapsible white space beside a block-level child generates no box (CSS 2.1
/// §9.2.2.1), and a white-space-only run between flex items is not rendered
/// (CSS Flexbox §4). It must not add a space advance or a line-height strut.
fn drop_space_beside_blocks(token: &mut InlineToken, index: usize) {
    for segment in &mut token.segments {
        if segment.item == Some(index)
            && matches!(segment.style.white_space.as_str(), "normal" | "nowrap")
            && segment
                .text
                .chars()
                .all(|ch| matches!(ch, ' ' | '\t' | '\n' | '\r'))
        {
            segment.width = 0.0;
            segment.layout_ascent = 0.0;
            segment.layout_descent = 0.0;
        }
    }
}

/// Measures the contents of the box as one line.
fn measured_contents(
    items: &[InlineItem],
    index: usize,
    chars: &[InlineChar],
    measurer: &mut dyn TextMeasurer,
) -> InlineToken {
    let mut token = measured_token(items, chars, measurer, false);
    let has_nested_block_replaced = size_nested_replaced(&mut token, items, index);
    if has_nested_block_replaced {
        drop_space_beside_blocks(&mut token, index);
    }
    token.width = token.segments.iter().map(|segment| segment.width).sum();
    // U+FFFC is only the object placeholder. A block-level replaced child inside an
    // atomic inline box does not create an inline strut of its own; recomputing from
    // the real content segments keeps a sole 20px block child from becoming a 24px
    // line box merely because the atomic box's font line-height is 24px. Inline-level
    // replaced children keep the existing strut behavior.
    let content_line_height = if has_nested_block_replaced {
        0.0
    } else {
        token.line_height
    };
    token.line_height = token
        .segments
        .iter()
        .map(|segment| segment.layout_ascent + segment.layout_descent)
        .fold(content_line_height, f64::max);
    token
}

fn record_content_heights(items: &mut [InlineItem], index: usize, token: &InlineToken) {
    let highest = |height: fn(&InlineSegment) -> f64| {
        token
            .segments
            .iter()
            .filter(|segment| {
                segment
                    .item
                    .is_some_and(|item| inline_item_within(items, item, index))
            })
            .map(height)
            .fold(0.0f64, f64::max)
    };
    let ascent = highest(|segment| segment.layout_ascent);
    let descent = highest(|segment| segment.layout_descent);
    let item = &mut items[index];
    item.inline_content_ascent = ascent;
    item.inline_content_descent = descent;
    item.inline_content_line_height = token.line_height;
}

/// Lays the contents of the box out on their own, for its size.
fn lay_out_contents(
    items: &mut [InlineItem],
    index: usize,
    fallback_width: f64,
    measurer: &mut dyn TextMeasurer,
    known: &KnownLayouts,
) -> Option<Contribution> {
    let display = items[index].display.clone();
    if !atomic_inline_display(&display)
        || replaced_element_tag(items[index].tag.as_deref().unwrap_or_default())
    {
        return None;
    }
    let subtree = items[index].subtree.as_ref()?;
    let mut element = subtree.element.clone();
    apply_resolved_atomic_child_heights(&mut element, items);
    let (inherited, env) = (subtree.inherited.clone(), subtree.env);
    let computed = compute_element_style(&element, &inherited, env);
    let laid_out = inline_atomic_subtree_probe(
        AtomicInlineProbeInput {
            element: &element,
            style: &computed,
            inherited: &inherited,
            env,
            display: &display,
        },
        None,
        Some(fallback_width),
        AtomicOuterHeightBasis::Unproven,
        measurer,
        known,
    );
    let item = &mut items[index];
    match laid_out {
        Ok(AtomicLayout {
            root,
            facts,
            transforms,
            widths,
        }) => {
            if root.width.is_finite() {
                item.border_box_width = Some(root.width);
            }
            if root.height.is_finite() {
                item.border_box_height = Some(root.height);
            }
            if let Some(subtree) = item.subtree.as_mut() {
                subtree.root = Some(Box::new(root));
                subtree.facts = facts;
                subtree.transforms = transforms;
            }
            return widths.map(|widths| Contribution::of(item, widths));
        }
        Err(_) => {
            let reason = "inline atomic contents: nested layout is not proven".to_owned();
            if !item.unresolved.contains(&reason) {
                item.unresolved.push(reason);
            }
        }
    }
    None
}

/// Puts the edges and margins of the box around the segments of its contents.
fn enclose_contents(token: &mut InlineToken, item: &InlineItem, index: usize, first: &InlineChar) {
    let bidi = first.bidi;
    let box_segment = |item_index: Option<usize>, width: f64| InlineSegment {
        bidi,
        place: inline_align::Placement::default(),
        item: item_index,
        node_id: None,
        list_marker: false,
        text: String::new(),
        width,
        height: 0.0,
        ascent: 0.0,
        layout_ascent: 0.0,
        layout_descent: 0.0,
        style: item.style.clone(),
        break_widths: Vec::new(),
        glyph: Default::default(),
    };
    if let Some((width, _)) = item.intrinsic {
        token.segments = vec![box_segment(
            Some(index),
            width + item.horizontal_start + item.horizontal_end,
        )];
        token.replaced = item.replaced;
    } else {
        token
            .segments
            .insert(0, box_segment(Some(index), item.horizontal_start));
        token
            .segments
            .push(box_segment(Some(index), item.horizontal_end));
        for segment in &mut token.segments {
            segment.bidi = bidi;
        }
    }
    if item.margin_left != 0.0 {
        token
            .segments
            .insert(0, box_segment(None, item.margin_left));
    }
    if item.margin_right != 0.0 {
        token.segments.push(box_segment(None, item.margin_right));
    }
    token.width = item
        .border_box_width
        .filter(|_| item.intrinsic.is_none())
        .map_or_else(
            || token.segments.iter().map(|segment| segment.width).sum(),
            |width| item.margin_left + width + item.margin_right,
        );
}

/// The token of the atomic box `index`, whose characters are `chars`. Its item gets the size
/// of its contents.
pub(super) fn atomic_token(
    items: &mut [InlineItem],
    index: usize,
    chars: &[InlineChar],
    measurer: &mut dyn TextMeasurer,
    known: &KnownLayouts,
) -> InlineToken {
    let mut token = measured_contents(items, index, chars, measurer);
    if items[index].replaced.is_none() {
        record_content_heights(items, index, &token);
        let width = token.width.max(0.0);
        token.contribution = lay_out_contents(items, index, width, measurer, known);
    }
    atomic_baseline::apply(&mut items[index]);
    let item = &items[index];
    enclose_contents(&mut token, item, index, &chars[0]);
    token.atomic = Some(index);
    // Line breaks and spaces inside an atomic box are not those of the line it is in.
    token.hard_break = false;
    token.preserved_space = false;
    inline_align::set_atomic_box(&mut token, item, index);
    token
}
