//! List-item marker boxes (CSS Lists 3, CSS Pseudo 4 ::marker, and the
//! predefined CSS Counter Styles 3 systems implemented here). Markers are
//! element-level generated content, never DOM children.

mod content;
mod counter_property;
mod counter_style;
mod font;
mod list_counter;
mod snapshot;
mod winners;

pub(in crate::cascade) use counter_style::counter_representation;

use crate::cascade::element_ctx::ElementCascadeCtx;
use crate::cascade::element_tree::ElementTree;
use crate::options::Viewport;
use content::{list_content, list_position};
use dui_core::source_model as sm;
use font::marker_font;
use list_counter::counter_values;
use snapshot::{
    DisplayState, ElementSnapshot, ancestor_display_states, collect_snapshots, display_state,
    display_states, indexed_snapshots,
};
use std::collections::BTreeMap;
use winners::{MarkerOverrides, collect_marker_overrides, css_wide_keyword};

fn marker_color(snapshot: &ElementSnapshot, overrides: &MarkerOverrides) -> Option<sm::StyleValue> {
    if let Some(winner) = overrides.values.get("color") {
        return match css_wide_keyword(&winner.value)
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("inherit") | Some("unset") => None,
            Some(keyword @ ("initial" | "revert" | "revert-layer")) => {
                Some(sm::StyleValue::Unresolved {
                    text: keyword.to_owned(),
                    reason: format!("::marker color {keyword} is not proven"),
                    refinement: None,
                })
            }
            _ => Some(winner.value.clone()),
        };
    }
    // An inherited marker color needs no copy: renderers already have the
    // originating element's computed color and the field is absent by design.
    let _ = snapshot;
    None
}

fn build_marker(
    snapshot: &ElementSnapshot,
    overrides: &MarkerOverrides,
    counter: &Result<i64, String>,
    display_unknown: bool,
) -> sm::ListMarker {
    let position = if display_unknown {
        sm::ListMarkerPosition::Unresolved {
            reason: "display evidence for the list item is unproven".to_owned(),
        }
    } else {
        list_position(snapshot)
    };
    let content = if display_unknown {
        sm::ListMarkerContent::Unresolved {
            reason: "display evidence for the list item is unproven".to_owned(),
        }
    } else {
        list_content(snapshot, overrides, counter)
    };
    let (parts, font_error) = marker_font(snapshot, overrides);
    let unsupported_reason = overrides
        .unsupported
        .keys()
        .next()
        .map(|property| format!("::marker property {property} geometry is not modeled"));
    let font_error = font_error.or(unsupported_reason);
    let font = if let Some(reason) = font_error {
        sm::ListMarkerFont::Unresolved { reason }
    } else {
        sm::ListMarkerFont::Resolved(Box::new(sm::ListMarkerFontResolved {
            family: parts.family,
            size: parts.size,
            weight: parts.weight,
            style: parts.style,
            letter_spacing: parts.letter_spacing,
            line_height: parts.line_height,
            white_space: parts.white_space,
            text_transform: parts.text_transform,
            variant_numeric: parts.variant_numeric,
        }))
    };
    sm::ListMarker {
        position,
        content,
        font,
        color: marker_color(snapshot, overrides),
        location: snapshot.location.clone(),
    }
}

fn assign_markers(node: &mut sm::Node, markers: &mut BTreeMap<String, sm::ListMarker>) {
    if let sm::Node::Element(element) = node
        && let Some(marker) = markers.remove(&element.id)
    {
        element.marker = Some(Box::new(marker));
    }
    for child in node.children_mut() {
        assign_markers(child, markers);
    }
}

pub(in crate::cascade) fn apply(
    root: &mut sm::Node,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
) {
    let mut snapshots = BTreeMap::new();
    collect_snapshots(root, &mut snapshots);
    let indexed = indexed_snapshots(tree, &snapshots);
    let counters = counter_values(tree, &indexed);
    let states = display_states(tree, &indexed);
    let (inside_display_none, _) = ancestor_display_states(tree, &states);
    let mut markers = BTreeMap::new();
    for (id, index) in &tree.by_id {
        let Some(snapshot) = snapshots.get(id) else {
            continue;
        };
        let record = tree.element(*index);
        if record.namespace.is_svg() || record.opaque_component {
            continue;
        }
        let display = display_state(Some(snapshot), &snapshot.tag);
        if inside_display_none[*index]
            || !matches!(display, DisplayState::ListItem | DisplayState::Unknown)
        {
            continue;
        }
        let overrides = collect_marker_overrides(ElementCascadeCtx {
            table,
            tree,
            element: *index,
            viewport,
            color_scheme: scheme,
        });
        let counter = counters
            .get(index)
            .cloned()
            .unwrap_or_else(|| Err("the list-item counter is not proven".to_owned()));
        markers.insert(
            id.clone(),
            build_marker(
                snapshot,
                &overrides,
                &counter,
                display == DisplayState::Unknown,
            ),
        );
    }
    assign_markers(root, &mut markers);
}
