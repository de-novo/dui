//! Why the GPUI painter cannot draw some text styles, stated by the API limit that stops it.

/// The reason a text style with a non-initial value is not drawn, when it is one of the
/// text styles this painter knows a precise limit for.
pub fn reason(property: &str) -> Option<&'static str> {
    Some(match property {
        "fontPalette" => {
            "gpui 0.3 `Font` has no palette selector; color glyphs paint with the font's default palette"
        }
        "fontSynthesisWeight"
        | "fontSynthesisStyle"
        | "fontSynthesisSmallCaps"
        | "fontSynthesisPosition" => {
            "gpui 0.3 `Font` asks the platform for a weight and style and cannot forbid a synthesized face"
        }
        "glyphSmoothing" => {
            "gpui 0.3 picks glyph anti-aliasing per font and size (`recommended_rendering_mode`) with no per-run control"
        }
        "textSizeAdjust" => "dui-layout applies no automatic text inflation to adjust",
        "initialLetterSize" | "initialLetterSink" => {
            "dui-layout lays out a first letter as an inline box or a float, not yet as a drop cap sized and sunk over several lines"
        }
        "bidiMode" => {
            "dui-layout places inline text left to right in logical order and runs no bidirectional reordering"
        }
        "textEmphasisMark" | "textEmphasisPosition" => {
            "marks are painted, but dui-layout does not yet reserve the line room they may need"
        }
        "textDecorationInsetStart" | "textDecorationInsetEnd" => {
            "`auto` and percentage insets have no length CSS defines yet"
        }
        "textBoxEdge" => {
            "ideographic edges need ideographic baselines the text measurer does not give"
        }
        "hyphenation" => {
            "automatic hyphenation needs a hyphenation dictionary, and none is bundled"
        }
        "textAutospace" | "textSpacingTrim" => {
            "dui-layout inserts no ideograph spacing and trims no full-width punctuation yet"
        }
        "truncationPosition" => "dui-layout truncates only at the end of a line",
        "textWidthBasis"
        | "baselineSource"
        | "firstBaselineOffset"
        | "lastBaselineOffset"
        | "fontExtentPadding" => "dui-layout does not apply this text metric yet",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_text_limits_name_their_cause() {
        assert!(reason("fontPalette").is_some_and(|text| text.contains("palette")));
        assert!(reason("bidiMode").is_some());
        assert_eq!(reason("width"), None);
    }
}
