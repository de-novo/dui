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
pub(super) const NAME: &str = ".SystemUIFont";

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
                optical(axis.value) != optical(font.size)
            }
            (Origin::Explicit, "wght") => axis.value != font.weight,
            (Origin::Explicit, "wdth") => axis.value != 100.0,
            (Origin::Explicit, "GRAD") => axis.value != 400.0,
            // Matching a face is up to the weight and the style; other axes the font has not.
            (Origin::OpticalSizing | Origin::Explicit | Origin::FontMatching, _) => false,
        })
}

/// Whether a browser gives `font` another weight than Core Text does. A browser sets the axis
/// to the CSS weight, and Core Text to one of [`APP_WEIGHTS`]. Between the masters of the font
/// a letter may also be a part of a unit wide: Core Text keeps half a unit, and a browser
/// rounds each letter to a whole one. So only the regular weight is the same in both.
pub(crate) fn browser_weight(font: &TextFont, web: bool) -> bool {
    web && font.weight != 400.0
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

    /// The widths of `Angular Select` by weight and size in Chrome 161 on macOS 26.5.
    #[cfg(target_os = "macos")]
    const CHROME_WIDTHS: [(f64, f64, f64); 9] = [
        (300.0, 16.0, 104.65625),
        (500.0, 14.0, 96.625),
        (500.0, 16.0, 108.453125),
        (500.0, 20.0, 131.0625),
        (600.0, 16.0, 111.125),
        (600.0, 20.0, 134.546875),
        (700.0, 14.0, 101.328125),
        (700.0, 16.0, 113.828125),
        (800.0, 40.0, 279.890625),
    ];

    #[test]
    #[cfg(target_os = "macos")]
    fn a_browser_weight_is_as_wide_as_in_chrome() {
        use crate::font_files::prepare;
        use crate::page_fonts::{Request, hidden, resolve};
        for (weight, size, chrome) in CHROME_WIDTHS {
            let mut font = font(size, &[]);
            font.weight = weight;
            let request = Request::of_system_font(&font, true).expect("a face of its own");
            let page = hidden::page(NAME).expect("the system font");
            let face = &page.families[0].faces[0];
            let file = face.file.as_ref().expect("its file");
            let changes = resolve::changes(face, file, &request, Default::default());
            let written = prepare(&file.bytes, &changes).expect("a face").bytes;
            let face = harfrust::FontRef::new(&written).expect("the face");
            let data = harfrust::ShaperData::new(&face);
            let shaper = data.shaper(&face).build();
            let mut buffer = harfrust::UnicodeBuffer::new();
            buffer.push_str("Angular Select");
            buffer.guess_segment_properties();
            let glyphs = shaper.shape(buffer, &[]);
            let units: i32 = glyphs.glyph_positions().iter().map(|at| at.x_advance).sum();
            let width = f64::from(units) / f64::from(shaper.units_per_em()) * size;
            // Chrome shapes with finer units than those of the font.
            let apart = (width * 64.0).ceil() / 64.0 - chrome;
            assert!(apart.abs() <= 1.0 / 64.0, "{weight} {size}: {apart}");
        }
        assert!(Request::of_system_font(&font(16.0, &[]), true).is_none());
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
