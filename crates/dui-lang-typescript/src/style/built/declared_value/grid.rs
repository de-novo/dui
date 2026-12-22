//! Owns typing grid tracks, areas, auto placement and grid lines.

use super::Declared;
use crate::style::{P, V, grid_area_lines, grid_line_pair, grid_line_value, grid_tracks, modules};
use dui_css::value::{grid_shorthand, grid_template_shorthand};

fn tracks(value: V) -> Option<V> {
    matches!(value, V::Tracks { .. }).then_some(value)
}

fn areas(value: V) -> Option<V> {
    matches!(value, V::GridAreas { .. } | V::Keyword { .. }).then_some(value)
}

/// The part `grid-template` or `grid` gives one longhand.
pub(super) fn shorthand_part(declared: &Declared<'_>) -> Option<V> {
    if declared.name == "grid-template" {
        let parts = grid_template_shorthand(declared.raw).ok()?;
        return match declared.property {
            P::GridTemplateColumns => tracks(parts.columns),
            P::GridTemplateRows => tracks(parts.rows),
            P::GridTemplateAreas => areas(parts.areas),
            _ => None,
        };
    }
    let parts = grid_shorthand(declared.raw).ok()?;
    match declared.property {
        P::GridTemplateColumns => tracks(parts.columns),
        P::GridTemplateRows => tracks(parts.rows),
        P::GridTemplateAreas => areas(parts.areas),
        P::GridAutoFlow => matches!(parts.auto_flow, V::Keyword { .. }).then_some(parts.auto_flow),
        P::GridAutoColumns => tracks(parts.auto_columns),
        P::GridAutoRows => tracks(parts.auto_rows),
        _ => None,
    }
}

pub(super) fn template_columns(declared: &Declared<'_>) -> Option<V> {
    match modules::declaration(declared.name, declared.raw) {
        Some((properties, value)) => properties.contains(&declared.property).then_some(value),
        None if declared.property == P::GridTemplateColumns => grid_tracks(declared.raw),
        None => None,
    }
}

pub(super) fn line(declared: &Declared<'_>) -> Option<V> {
    let raw = declared.raw;
    let (area_index, is_end, axis) = match declared.property {
        P::GridRowStart => (0, false, "grid-row"),
        P::GridColumnStart => (1, false, "grid-column"),
        P::GridRowEnd => (2, true, "grid-row"),
        P::GridColumnEnd => (3, true, "grid-column"),
        _ => return None,
    };
    let token = match declared.name {
        "grid-area" => grid_area_lines(raw)?[area_index],
        name if name == axis => grid_line_pair(raw)?[usize::from(is_end)],
        "grid-row-start" | "grid-column-start" | "grid-row-end" | "grid-column-end" => raw,
        _ => return None,
    };
    grid_line_value(token, is_end)
}
