//! Small capitals a font does not have. CSS Fonts 4 §6.6 `font-variant-caps` lets a browser
//! draw them as smaller capitals; the size is the one Chrome uses.
use super::{shared_style::SharedStyle, style_values::keyword};
use crate::{
    measure::{TextMeasurer, TextStyle},
    style::ComputedStyle,
};
use dui_core::source_model as sm;

/// The size of a made-up small capital. Measured in Chrome: Arial `A` for `a` in 100px small
/// capitals is as wide as the `A` of 70px text.
const SIZE: f64 = 0.7;

/// The size of a made-up small capital as a part of the text's `size`. Chrome 161 rounds it to
/// whole pixels, half up: in 25px and 45px small capitals, an `a` is as wide as the `A` of
/// 18px and 32px text, for an installed font and a page's own font alike. Chrome multiplies in
/// single precision, where 45 × 0.7 is 31.5 and not a little less.
fn scale(size: f64) -> f64 {
    if size > 0.0 {
        f64::from((size as f32 * SIZE as f32).round()) / size
    } else {
        SIZE
    }
}

/// Which characters become smaller capitals.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Which {
    Lowercase,
    Everything,
    /// `unicase`: the capitals, digits and marks; lowercase letters stay.
    NotLowercase,
}

/// The small capitals of a text, when its font lacks the ones the style asks for.
pub(super) struct Faked {
    which: Which,
    style: SharedStyle,
}

/// How a text draws the capitals `font-variant-caps` asks for.
#[derive(Default)]
pub(super) struct Caps {
    /// The style of the whole text when the font has other capitals than the ones asked for:
    /// petite capitals become small capitals, `unicase` the small forms of capitals.
    pub style: Option<SharedStyle>,
    /// The smaller capitals made up when the font has none of them.
    pub faked: Option<Faked>,
}

const TAGS: [&str; 5] = ["smcp", "c2sc", "pcap", "c2pc", "unic"];

/// The features a keyword asks for and the ones Chrome draws instead when the font lacks them
/// (CSS Fonts 4 §6.6), each with a character it changes.
type Needed = &'static [(&'static str, char)];

impl Caps {
    pub fn of(
        style: &TextStyle,
        inherited: &ComputedStyle,
        measurer: &mut dyn TextMeasurer,
    ) -> Self {
        // Only `font-variant-caps` asks for small capitals; the same features in
        // `font-feature-settings` never make them up (CSS Fonts 4 §6.6).
        let (which, asked, instead): (_, Needed, Needed) =
            match keyword(&inherited.values, sm::StyleProperty::FontVariantCaps) {
                Some("unicase") => (Which::NotLowercase, &[("unic", 'A')], &[("c2sc", 'A')]),
                Some("all-small-caps") => (Which::Everything, &[("smcp", 'a'), ("c2sc", 'A')], &[]),
                Some("all-petite-caps") => (
                    Which::Everything,
                    &[("pcap", 'a'), ("c2pc", 'A')],
                    &[("smcp", 'a'), ("c2sc", 'A')],
                ),
                Some("small-caps") => (Which::Lowercase, &[("smcp", 'a')], &[]),
                Some("petite-caps") => (Which::Lowercase, &[("pcap", 'a')], &[("smcp", 'a')]),
                Some(_) | None => return Self::default(),
            };
        if keyword(&inherited.values, sm::StyleProperty::FontSynthesisSmallCaps) == Some("none") {
            return Self::default();
        }
        let mut plain = style.clone();
        plain
            .font
            .features
            .retain(|feature| !TAGS.contains(&feature.tag.as_str()));
        let mut has = |needed: Needed| {
            needed
                .iter()
                .all(|&(tag, sample)| measurer.has_glyph_for(tag, sample, &plain))
        };
        if has(asked) {
            return Self::default();
        }
        if !instead.is_empty() && has(instead) {
            let mut other = plain.clone();
            other
                .font
                .features
                .extend(instead.iter().map(|&(tag, _)| sm::FontFeatureSetting {
                    tag: tag.to_owned(),
                    value: 1,
                }));
            return Self {
                style: Some(other.into()),
                faked: None,
            };
        }
        plain.font.glyphs = Some(crate::measure::GlyphShape {
            size: scale(style.font.size),
            ..plain.font.glyphs.unwrap_or_default()
        });
        Self {
            style: None,
            faked: Some(Faked {
                which,
                style: plain.into(),
            }),
        }
    }
}

impl Faked {
    /// What a character is drawn as, when that is something smaller. `before` is whether the
    /// character before it became smaller, which an accent follows.
    pub fn small(&self, ch: char, before: bool) -> Option<(std::char::ToUppercase, &SharedStyle)> {
        let accent = matches!(ch, '\u{300}'..='\u{36f}');
        let capital = ch.to_uppercase();
        let lowercase = !(capital.len() == 1 && capital.clone().next() == Some(ch));
        let small = match self.which {
            _ if accent => before,
            Which::Lowercase => lowercase,
            Which::Everything => true,
            Which::NotLowercase => !lowercase,
        };
        small.then_some((capital, &self.style))
    }
}

#[cfg(test)]
mod tests {
    use super::scale;

    #[test]
    fn a_made_up_small_capital_has_a_whole_pixel_size() {
        // Chrome 161: the size each small capital `a` measured as.
        for (size, drawn) in [
            (10.0, 7.0),
            (25.0, 18.0),
            (28.0, 20.0),
            (33.3, 23.0),
            (45.0, 32.0),
        ] {
            assert!((scale(size) * size - drawn).abs() < 1e-9, "{size}px");
        }
    }
}
