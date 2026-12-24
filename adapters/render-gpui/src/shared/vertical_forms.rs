//! The forms a font has for upright characters of a vertical line, read from its own tables:
//! the vertical glyph of a character (OpenType `vert`), and that glyph at half its length
//! (`vhal`), which is how full-width punctuation stands beside other punctuation.
//!
//! The font system sets horizontal lines, in which CoreText ignores both features, so the
//! painter takes them from the font itself.

use super::text_font;
use dui_layout::TextStyle;
use gpui::{LineLayout, TextRun};
use std::{cell::RefCell, collections::BTreeMap};
use ttf_parser::{
    Face, GlyphId, Tag,
    gpos::{PositioningSubtable, SingleAdjustment},
    gsub::{SingleSubstitution, SubstitutionSubtable},
    opentype_layout::LayoutTable,
};

/// The feature the layout gives upright characters.
const VERTICAL: &str = "vert";

/// The lookups of every record of a feature in a table, in the order of the font.
fn lookups<'a>(
    table: &LayoutTable<'a>,
    feature: &[u8; 4],
) -> Vec<ttf_parser::opentype_layout::Lookup<'a>> {
    let mut indices: Vec<u16> = table
        .features
        .into_iter()
        .filter(|record| record.tag == Tag::from_bytes(feature))
        .flat_map(|record| record.lookup_indices)
        .collect();
    indices.sort_unstable();
    indices.dedup();
    indices
        .into_iter()
        .filter_map(|index| table.lookups.get(index))
        .collect()
}

/// The vertical glyph a face has for `glyph`.
pub(super) fn vertical_glyph(face: &Face<'_>, glyph: GlyphId) -> Option<GlyphId> {
    let table = face.tables().gsub?;
    lookups(&table, b"vert").iter().find_map(|lookup| {
        lookup
            .subtables
            .into_iter::<SubstitutionSubtable<'_>>()
            .find_map(|part| match part {
                SubstitutionSubtable::Single(SingleSubstitution::Format1 { coverage, delta }) => {
                    coverage.get(glyph)?;
                    // The specification adds the delta modulo 65536.
                    Some(GlyphId(glyph.0.wrapping_add_signed(delta)))
                }
                SubstitutionSubtable::Single(SingleSubstitution::Format2 {
                    coverage,
                    substitutes,
                }) => substitutes.get(coverage.get(glyph)?),
                SubstitutionSubtable::Multiple(_)
                | SubstitutionSubtable::Alternate(_)
                | SubstitutionSubtable::Ligature(_)
                | SubstitutionSubtable::Context(_)
                | SubstitutionSubtable::ChainContext(_)
                | SubstitutionSubtable::ReverseChainSingle(_) => None,
            })
    })
}

/// How a vertical glyph changes to stand in half its cell, as parts of the font size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Half {
    /// How far the glyph moves up.
    pub up: f64,
    /// What its advance gains, which is negative.
    pub advance: f64,
}

/// The half-length form of the vertical glyph `glyph`.
pub(super) fn half(face: &Face<'_>, glyph: GlyphId) -> Option<Half> {
    let table = face.tables().gpos?;
    let value = lookups(&table, b"vhal").iter().find_map(|lookup| {
        lookup
            .subtables
            .into_iter::<PositioningSubtable<'_>>()
            .find_map(|part| match part {
                PositioningSubtable::Single(SingleAdjustment::Format1 { coverage, value }) => {
                    coverage.get(glyph).map(|_| value)
                }
                PositioningSubtable::Single(SingleAdjustment::Format2 { coverage, values }) => {
                    values.get(coverage.get(glyph)?)
                }
                PositioningSubtable::Pair(_)
                | PositioningSubtable::Cursive(_)
                | PositioningSubtable::MarkToBase(_)
                | PositioningSubtable::MarkToLigature(_)
                | PositioningSubtable::MarkToMark(_)
                | PositioningSubtable::Context(_)
                | PositioningSubtable::ChainContext(_) => None,
            })
    })?;
    let em = f64::from(face.units_per_em());
    Some(Half {
        up: f64::from(value.y_placement) / em,
        advance: f64::from(value.y_advance) / em,
    })
}

/// Draws the glyphs of a line in the vertical forms their fonts have, when the style asks.
pub(super) fn apply(
    line: &mut std::sync::Arc<LineLayout>,
    (text, runs): (&str, &[TextRun]),
    style: &TextStyle,
) {
    let asked =
        |part: &dui_core::source_model::FontFeatureSetting| part.tag == VERTICAL && part.value != 0;
    if !style.font.features.iter().any(asked) {
        return;
    }
    let mut shaped_runs = line.runs.clone();
    for shaped in &mut shaped_runs {
        let mut glyphs = std::mem::take(&mut shaped.glyphs).into_vec();
        for glyph in &mut glyphs {
            let form = font_at(runs, glyph.index)
                .zip(text.get(glyph.index..).and_then(|text| text.chars().next()))
                .and_then(|(font, ch)| known_form(font, ch));
            // A glyph of a font the system chose on its own is not that of the character here.
            if let Some((_, vertical)) = form.filter(|(plain, _)| *plain == glyph.id.0) {
                glyph.id = gpui::GlyphId(vertical);
            }
        }
        shaped.glyphs = gpui::ShapedGlyphs::from_vec(glyphs);
    }
    *line = std::sync::Arc::new(LineLayout {
        width: line.width,
        runs: shaped_runs,
        font_size: line.font_size,
        ascent: line.ascent,
        descent: line.descent,
        len: line.len,
    });
}

/// The font of the character that starts at the byte `at`.
fn font_at(runs: &[TextRun], at: usize) -> Option<&gpui::Font> {
    let mut end = 0;
    runs.iter()
        .find(|run| {
            end += run.len;
            at < end
        })
        .map(|run| &run.font)
}

/// The glyph of `ch` and its vertical form in an installed face, read once.
fn known_form(font: &gpui::Font, ch: char) -> Option<(u32, u32)> {
    type Known = BTreeMap<(String, char), Option<(u32, u32)>>;
    thread_local! {
        static KNOWN: RefCell<Known> =
            const { RefCell::new(BTreeMap::new()) };
    }
    let key = (text_font::face_key(font), ch);
    if let Some(form) = KNOWN.with(|known| known.borrow().get(&key).copied()) {
        return form;
    }
    let form = text_font::with_face_data(font, |data, index| {
        let face = Face::parse(data, index).ok()?;
        let glyph = face.glyph_index(ch)?;
        vertical_glyph(&face, glyph).map(|form| (u32::from(glyph.0), u32::from(form.0)))
    });
    KNOWN.with(|known| known.borrow_mut().insert(key, form));
    form
}

// The faces are those of macOS.
#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::shared::font_families::exact_gpui_font;

    fn forms(family: &str, ch: char) -> Option<(bool, Option<Half>)> {
        text_font::with_face_data(&exact_gpui_font(family, 400.0, false), |data, index| {
            let face = Face::parse(data, index).ok()?;
            let glyph = face.glyph_index(ch)?;
            let form = vertical_glyph(&face, glyph);
            Some((form.is_some(), half(&face, form.unwrap_or(glyph))))
        })
    }

    #[test]
    fn brackets_and_commas_have_vertical_forms_of_half_length() {
        let half = |up| Some(Half { up, advance: -0.5 });
        assert_eq!(forms("Hiragino Sans", '「'), Some((true, half(0.5))));
        assert_eq!(forms("Hiragino Sans", '、'), Some((true, half(0.0))));
        assert_eq!(forms("Hiragino Sans", '国'), Some((false, None)));
        // This font has no vertical form of the long vowel mark.
        assert_eq!(forms("Hiragino Sans", 'ー'), Some((true, None)));
        assert_eq!(forms("Apple SD Gothic Neo", 'ー'), Some((false, None)));
    }
}
