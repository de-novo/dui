//! Why the GPUI painter cannot draw some text styles, stated by the API limit that stops it.

/// Why `text-security: none` does not show the value of a password field.
pub const PASSWORD: &str = "the value of a password field is always painted masked";

/// The reason a text style with a non-initial value is not drawn, when it is one of the
/// text styles this painter knows a precise limit for.
pub fn reason(property: &str) -> Option<&'static str> {
    Some(match property {
        "fontPalette" => {
            "gpui 0.3 `Font` has no palette selector; color glyphs paint with the font's default palette"
        }
        "tallScriptGlyphVariant" => {
            "the compact glyphs of tall scripts belong to Android's own fonts, and no other installed font has them"
        }
        "rubyPosition" => {
            "an annotation beside each character needs upright vertical text in a horizontal line; it is drawn over its base"
        }
        "textSizeAdjust" => "dui-layout applies no automatic text inflation to adjust",
        "initialLetterSize" | "initialLetterSink" => {
            "dui-layout lays out a first letter as an inline box or a float, not yet as a drop cap sized and sunk over several lines"
        }
        "textDecorationInsetStart" | "textDecorationInsetEnd" => {
            "`auto` and percentage insets have no length CSS defines yet"
        }
        "textBoxEdge" => "the ink edges of a font's ideographs are not measured",
        "textAutospace" => {
            "Chrome replaces no spaces and separates no punctuation, so there is no reference for it"
        }
        "bidiMode" => "text overridden against its own direction is shaped in its natural order",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_text_limits_name_their_cause() {
        assert!(reason("fontPalette").is_some_and(|text| text.contains("palette")));
        assert!(reason("bidiMode").is_some_and(|text| text.contains("overridden")));
        assert_eq!(reason("width"), None);
    }
}
