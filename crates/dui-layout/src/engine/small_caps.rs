//! Small capitals a font does not have. CSS Fonts 4 §6.6 `font-variant-caps` lets a browser
//! draw them as smaller capitals; the size is the one Chrome uses.
use super::{shared_style::SharedStyle, style_values::keyword};
use crate::{
    measure::{TextMeasurer, TextStyle},
    style::ComputedStyle,
};
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};
use unicode_segmentation::UnicodeSegmentation;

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
    /// Only the graphemes that needed fallback, or the whole run.
    selected: Option<BTreeSet<usize>>,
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
    // Expansion generally supplies the OpenType features too. A keyword
    // alone still requests the font's glyphs. Explicit feature settings,
    // including zero, take precedence over a keyword (CSS Fonts 4 §7.2).
    fn with_features(style: &TextStyle, needed: Needed) -> Self {
        let mut other = None;
        for &(tag, _) in needed {
            if !style.font.features.iter().any(|feature| feature.tag == tag) {
                let target = other.get_or_insert_with(|| style.clone());
                target.font.features.push(sm::FontFeatureSetting {
                    tag: tag.to_owned(),
                    value: 1,
                });
            }
        }
        Self {
            style: other.map(SharedStyle::from),
            faked: None,
        }
    }

    pub fn of(
        text: &str,
        style: &TextStyle,
        inherited: &ComputedStyle,
        measurer: &mut dyn TextMeasurer,
    ) -> Self {
        // Only `font-variant-caps` asks for small capitals; the same features in
        // `font-feature-settings` never make them up (CSS Fonts 4 §6.6).
        let synthetic =
            keyword(&inherited.values, sm::StyleProperty::FontSynthesisSmallCaps) != Some("none");
        let (which, asked, instead): (_, Needed, Needed) =
            match keyword(&inherited.values, sm::StyleProperty::FontVariantCaps) {
                // Without synthesis Chrome falls back to the font's small
                // capitals for lowercase text when it has no unicase glyphs.
                Some("unicase") if !synthetic => {
                    (Which::NotLowercase, &[("unic", 'A')], &[("smcp", 'a')])
                }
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
        let genuine = if has(asked) {
            Some(asked)
        } else if !instead.is_empty() && has(instead) {
            Some(instead)
        } else {
            None
        };
        let mut caps = genuine.map_or_else(Self::default, |tags| Self::with_features(style, tags));
        if !synthetic {
            return caps;
        }
        let selected = if let Some(tags) = genuine {
            if text.is_ascii() || tags.iter().any(|(tag, _)| !matches!(*tag, "smcp" | "c2sc")) {
                return caps;
            }
            let offsets = fallback_offsets(text, tags, style, &plain, measurer);
            if offsets.is_empty() {
                return caps;
            }
            Some(offsets)
        } else {
            None
        };
        plain.font.glyphs = Some(crate::measure::GlyphShape {
            size: scale(style.font.size),
            ..plain.font.glyphs.unwrap_or_default()
        });
        caps.faked = Some(Faked {
            which,
            style: plain.into(),
            selected,
        });
        caps
    }
}

/// A feature on an ASCII sample does not establish coverage of another
/// script or a base plus its marks. Probe each distinct grapheme only once.
fn fallback_offsets(
    text: &str,
    tags: Needed,
    style: &TextStyle,
    plain: &TextStyle,
    measurer: &mut dyn TextMeasurer,
) -> BTreeSet<usize> {
    let mut offsets = BTreeSet::new();
    let mut known = BTreeMap::new();
    for (at, cluster) in text.grapheme_indices(true) {
        if cluster.is_ascii() {
            continue;
        }
        let use_fallback = known.entry(cluster).or_insert_with(|| {
            let Some(first) = cluster.chars().next() else {
                return false;
            };
            let Some(&(tag, sample)) = tags.iter().find(|(_, sample)| {
                sample.is_lowercase() && first.is_lowercase()
                    || sample.is_uppercase() && first.is_uppercase()
            }) else {
                return false;
            };
            !style
                .font
                .features
                .iter()
                .any(|f| f.tag == tag && f.value == 0)
                && measurer.fallback_lacks_alternate(tag, sample, cluster, plain)
        });
        if *use_fallback {
            offsets.extend(cluster.char_indices().map(|(byte, _)| at + byte));
        }
    }
    offsets
}

impl Faked {
    /// What a character is drawn as, when that is something smaller. `before` is whether the
    /// character before it became smaller, which an accent follows.
    pub fn small(
        &self,
        at: usize,
        ch: char,
        before: bool,
    ) -> Option<(std::char::ToUppercase, &SharedStyle)> {
        if let Some(selected) = &self.selected {
            return selected
                .contains(&at)
                .then(|| (ch.to_uppercase(), &self.style));
        }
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
    use super::{Caps, ComputedStyle, TextMeasurer, TextStyle, scale, sm};
    use crate::measure::TextMeasure;

    struct Face(&'static [&'static str]);

    impl TextMeasurer for Face {
        fn measure(&mut self, _: &str, _: &TextStyle, _: Option<f64>) -> TextMeasure {
            TextMeasure::default()
        }

        fn has_glyph_for(&mut self, feature: &str, _: char, _: &TextStyle) -> bool {
            self.0.contains(&feature)
        }

        fn fallback_lacks_alternate(
            &mut self,
            tag: &str,
            sample: char,
            cluster: &str,
            style: &TextStyle,
        ) -> bool {
            assert!(style.font.features.is_empty());
            matches!(
                (tag, sample, cluster),
                ("smcp", 'a', "e\u{301}" | "é") | ("c2sc", 'A', "Ω")
            )
        }
    }

    fn request(caps: &str, synthesis: &str) -> ComputedStyle {
        let mut input = ComputedStyle::default();
        for (property, value) in [
            (sm::StyleProperty::FontVariantCaps, caps),
            (sm::StyleProperty::FontSynthesisSmallCaps, synthesis),
        ] {
            input.values.insert(
                property,
                sm::StyleValue::Keyword {
                    value: value.into(),
                },
            );
        }
        input
    }

    #[test]
    fn fallback_selects_whole_graphemes_without_replacing_primary_alternates() {
        let text = "ae\u{301}Ωéße\u{301}A";
        for word in ["small-caps", "all-small-caps"] {
            let caps = Caps::of(
                text,
                &TextStyle::default(),
                &request(word, "auto"),
                &mut Face(&["smcp", "c2sc"]),
            );
            assert!(caps.style.is_some());
            let synthetic = caps.faked.expect("fallback");
            let chosen = text
                .char_indices()
                .filter_map(|(at, ch)| synthetic.small(at, ch, false).map(|(upper, _)| upper))
                .flatten()
                .collect::<String>();
            let expected = if word == "small-caps" {
                "E\u{301}ÉE\u{301}"
            } else {
                "E\u{301}ΩÉE\u{301}"
            };
            assert_eq!(chosen, expected);
        }
    }

    #[test]
    fn fallback_honours_synthesis_and_explicit_feature_settings() {
        let mut style = TextStyle::default();
        let mut face = Face(&["smcp"]);
        assert!(
            Caps::of(
                "e\u{301}",
                &style,
                &request("small-caps", "none"),
                &mut face
            )
            .faked
            .is_none()
        );
        style.font.features.push(sm::FontFeatureSetting {
            tag: "smcp".into(),
            value: 0,
        });
        assert!(
            Caps::of(
                "e\u{301}",
                &style,
                &request("small-caps", "auto"),
                &mut face
            )
            .faked
            .is_none()
        );
        assert!(
            Caps::of("é", &style, &ComputedStyle::default(), &mut face)
                .faked
                .is_none()
        );
    }

    #[test]
    fn small_caps_keywords_use_real_alternates_even_when_synthesis_is_off() {
        for (word, expected) in [
            ("small-caps", &["smcp"][..]),
            ("all-small-caps", &["smcp", "c2sc"]),
            ("petite-caps", &["smcp"]),
            ("all-petite-caps", &["smcp", "c2sc"]),
            ("unicase", &["smcp"]),
        ] {
            let input = request(word, "none");
            let style = TextStyle::default();
            let result = Caps::of("", &style, &input, &mut Face(&["smcp", "c2sc"]));
            assert!(result.faked.is_none());
            let own = result.style.expect("real alternates");
            assert_eq!(
                own.font
                    .features
                    .iter()
                    .map(|f| f.tag.as_str())
                    .collect::<Vec<_>>(),
                expected
            );
            let missing = Caps::of("", &style, &input, &mut Face(&[]));
            assert!(missing.faked.is_none() && missing.style.is_none());
        }
    }

    #[test]
    fn small_caps_respect_explicit_settings_and_actual_coverage() {
        let mut style = TextStyle::default();
        style.font.features.push(sm::FontFeatureSetting {
            tag: "smcp".into(),
            value: 0,
        });
        let input = request("small-caps", "auto");
        let off = Caps::of("", &style, &input, &mut Face(&["smcp"]));
        assert!(off.faked.is_none() && off.style.is_none());
        let petite = request("petite-caps", "auto");
        let chosen = Caps::of(
            "",
            &TextStyle::default(),
            &petite,
            &mut Face(&["pcap", "smcp"]),
        );
        assert_eq!(
            chosen.style.expect("petite face").font.features[0].tag,
            "pcap"
        );
        let missing = Caps::of("", &TextStyle::default(), &input, &mut Face(&[]));
        assert!(missing.faked.is_some());
    }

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
