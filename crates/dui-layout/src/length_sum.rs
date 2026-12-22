//! Pixels of a length that may add several units, such as `calc(50% + 10px)`.

use dui_core::source_model as sm;

use crate::style::{LayoutEnvironment, length_px};

/// The length in pixels; `None` when one of its units has no known size here.
pub(crate) fn px(
    length: &sm::LengthSum,
    env: LayoutEnvironment,
    font_size: f64,
    percent_base: f64,
) -> Option<f64> {
    length.resolve(|term| length_px(term, env, font_size, percent_base))
}

/// Whether a percentage is added to another length, so that no single unit holds it.
pub(crate) fn adds_percentage(length: &sm::LengthSum) -> bool {
    length.single().is_none()
        && length
            .terms()
            .iter()
            .any(|term| term.unit == sm::LengthUnit::Percent)
}

/// Whether layout can size every one of `tracks`: a track is a percentage or a length, and not
/// both at once.
pub(crate) fn tracks_are_sizable(tracks: &[sm::GridTrack]) -> bool {
    tracks.iter().all(|track| match track {
        sm::GridTrack::Length(length) => !adds_percentage(length),
        sm::GridTrack::MinMax(track) => {
            tracks_are_sizable(std::slice::from_ref(&track.min))
                && tracks_are_sizable(std::slice::from_ref(&track.max))
        }
        sm::GridTrack::Fraction(_) | sm::GridTrack::Keyword(_) => true,
    })
}
