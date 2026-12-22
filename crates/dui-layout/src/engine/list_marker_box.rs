//! Turns the marker fragments of a laid out line into the marker box of the item.

use super::{
    list_marker::PreparedListMarker,
    output::{BoxNode, EdgeSizes, TextLineFragment},
    reasons::push_unresolved_once,
};
use crate::containing_block::PositionedContainer;

struct ListMarkerFragment {
    fragment: TextLineFragment,
    host_x: f64,
    host_y: f64,
}

fn take_list_marker_fragments(
    node: &mut BoxNode,
    owner_id: &str,
    out: &mut Vec<ListMarkerFragment>,
) {
    let mut kept = Vec::new();
    for fragment in std::mem::take(&mut node.text_lines) {
        if fragment.list_marker && fragment.node_id.as_deref() == Some(owner_id) {
            out.push(ListMarkerFragment {
                fragment,
                host_x: node.x,
                host_y: node.y,
            });
        } else {
            kept.push(fragment);
        }
    }
    node.text_lines = kept;
    for child in &mut node.children {
        take_list_marker_fragments(child, owner_id, out);
    }
}

/// Move generated marker fragments out of the list item's ordinary text lines. The
/// fragments already shaped the first line; the generated box only rehomes their paint
/// geometry, so line breaking and principal-box height are not recomputed here.
pub(super) fn finish_list_marker_box(out: &mut BoxNode, marker: &PreparedListMarker) {
    let mut fragments = Vec::new();
    take_list_marker_fragments(out, &marker.owner_id, &mut fragments);
    if fragments.is_empty() {
        push_unresolved_once(
            &mut out.unresolved,
            "listStyleType: list marker geometry: marker line box was not laid out",
        );
        return;
    }
    fragments.sort_by(|a, b| {
        (
            a.fragment.line,
            a.host_y + a.fragment.y,
            a.host_x + a.fragment.x,
        )
            .partial_cmp(&(
                b.fragment.line,
                b.host_y + b.fragment.y,
                b.host_x + b.fragment.x,
            ))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let first_line = fragments[0].fragment.line;
    if fragments
        .iter()
        .any(|part| part.fragment.line != first_line)
    {
        push_unresolved_once(
            &mut out.unresolved,
            "listStyleType: list marker geometry: fragmented multi-line marker boxes are not modeled",
        );
    }
    fragments.retain(|part| part.fragment.line == first_line);
    let first_baseline = fragments
        .iter()
        .map(|part| part.host_y + part.fragment.baseline)
        .fold(f64::NEG_INFINITY, f64::max);
    let min_x = fragments
        .iter()
        .map(|part| part.host_x + part.fragment.x)
        .fold(f64::INFINITY, f64::min);
    let (height, box_ascent) = if marker.outside {
        (marker.line_height, marker.line_ascent)
    } else {
        (
            marker.content_ascent + marker.content_descent,
            marker.content_ascent,
        )
    };
    let width = marker.width;
    if !width.is_finite() || !height.is_finite() {
        push_unresolved_once(
            &mut out.unresolved,
            "listStyleType: list marker geometry: marker box size is not finite",
        );
        return;
    }
    // The start margin is on the start side: the left in ltr, the right in rtl. An outside
    // marker is no part of the line, so in rtl it hangs off the item's content edge, where
    // the first line box starts, whatever the line's own content order.
    let box_x = if marker.right_to_left {
        out.x + out.width - out.border.right - out.padding.right - marker.margin_start - width
    } else {
        min_x + marker.margin_start
    };
    let box_y = first_baseline - box_ascent;
    let mut text_lines = Vec::new();
    let mut symbol = marker.symbol.clone();
    if marker.outside {
        // The text of an outside marker is one piece in the order it is seen.
        fragments.truncate(1);
        for part in &mut fragments {
            part.fragment.text = marker.text.clone();
        }
    }
    // A marker with text of two directions is more than one fragment.
    let alone = fragments.len() == 1;
    for mut part in fragments {
        let absolute_x = part.host_x + part.fragment.x;
        part.fragment.line = 0;
        part.fragment.x = if marker.outside {
            // An outside marker's inline advance is zero. Its text content starts at the
            // marker box's content edge, not at the line cursor where the zero-width
            // token influenced the host line.
            0.0
        } else {
            absolute_x - box_x
        };
        part.fragment.y = 0.0;
        if alone {
            part.fragment.width = width;
        }
        part.fragment.height = height;
        part.fragment.baseline = box_ascent;
        part.fragment.marker_symbol = symbol.take();
        text_lines.push(part.fragment);
    }
    out.children.insert(
        0,
        BoxNode {
            id: format!("{}::marker", out.id),
            kind: "list-marker".to_owned(),
            tag: None,
            x: box_x,
            y: box_y,
            width,
            height,
            border: EdgeSizes::default(),
            padding: EdgeSizes::default(),
            scrollbar: EdgeSizes::default(),
            unresolved: Vec::new(),
            text_lines,
            block_ellipsis: None,
            inline_ellipses: Vec::new(),
            inline_fragments: Vec::new(),
            collapsed_borders: None,
            decoration_area: None,
            image_view_box: None,
            block_fragments: Vec::new(),
            contains_positioned: PositionedContainer::default(),
            scroll_offset: None,
            scroll_shift: None,
            popover_arrow: None,
            pixel_snapped: false,
            scroll_indicators: None,
            placement_hidden: false,
            gaps: Vec::new(),
            children: Vec::new(),
            transform: None,
        },
    );
}
