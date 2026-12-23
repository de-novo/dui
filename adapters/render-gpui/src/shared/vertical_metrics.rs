//! How far a character standing upright in a vertical line advances, as Chrome on macOS
//! measures it: by the face's vertical advance (OpenType `vmtx`) when the face has one, and
//! otherwise by the height of the face, its ascent and descent each rounded. It is measured in
//! the vertical form the face has, which punctuation set at half its width (`halt`) takes at
//! half its length.
//!
//! GPUI gives no vertical metrics, so they are read from the installed face. A face the font
//! system picked on its own for a missing glyph is not named by the style; its advance stays
//! unknown.

use super::{
    font_families::font_supports_char,
    text_font,
    text_runs::styled_runs,
    vertical_forms::{self, Half},
};
use dui_layout::{TextStyle, UprightForm};
use gpui::{Font, WindowTextSystem};
use std::{cell::RefCell, collections::BTreeMap};

/// The vertical advance of `ch` at the style's font size, when the face that draws it is known.
pub(super) fn upright_advance(
    system: &WindowTextSystem,
    ch: char,
    style: &TextStyle,
    web: bool,
) -> Option<f64> {
    let size = style.font.size.max(0.0);
    let glyph = upright(system, ch, style, web)?;
    let full = match glyph.down {
        Advance::Own(part) => part * size,
        Advance::Line(up, down) => (up * size).round() + (down * size).round(),
    };
    Some(full + glyph.half.map_or(0.0, |half| half.advance * size))
}

/// How `ch` stands in its cell, when the face that draws it is known.
pub(super) fn upright_form(
    system: &WindowTextSystem,
    ch: char,
    style: &TextStyle,
    web: bool,
) -> Option<UprightForm> {
    let size = style.font.size.max(0.0);
    let glyph = upright(system, ch, style, web)?;
    Some(UprightForm {
        across: glyph.across * size,
        rise: glyph.half.map_or(0.0, |half| half.up * size),
    })
}

/// What the face that draws `ch` says of it, with the half-length form when the style asks
/// for it.
fn upright(system: &WindowTextSystem, ch: char, style: &TextStyle, web: bool) -> Option<Glyph> {
    let halved = style
        .font
        .features
        .iter()
        .any(|part| part.tag == "halt" && part.value != 0);
    let runs = styled_runs(system, &ch.to_string(), style, web);
    let font = &runs.first()?.font;
    // The family of the run draws the character only when it has a glyph for it; GPUI's
    // font ids do not tell, since a face loaded again with other features takes its name.
    let italic = font.style != gpui::FontStyle::Normal;
    let glyph = font_supports_char(system, &font.family, f64::from(font.weight.0), italic, ch)
        .then(|| known(font, ch))??;
    Some(Glyph {
        half: glyph.half.filter(|_| halved),
        ..glyph
    })
}

/// The vertical form of a character, in parts of the font size.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Glyph {
    /// Its advance along the line.
    down: Advance,
    /// Its horizontal advance.
    across: f64,
    half: Option<Half>,
}

/// A vertical advance as parts of the font size: the glyph's own, or the ascent and descent
/// of its face, which are rounded at the size.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Advance {
    Own(f64),
    Line(f64, f64),
}

/// The vertical form of `ch` in an installed face, read once. `None` when the face has no
/// such glyph or its file is not known.
fn known(font: &Font, ch: char) -> Option<Glyph> {
    type Known = BTreeMap<(String, char), Option<Glyph>>;
    thread_local! {
        static KNOWN: RefCell<Known> =
            const { RefCell::new(BTreeMap::new()) };
    }
    let key = (text_font::face_key(font), ch);
    let known = KNOWN.with(|known| known.borrow().get(&key).copied());
    known.unwrap_or_else(|| {
        let read = text_font::with_face_data(font, |data, index| read(data, index, ch));
        KNOWN.with(|known| known.borrow_mut().insert(key, read));
        read
    })
}

fn read(data: &[u8], index: u32, ch: char) -> Option<Glyph> {
    let face = ttf_parser::Face::parse(data, index).ok()?;
    let glyph = face.glyph_index(ch)?;
    let glyph = vertical_forms::vertical_glyph(&face, glyph).unwrap_or(glyph);
    let em = f64::from(face.units_per_em());
    let down = match face.glyph_ver_advance(glyph) {
        Some(own) => Advance::Own(f64::from(own) / em),
        None => {
            let line = face.tables().hhea;
            Advance::Line(
                f64::from(line.ascender) / em,
                -f64::from(line.descender) / em,
            )
        }
    };
    Some(Glyph {
        down,
        across: f64::from(face.glyph_hor_advance(glyph)?) / em,
        half: vertical_forms::half(&face, glyph),
    })
}

// The faces are those of macOS.
#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::shared::font_families::exact_gpui_font;

    /// Chrome centres the vertical form by its own horizontal advance.
    #[test]
    fn a_vertical_form_has_a_width_of_its_own() {
        let across = |family: &str, ch| {
            let known = known(&exact_gpui_font(family, 400.0, false), ch);
            known.expect("glyph").across
        };
        assert_eq!(across("Hiragino Sans", '「'), 1.0);
        // The horizontal form is 0.33 wide.
        assert_eq!(across("Apple SD Gothic Neo", '「'), 0.865);
    }

    /// What Chrome gives for `font-size-adjust: ic-height from-font` at 40px.
    #[test]
    fn an_ideograph_is_as_high_as_the_font_says() {
        for (family, height) in [
            ("Arial", None),
            ("Hiragino Sans", Some(1.0)),
            ("Apple SD Gothic Neo", Some(1.2)),
            ("Arial Unicode MS", Some(1.35)),
        ] {
            let found = known(&exact_gpui_font(family, 400.0, false), '水');
            assert_eq!(found.and_then(|glyph| glyph.half), None, "{family}");
            match (found.map(|glyph| glyph.down), height) {
                (Some(Advance::Own(found)), Some(height)) => {
                    assert!((found - height).abs() < 0.002, "{family} {found}")
                }
                (Some(Advance::Line(up, down)), Some(height)) => {
                    let found = (up * 40.0).round() + (down * 40.0).round();
                    assert!((found - 40.0 * height).abs() < 0.05, "{family} {found}")
                }
                (found, height) => assert_eq!(found.is_some(), height.is_some(), "{family}"),
            }
        }
    }
}
