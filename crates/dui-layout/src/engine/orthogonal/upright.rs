//! Which characters of a vertical line stand upright (CSS Writing Modes 4 §5.1).
//!
//! With `text-orientation: mixed` a character takes its Unicode `Vertical_Orientation`
//! (UAX #50): `R` turns with the line and the others stand upright. The standard lets `Tr`
//! turn in a font without a vertical form of it; Chrome 161 stands it up in every font, as
//! `ー` in Apple SD Gothic Neo shows. `upright` stands every character up and `sideways` turns
//! every one. The `sideways-*` writing modes turn every character as `sideways` does (§3.1).
//!
//! An upright character is drawn in the vertical form its font has (OpenType `vert`), and in
//! its horizontal form when the font has none.

use super::orientation_data::RANGES;
use crate::measure::TextStyle;
use dui_core::source_model as sm;

/// The `Vertical_Orientation` of a character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Orientation {
    Upright,
    /// Upright, in a vertical form the font may have (`Tu`).
    TransformedUpright,
    /// Upright in a vertical form, or turned with the line in a font without one (`Tr`).
    TransformedRotated,
    Rotated,
}

pub(super) fn orientation(ch: char) -> Orientation {
    let code = u32::from(ch);
    RANGES
        .binary_search_by(|&(low, high, _)| {
            if high < code {
                std::cmp::Ordering::Less
            } else if low > code {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .ok()
        .and_then(|index| RANGES.get(index))
        .map_or(Orientation::Rotated, |&(_, _, orientation)| orientation)
}

/// `verticalGlyphOrientation`, and the `sideways-*` writing modes that turn every glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Glyphs {
    Mixed,
    Upright,
    Sideways,
}

impl Glyphs {
    pub(super) fn from_keyword(keyword: &str) -> Option<Glyphs> {
        match keyword {
            "mixed" => Some(Glyphs::Mixed),
            "upright" => Some(Glyphs::Upright),
            "sideways" => Some(Glyphs::Sideways),
            _ => None,
        }
    }

    pub(super) fn stands(self, ch: char) -> bool {
        match self {
            Glyphs::Mixed => orientation(ch) != Orientation::Rotated,
            Glyphs::Upright => true,
            Glyphs::Sideways => false,
        }
    }
}

/// The runs of `text` that stand alike, as byte ranges with whether they stand upright.
/// Each upright character is a run of its own, so it gets its own cell of the line.
pub(super) fn runs(text: &str, glyphs: Glyphs) -> Vec<(std::ops::Range<usize>, bool)> {
    let mut out: Vec<(std::ops::Range<usize>, bool)> = Vec::new();
    for (start, ch) in text.char_indices() {
        let end = start + ch.len_utf8();
        let upright = glyphs.stands(ch);
        match out.last_mut() {
            Some((range, false)) if !upright => range.end = end,
            _ => out.push((start..end, upright)),
        }
    }
    out
}

/// The feature that gives a character its vertical form, which moves the ideographic comma to
/// the top right of its cell and turns brackets. The half-width form is one of horizontal
/// lines; the cell of the character already has the half length.
pub(super) fn in_vertical_form(style: &TextStyle) -> TextStyle {
    let mut style = style.clone();
    style.font.features.retain(|part| part.tag != "halt");
    if !style.font.features.iter().any(|part| part.tag == "vert") {
        style.font.features.push(sm::FontFeatureSetting {
            tag: "vert".to_owned(),
            value: 1,
        });
    }
    style
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ideographs_stand_and_latin_letters_turn() {
        assert_eq!(orientation('国'), Orientation::Upright);
        assert_eq!(orientation('あ'), Orientation::Upright);
        assert_eq!(orientation('a'), Orientation::Rotated);
        assert_eq!(orientation('1'), Orientation::Rotated);
        assert_eq!(orientation('、'), Orientation::TransformedUpright);
        assert_eq!(orientation('「'), Orientation::TransformedRotated);
        let runs = runs("国a国bc 12あ", Glyphs::Mixed);
        let upright: Vec<bool> = runs.iter().map(|(_, upright)| *upright).collect();
        assert_eq!(upright, [true, false, true, false, true]);
        assert_eq!(runs.len(), 5);
        // Chrome 161: also in a font without a vertical form of it.
        assert!(Glyphs::Mixed.stands('ー') && Glyphs::Mixed.stands('「'));
        assert_eq!(super::runs("ab", Glyphs::Upright).len(), 2);
        assert_eq!(super::runs("国国", Glyphs::Sideways).len(), 1);
    }
}
