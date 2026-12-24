//! Combines the vertical metrics of the faces of a line into its height and baseline.

use super::{
    face_choice::{Choice, Reason},
    font_data::VerticalMetrics,
};
use dui_layout::inline_leading_metrics;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub(super) struct ScaledVerticalMetrics {
    pub(super) ascent: f64,
    pub(super) descent: f64,
    pub(super) line_height: f64,
}

pub(super) struct PreparedLineMetrics {
    pub(super) base: ScaledVerticalMetrics,
    pub(super) faces: BTreeMap<usize, ScaledVerticalMetrics>,
    pub(super) choices: BTreeMap<char, usize>,
}

impl PreparedLineMetrics {
    pub(super) fn for_line(&self, line: &str) -> Option<ScaledVerticalMetrics> {
        let leaded = |metrics: ScaledVerticalMetrics| {
            inline_leading_metrics(metrics.ascent, metrics.descent, metrics.line_height)
        };
        let (mut ascent, mut descent) = leaded(self.base);
        for ch in line.chars() {
            let index = self.choices.get(&ch)?;
            let face = self.faces.get(index)?;
            let (face_ascent, face_descent) = leaded(*face);
            ascent = ascent.max(face_ascent);
            descent = descent.max(face_descent);
        }
        Some(ScaledVerticalMetrics {
            ascent,
            descent,
            line_height: ascent + descent,
        })
    }
}

#[derive(Clone, Copy)]
pub(super) enum FirstAvailableVertical {
    Metrics {
        choice: Choice,
        metrics: VerticalMetrics,
    },
    Deterministic,
    Unknown(Reason),
}

#[derive(Clone, Copy)]
pub(super) enum NormalLineHeight {
    Archived(f64),
    Deterministic,
    Unknown(Reason),
}

/// Selection failures after the archive has named a face make its vertical
/// metrics unproven. Plain absence, unicode-range exclusion and missing glyph
/// coverage instead mean the browser would use unarchived font machinery, whose
/// deterministic fallback is the documented evidence in this harness.
pub(super) fn archived_vertical_error(reason: Reason) -> bool {
    matches!(
        reason,
        "unsupported-weight"
            | "invalid-unicode-range"
            | "ambiguous-face"
            | "unverified-face"
            | "unsupported-style"
            | "face-limit"
            | "unavailable-asset"
            | "invalid-face"
            | "unverified-cmap"
            | "selection-limit"
            | "unsupported-vertical-metrics"
            | "platform-metric-adjustment"
            | "variable-vertical-metrics"
    )
}
