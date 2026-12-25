//! Letters that move closer before a line is truncated (UIKit
//! `allowsDefaultTighteningForTruncation`, SwiftUI `allowsTightening`): a line that is only
//! a little too long shows all its text instead of an ellipsis.

use super::{
    inline::items::{InlineSegment, InlineToken},
    style_values::{keyword, number},
    text_scale::is_system_font,
    truncation,
    truncation::INLINE_TRUNCATION_EPSILON,
};
use crate::style::ComputedStyle;
use dui_core::source_model as sm;

/// How far letters may move together before a line is cut.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Tightening {
    #[default]
    Never,
    /// As far as the system chooses.
    System,
    /// Until the text was longer than its line by this part of the line
    /// (`NSParagraphStyle.tighteningFactorForTruncation`).
    Share(f64),
}

/// The part of the font size that AppKit takes from each gap between two letters when
/// `allowsDefaultTighteningForTruncation` is set, measured on macOS 26.
const FONT_GAP: f64 = 0.03;
/// The same for the font of the system, which has a tight setting of its own.
const SYSTEM_FONT_GAP: f64 = 0.0137;

impl Tightening {
    /// AppKit leaves the letters alone at a limit of 0 even where the system may move them,
    /// and otherwise takes the limit only where the system may not.
    pub fn of(style: &ComputedStyle) -> Self {
        let allowed =
            keyword(&style.values, sm::StyleProperty::TruncationTightening) == Some("allow");
        let limit = number(&style.values, sm::StyleProperty::TruncationTighteningLimit);
        match (allowed, limit) {
            (_, Some(limit)) if limit <= 0.0 => Self::Never,
            (true, _) => Self::System,
            (false, Some(limit)) => Self::Share(limit),
            (false, None) => Self::Never,
        }
    }

    /// Whether `own` tokens, `excess` too long for `available`, may move together.
    fn reaches(self, own: &[InlineToken], available: f64, excess: f64) -> bool {
        match self {
            Self::Never => false,
            Self::Share(limit) => excess <= available * limit,
            Self::System => {
                let count: usize = own.iter().map(letters).sum();
                let gaps: f64 = own
                    .iter()
                    .filter(|token| letters(token) > 0)
                    .flat_map(|token| &token.segments)
                    .map(|part| gap_of(part) * part.text.chars().count() as f64)
                    .sum();
                excess <= gaps * count.saturating_sub(1) as f64 / count.max(1) as f64
            }
        }
    }
}

/// What the system may take from the gap after a letter of `part`.
fn gap_of(part: &InlineSegment) -> f64 {
    let font = &part.style.font;
    let share = if is_system_font(&font.family) {
        SYSTEM_FONT_GAP
    } else {
        FONT_GAP
    };
    share * font.size
}

/// The tokens with the letters of every one of `parts` that is a little too long moved
/// together. `None` when there is none.
pub(super) fn tighten(
    tokens: &[InlineToken],
    parts: &[truncation::Part],
    limit: Tightening,
) -> Option<Vec<InlineToken>> {
    let mut out: Option<Vec<InlineToken>> = None;
    for part in parts {
        let own = &tokens[part.tokens.clone()];
        let natural: f64 = own.iter().map(|token| token.width).sum();
        if natural <= part.available + INLINE_TRUNCATION_EPSILON
            || !limit.reaches(own, part.available, natural - part.available)
            || own.iter().any(|token| token.hard_break)
        {
            continue;
        }
        let count: usize = own.iter().map(letters).sum();
        if count < 2 {
            continue;
        }
        let closer = (natural - part.available) / (count - 1) as f64;
        let tightened = &mut out.get_or_insert_with(|| tokens.to_vec())[part.tokens.clone()];
        for token in &mut *tightened {
            if letters(token) == 0 {
                continue;
            }
            for segment in &mut token.segments {
                let less = closer * segment.text.chars().count() as f64;
                segment.width -= less;
                segment
                    .style
                    .change(|style| style.font.letter_spacing -= closer);
                segment.break_widths.clear();
                token.width -= less;
            }
        }
        // Nothing follows the last letter, so it keeps its advance.
        if let Some(token) = tightened.iter_mut().rfind(|token| letters(token) > 0) {
            token.width += closer;
            if let Some(segment) = token
                .segments
                .iter_mut()
                .rfind(|part| !part.text.is_empty())
            {
                segment.width += closer;
            }
        }
    }
    out
}

/// The letters of a token whose advances can change.
fn letters(token: &InlineToken) -> usize {
    if token.atomic.is_some() || token.tab.is_some() {
        return 0;
    }
    let count = |part: &InlineSegment| part.text.chars().count();
    token.segments.iter().map(count).sum()
}
