//! Why the GPUI painter cannot draw some text styles, stated by the API limit that stops it.

use crate::{RValue, RenderEnv};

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
        "textSizeAdjust" => "a phone scales text by this percentage, dui-layout does not",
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

/// From this width of the window on, in CSS pixels, a display does not count as small. A choice:
/// CSS leaves "small" open, and browsers go by the device, which dui does not know. It is the
/// width in dp from which Android calls a device a tablet.
const TABLET: f32 = 600.0;

/// Whether `text-size-adjust` leaves the text as it is. CSS Size Adjustment 1: `none` and
/// `100%` ask for no change, and only devices with a small display make one at all.
pub(crate) fn keeps_text_size(property: &str, value: &RValue, env: &RenderEnv) -> bool {
    if property != "textSizeAdjust" {
        return false;
    }
    env.width >= TABLET
        || matches!(value, RValue::Number(factor) if *factor == 1.0)
        || matches!(value, RValue::Keyword(keyword) if keyword == "none")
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
