//! Grid track lists.

use crate::value::length::{css_components, numeric_length};
use dui_core::source_model as m;
use dui_core::source_model::StyleValue as V;

/// Fold additive tracks without assuming a root font size or percentage basis.
/// Keep CSS's required whitespace around binary signs through tokenization.
pub(crate) fn grid_length(raw: &str) -> Option<m::Length> {
    let Some(inner) = raw.strip_prefix("calc(").and_then(|v| v.strip_suffix(')')) else {
        return numeric_length(raw);
    };
    // Unitless zero is a number inside a calculation, even in a length context.
    let length = |s: &str| if s == "0" { None } else { numeric_length(s) };
    let mut terms = inner.split_ascii_whitespace();
    let mut total = length(terms.next()?)?;
    for _ in 0..64 {
        let Some(sign) = terms.next() else {
            return (total.value >= 0.0 && total.value.is_finite()).then_some(total);
        };
        let term = length(terms.next()?)?;
        if term.unit != total.unit {
            return None;
        }
        match sign {
            "+" => total.value += term.value,
            "-" => total.value -= term.value,
            _ => return None,
        }
    }
    None
}

pub(super) fn grid_track(raw: &str) -> Option<m::GridTrack> {
    let raw = raw.trim();
    if let Some(inner) = raw
        .strip_prefix("minmax(")
        .and_then(|inner| inner.strip_suffix(')'))
    {
        let (min, max) = inner.split_once(',')?;
        let min = grid_breadth(min.trim())?;
        if matches!(min, m::GridTrack::Fraction(_)) {
            return None;
        }
        return Some(m::GridTrack::MinMax(m::MinMaxTrack {
            min: Box::new(min),
            max: Box::new(grid_breadth(max.trim())?),
        }));
    }
    grid_breadth(raw)
}

// A minmax bound is a single breadth, never another track function.
fn grid_breadth(raw: &str) -> Option<m::GridTrack> {
    if raw.eq_ignore_ascii_case("auto") {
        return Some(m::GridTrack::Keyword(m::GridTrackKeyword::Auto));
    }
    if raw.eq_ignore_ascii_case("min-content") {
        return Some(m::GridTrack::Keyword(m::GridTrackKeyword::MinContent));
    }
    if raw.eq_ignore_ascii_case("max-content") {
        return Some(m::GridTrack::Keyword(m::GridTrackKeyword::MaxContent));
    }
    if let Some(fraction) = raw.strip_suffix("fr") {
        let fr = fraction.parse::<f64>().ok()?;
        return (fr.is_finite() && fr >= 0.)
            .then_some(m::GridTrack::Fraction(m::FractionTrack { fr }));
    }
    let length = grid_length(raw)?;
    (length.value >= 0.).then_some(m::GridTrack::Length(length))
}

pub fn grid_tracks(raw: &str) -> Option<V> {
    let parts = css_components(raw.trim())?;
    if parts.is_empty() {
        return None;
    }
    Some(V::Tracks {
        tracks: parts
            .into_iter()
            .map(grid_track)
            .collect::<Option<Vec<_>>>()?,
    })
}

pub const NUMERIC_GRID_SPAN_REASON: &str =
    "Numeric grid span requires start and end placement composition";
