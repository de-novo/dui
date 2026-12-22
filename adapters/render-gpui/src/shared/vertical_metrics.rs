//! How far a character standing upright in a vertical line advances, as Chrome on macOS
//! measures it: by the face's vertical advance (OpenType `vmtx`) when the face has one, and
//! otherwise by the height of the face, its ascent and descent each rounded.
//!
//! GPUI gives no vertical metrics, so they are read from the installed face. A face the font
//! system picked on its own for a missing glyph is not named by the style; its advance stays
//! unknown.

use super::{font_families::font_supports_char, text_font, text_runs::styled_runs};
use dui_layout::TextStyle;
use gpui::{Font, WindowTextSystem};
use std::{cell::RefCell, collections::BTreeMap};

/// The vertical advance of `ch` at the style's font size, when the face that draws it is known.
pub(super) fn upright_advance(
    system: &WindowTextSystem,
    ch: char,
    style: &TextStyle,
    web: bool,
) -> Option<f64> {
    let runs = styled_runs(system, &ch.to_string(), style, web);
    let font = &runs.first()?.font;
    // The family of the run draws the character only when it has a glyph for it; GPUI's
    // font ids do not tell, since a face loaded again with other features takes its name.
    let italic = font.style != gpui::FontStyle::Normal;
    font_supports_char(system, &font.family, f64::from(font.weight.0), italic, ch)
        .then(|| advance(font, ch, style.font.size.max(0.0)))?
}

/// A vertical advance as parts of the font size: the glyph's own, or the ascent and descent
/// of its face, which are rounded at the size.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Advance {
    Own(f64),
    Line(f64, f64),
}

/// The vertical advance of `ch` in an installed face, in CSS pixels. `None` when the face
/// has no such glyph or its file is not known.
fn advance(font: &Font, ch: char, size: f64) -> Option<f64> {
    thread_local! {
        static KNOWN: RefCell<BTreeMap<(String, char), Option<Advance>>> =
            const { RefCell::new(BTreeMap::new()) };
    }
    let key = (text_font::face_key(font), ch);
    let known = KNOWN.with(|known| known.borrow().get(&key).copied());
    let advance = known.unwrap_or_else(|| {
        let read = text_font::with_face_data(font, |data, index| read(data, index, ch));
        KNOWN.with(|known| known.borrow_mut().insert(key, read));
        read
    })?;
    Some(match advance {
        Advance::Own(part) => part * size,
        Advance::Line(up, down) => (up * size).round() + (down * size).round(),
    })
}

fn read(data: &[u8], index: u32, ch: char) -> Option<Advance> {
    let face = ttf_parser::Face::parse(data, index).ok()?;
    let glyph = face.glyph_index(ch)?;
    let em = f64::from(face.units_per_em());
    Some(match face.glyph_ver_advance(glyph) {
        Some(own) => Advance::Own(f64::from(own) / em),
        None => {
            let line = face.tables().hhea;
            Advance::Line(
                f64::from(line.ascender) / em,
                -f64::from(line.descender) / em,
            )
        }
    })
}

// The faces are those of macOS.
#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::shared::font_families::exact_gpui_font;

    /// What Chrome gives for `font-size-adjust: ic-height from-font` at 40px.
    #[test]
    fn an_ideograph_is_as_high_as_the_font_says() {
        for (family, height) in [
            ("Arial", None),
            ("Hiragino Sans", Some(1.0)),
            ("Apple SD Gothic Neo", Some(1.2)),
            ("Arial Unicode MS", Some(1.35)),
        ] {
            let found = advance(&exact_gpui_font(family, 400.0, false), '水', 40.0);
            match (found, height) {
                (Some(found), Some(height)) => {
                    assert!((found - 40.0 * height).abs() < 0.05, "{family} {found}")
                }
                (found, height) => assert_eq!(found.is_some(), height.is_some(), "{family}"),
            }
        }
    }
}
