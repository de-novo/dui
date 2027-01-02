//! Properties whose values change halfway although their kind could blend.

use dui_core::source_model::StyleProperty;

/// Measured in Chromium 161 with values such as 1 and 3 or 10px and 30px; the
/// specifications give these properties the animation type `discrete` too (CSS Grid 2 §8.3,
/// Compatibility §4, CSS Overflow 4 §4.1, CSS Inline 3 §3.2, CSS Text 4 §6.3.2).
pub(super) fn changes_halfway(property: StyleProperty) -> bool {
    use StyleProperty as P;
    matches!(
        property,
        P::GridAutoColumns
            | P::GridAutoRows
            | P::GridColumnStart
            | P::GridColumnEnd
            | P::GridColumnSpan
            | P::GridRowStart
            | P::GridRowEnd
            | P::GridRowSpan
            | P::TextStrokeWidth
            | P::MaxLines
            | P::BalancedLineCount
            | P::HyphenationLimits
            | P::InitialLetterSize
            | P::InitialLetterSink
            | P::OverflowClipMargin
    )
}
