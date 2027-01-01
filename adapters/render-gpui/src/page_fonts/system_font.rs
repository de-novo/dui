//! The system font of macOS at axis values that it does not take on its own. Core Text sets
//! its optical size from the font size, and GPUI asks for no other axes. A text that wants
//! others (`fontOpticalSize`, `font-variation-settings`) is drawn from the file of the font.
//!
//! Measured with "Hamburgefonstiv 0123" on macOS 26.5: at 34px it is 333.73px wide, and
//! 371.58px with `'opsz' 17` in Chrome 161; Core Text gives 371.41pt for that axis. In Chrome
//! `font-optical-sizing: none` changes nothing for this font.

use dui_core::source_model::{FontVariationAxis, FontVariationAxisOrigin as Origin};
use dui_layout::TextFont;
use serde_json::{Value, json};

/// The name GPUI has for the font.
pub(crate) const NAME: &str = ".SystemUIFont";

/// The `opsz` axis of the font: every size outside is drawn as the nearest end.
const OPTICAL_SIZES: (f64, f64) = (17.0, 28.0);

/// The `wght` axis of the nine weights Core Text has for apps, from 100 to 900
/// (`CTFontCopyVariation`). A browser sets the axis to the CSS weight instead.
const APP_WEIGHTS: [f64; 9] = [
    30.925, 110.725, 274.315, 400.0, 510.0, 590.0, 700.0, 860.0, 1000.0,
];

/// The faces of the font, as the `@font-face` rules of a page.
pub(super) fn faces() -> Vec<Value> {
    [
        ("normal", ".SFNS-Regular"),
        ("italic", ".SFNS-RegularItalic"),
    ]
    .into_iter()
    .map(|(style, file)| {
        json!({
            "family": NAME,
            "weight": "1 1000",
            "style": style,
            "screenEvidence": {"status": "applies"},
            "sources": [{"kind": "local", "name": file}],
        })
    })
    .collect()
}

/// The axis of `font` that the system font does not have at that value on its own, if any.
pub(crate) fn varied(font: &TextFont, web: bool) -> Option<&FontVariationAxis> {
    let optical = |size: f64| size.clamp(OPTICAL_SIZES.0, OPTICAL_SIZES.1);
    font.variation_axes
        .iter()
        .find(|axis| match (axis.origin, axis.tag.as_str()) {
            // `auto` of a browser, which leaves the system font to Core Text.
            (Origin::OpticalSizing, _) if web => false,
            (Origin::OpticalSizing | Origin::Explicit, "opsz") => {
                // The size may carry the noise of scaling it to a card and back.
                (optical(axis.value) - optical(font.size)).abs() > 1e-6
            }
            (Origin::Explicit, "wght") => axis.value != font.weight,
            (Origin::Explicit, "wdth") => axis.value != 100.0,
            (Origin::Explicit, "GRAD") => axis.value != 400.0,
            // Matching a face is up to the weight and the style; other axes the font has not.
            (Origin::OpticalSizing | Origin::Explicit | Origin::FontMatching, _) => false,
        })
}

/// Whether `font` is to stand without the spacing the system font brings for each size. Core
/// Text always adds it, so such a text is drawn from the file of the font too.
pub(crate) fn untracked(font: &TextFont) -> bool {
    font.glyphs.is_some_and(|glyphs| glyphs.without_tracking)
}

/// The `wght` axis that Core Text draws the weight of an app with.
pub(super) fn app_weight(weight: f64) -> f64 {
    let step = (weight / 100.0 - 1.0).clamp(0.0, 8.0);
    let low = APP_WEIGHTS[step.floor() as usize];
    low + (APP_WEIGHTS[step.ceil() as usize] - low) * step.fract()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font(size: f64, axes: &[(&str, f64, Origin)]) -> TextFont {
        let axis = |&(tag, value, origin): &(&str, f64, Origin)| FontVariationAxis {
            tag: tag.to_owned(),
            value,
            origin,
        };
        TextFont {
            size,
            weight: 400.0,
            variation_axes: axes.iter().map(axis).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn only_an_axis_the_font_would_not_have_itself_needs_its_file() {
        let needs = |size, tag, value, origin, web| {
            varied(&font(size, &[(tag, value, origin)]), web).is_some()
        };
        assert!(needs(34.0, "opsz", 17.0, Origin::OpticalSizing, false));
        assert!(!needs(34.0, "opsz", 28.0, Origin::OpticalSizing, false));
        assert!(!needs(12.0, "opsz", 17.0, Origin::OpticalSizing, false));
        // With `zoom: 2` a browser gives 17 for a text of 34.
        assert!(!needs(34.0, "opsz", 17.0, Origin::OpticalSizing, true));
        assert!(needs(34.0, "opsz", 17.0, Origin::Explicit, true));
        assert!(needs(17.0, "wght", 700.0, Origin::Explicit, true));
        assert!(!needs(17.0, "wght", 400.0, Origin::Explicit, true));
        assert!(!needs(17.0, "SOFT", 100.0, Origin::Explicit, true));
        assert!(varied(&font(34.0, &[]), false).is_none());
    }

    /// The widths are those of `flutter test` 3.50, which draws the font without its spacing.
    #[test]
    #[cfg(target_os = "macos")]
    fn a_text_without_tracking_is_drawn_from_the_file_without_its_spacing() {
        use crate::font_files::prepare;
        use crate::page_fonts::{Request, hidden, resolve};
        let width = |size: f64, without_tracking: bool| {
            let mut font = font(size, &[("opsz", 17.0, Origin::OpticalSizing)]);
            font.glyphs = Some(dui_layout::GlyphShape {
                without_tracking,
                ..Default::default()
            });
            let page = hidden::page(NAME).expect("the system font");
            let face = &page.families[0].faces[0];
            let file = face.file.as_ref().expect("its file");
            let changes = resolve::changes(face, file, &Request::of(&font), Default::default());
            let written = prepare(&file.bytes, &changes).expect("a face").bytes;
            let read = ttf_parser::Face::parse(&written, 0).expect("the face");
            let advance = |ch| read.glyph_hor_advance(read.glyph_index(ch).expect("a glyph"));
            let units: u16 = "FiJan10".chars().filter_map(advance).sum();
            f64::from(units) / f64::from(read.units_per_em()) * size
        };
        // 0.43px less after each letter at 17px, 0.38px more at 34px, nothing at 12px.
        for (size, spacing) in [(12.0, 0.0), (17.0, -0.4316), (34.0, 0.3818)] {
            let added = (width(size, false) - width(size, true)) / 7.0;
            assert!((added - spacing).abs() < 0.001, "{size}: {added}");
        }
        assert!(Request::of_system_font(&font(17.0, &[]), false).is_none());
        let mut plain = font(17.0, &[]);
        plain.glyphs = Some(dui_layout::GlyphShape {
            without_tracking: true,
            ..Default::default()
        });
        assert!(Request::of_system_font(&plain, false).is_some());
    }

    #[test]
    fn an_app_weight_is_the_axis_of_core_text() {
        assert_eq!(
            [400.0, 600.0, 900.0].map(app_weight),
            [400.0, 590.0, 1000.0]
        );
        assert_eq!(app_weight(550.0), 550.0);
        assert_eq!(app_weight(1.0), 30.925);
    }
}
