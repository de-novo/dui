//! Letters that move closer before a line is truncated (UIKit
//! `allowsDefaultTighteningForTruncation`, SwiftUI `allowsTightening`): a line that is only
//! a little too long shows all its text instead of an ellipsis.

use super::{
    inline::items::{InlineSegment, InlineToken},
    style_values::keyword,
    truncation,
    truncation::INLINE_TRUNCATION_EPSILON,
};
use crate::style::ComputedStyle;
use dui_core::source_model as sm;

/// How much longer than its line a text may be, from `NSParagraphStyle`
/// `tighteningFactorForTruncation`: "the default value is 0.05".
const LIMIT: f64 = 1.05;

pub(super) fn allowed(style: &ComputedStyle) -> bool {
    keyword(&style.values, sm::StyleProperty::TruncationTightening) == Some("allow")
}

/// The tokens with the letters of every one of `parts` that is a little too long moved
/// together. `None` when there is none.
pub(super) fn tighten(
    tokens: &[InlineToken],
    parts: &[truncation::Part],
) -> Option<Vec<InlineToken>> {
    let mut out: Option<Vec<InlineToken>> = None;
    for part in parts {
        let own = &tokens[part.tokens.clone()];
        let natural: f64 = own.iter().map(|token| token.width).sum();
        if natural <= part.available + INLINE_TRUNCATION_EPSILON
            || natural > part.available * LIMIT
            || own.iter().any(|token| token.hard_break)
        {
            continue;
        }
        let count: usize = own.iter().map(letters).sum();
        if count == 0 {
            continue;
        }
        let closer = (natural - part.available) / count as f64;
        for token in &mut out.get_or_insert_with(|| tokens.to_vec())[part.tokens.clone()] {
            if letters(token) == 0 {
                continue;
            }
            for segment in &mut token.segments {
                let less = closer * segment.text.chars().count() as f64;
                segment.width -= less;
                segment.style.font.letter_spacing -= closer;
                segment.break_widths.clear();
                token.width -= less;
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
