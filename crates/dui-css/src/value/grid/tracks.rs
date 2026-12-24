//! Grid track lists.

use crate::value::length::css_components;
use crate::value::unit::numeric_length;
use dui_core::source_model as m;
use dui_core::source_model::StyleValue as V;

/// A track length. A calculation below zero counts as zero.
pub(crate) fn grid_length(raw: &str) -> Option<m::LengthSum> {
    let length = if raw.starts_with("calc(") {
        crate::length_sum::length_from_zero(raw)?
    } else {
        numeric_length(raw)?.into()
    };
    let finite = length.terms().iter().all(|term| term.value.is_finite());
    finite.then_some(length)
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
    let below_zero = length.single().is_some_and(|only| only.value < 0.);
    (!below_zero).then_some(m::GridTrack::Length(length))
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
