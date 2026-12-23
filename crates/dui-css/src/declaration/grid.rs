//! Grid track lists and the preview of an incomplete grid.

use crate::value::length;
use dui_core::source_model as m;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

pub(crate) fn numeric_or_calc_length(raw: &str) -> Option<m::Length> {
    crate::value::numeric_length(raw)
        .or_else(|| crate::evaluation::calc_length(raw, &std::collections::BTreeMap::new()))
}

pub(super) fn split_top_level_commas(text: &str) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                out.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    if depth == 0 {
        out.push(text[start..].trim());
        Some(out)
    } else {
        None
    }
}

pub(super) fn split_track_list(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            character if character.is_whitespace() && depth == 0 => {
                if let Some(from) = start.take() {
                    out.push(&text[from..index]);
                }
            }
            _ => {}
        }
        if !character.is_whitespace() && start.is_none() {
            start = Some(index);
        }
    }
    if let Some(from) = start {
        out.push(&text[from..]);
    }
    out
}

fn grid_track(raw: &str) -> Option<m::GridTrack> {
    let token = raw.trim();
    if let Some(fr) = token.strip_suffix("fr").and_then(|v| v.parse::<f64>().ok())
        && fr.is_finite()
        && fr >= 0.0
    {
        return Some(m::GridTrack::Fraction(m::FractionTrack { fr }));
    }
    match token {
        "auto" => return Some(m::GridTrack::Keyword(m::GridTrackKeyword::Auto)),
        "min-content" => return Some(m::GridTrack::Keyword(m::GridTrackKeyword::MinContent)),
        "max-content" => return Some(m::GridTrack::Keyword(m::GridTrackKeyword::MaxContent)),
        _ => {}
    }
    if let Some(inner) = token
        .strip_prefix("minmax(")
        .and_then(|text| text.strip_suffix(')'))
    {
        let parts = split_top_level_commas(inner)?;
        let [min, max] = parts.as_slice() else {
            return None;
        };
        return Some(m::GridTrack::MinMax(m::MinMaxTrack {
            min: Box::new(grid_track(min)?),
            max: Box::new(grid_track(max)?),
        }));
    }
    crate::value::grid_length(token).map(m::GridTrack::Length)
}

pub(crate) fn grid_tracks(raw: &str) -> Option<V> {
    let mut tracks = Vec::new();
    for part in split_track_list(raw) {
        if let Some(inner) = part
            .strip_prefix("repeat(")
            .and_then(|text| text.strip_suffix(')'))
        {
            let parts = split_top_level_commas(inner)?;
            let [count, track] = parts.as_slice() else {
                return None;
            };
            let count = count.parse::<usize>().ok()?;
            if count == 0 || count > 64 {
                return None;
            }
            let track = grid_track(track)?;
            for _ in 0..count {
                tracks.push(track.clone());
            }
        } else {
            tracks.push(grid_track(part)?);
        }
    }
    (!tracks.is_empty()).then_some(V::Tracks { tracks })
}

/// Preview only. Keep the surrounding explicit tracks when one slot cannot be
/// sized. A top-level variable may expand to multiple tracks, so only use a
/// literal author fallback when substitution actually produced a non-finite
/// length. An unresolved calc occupies one slot; leave its size intrinsic.
pub fn grid_preview(source: &str, unresolved: &str) -> Option<V> {
    let (name, raw) = source.split_once(':')?;
    if !name.trim().eq_ignore_ascii_case("grid-template-columns") {
        return None;
    }
    let raw = raw.trim().trim_end_matches(';').trim();
    let parts = split_track_list(raw);
    if parts.len() < 2 || raw.matches("var(").count() != 1 {
        return None;
    }
    let observed = split_track_list(unresolved);
    if parts.len() != observed.len() {
        return None;
    }
    let mut tracks = Vec::new();
    for (part, actual) in parts.into_iter().zip(observed) {
        let track = if let Some(var) = part.strip_prefix("var(").and_then(|s| s.strip_suffix(')')) {
            let (name, fallback) = var.split_once(',')?;
            let non_finite = actual.split(['(', ')', ',', ' ']).any(|token| {
                token.strip_prefix("NaN").is_some_and(|unit| {
                    matches!(unit, "px" | "rem" | "em" | "%" | "vh" | "vw" | "fr")
                })
            });
            if !name.trim().starts_with("--") || !non_finite {
                return None;
            }
            grid_track(fallback.trim())?
        } else if part.starts_with("calc(")
            && part.contains("var(--")
            && part.ends_with(')')
            && unresolved == raw
        {
            split_top_level_commas(part)?;
            m::GridTrack::Keyword(m::GridTrackKeyword::Auto)
        } else {
            if part != actual {
                return None;
            }
            grid_track(part)?
        };
        tracks.push(track);
    }
    Some(V::Tracks { tracks })
}

fn auto_fit_grid_minimum(raw: &str) -> Option<V> {
    // Whitespace separates tokens. Removing it would also accept invalid
    // minima such as "2 4px" or a split "auto- fit" keyword.
    let inner = raw.trim().strip_prefix("repeat(")?.strip_suffix(')')?;
    let parts = split_top_level_commas(inner)?;
    let ["auto-fit", track] = parts.as_slice() else {
        return None;
    };
    let bounds = split_top_level_commas(track.strip_prefix("minmax(")?.strip_suffix(')')?)?;
    let [minimum, "1fr"] = bounds.as_slice() else {
        return None;
    };
    let value = length(minimum)?;
    (!matches!(value,V::Length {value, ..} if value < 0.0 || !value.is_finite())).then_some(value)
}

pub(super) fn grid_template_value(raw: &str) -> Option<(Vec<P>, V)> {
    if let Some(value) = grid_tracks(raw) {
        return Some((vec![P::GridTemplateColumns], value));
    }
    auto_fit_grid_minimum(raw).map(|value| (vec![P::GridColumnMinimum], value))
}

pub(super) fn declaration(name: &str, raw: &str) -> Option<(P, Option<V>)> {
    Some(match name {
        "grid-auto-flow" => {
            let value = raw.trim().to_ascii_lowercase();
            (
                P::GridAutoFlow,
                matches!(value.as_str(), "row" | "column").then_some(V::Keyword { value }),
            )
        }
        "grid-auto-columns" | "grid-auto-rows" => {
            // Implicit tracks cycle as written. They do not accept repeat() or line names.
            let axis = if name == "grid-auto-columns" {
                P::GridAutoColumns
            } else {
                P::GridAutoRows
            };
            (axis, crate::value::grid_tracks(&raw.to_ascii_lowercase()))
        }
        "grid-template-areas" => (
            P::GridTemplateAreas,
            Some(crate::value::grid_template_areas(raw)),
        ),
        "grid-column-start" => (
            P::GridColumnStart,
            crate::value::grid_line_value(raw, false),
        ),
        "grid-column-end" => (P::GridColumnEnd, crate::value::grid_line_value(raw, true)),
        "grid-row-start" => (P::GridRowStart, crate::value::grid_line_value(raw, false)),
        "grid-row-end" => (P::GridRowEnd, crate::value::grid_line_value(raw, true)),
        _ => return None,
    })
}
