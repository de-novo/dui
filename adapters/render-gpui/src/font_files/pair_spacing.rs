//! The spacing of pairs of glyphs at one instance of a variable font. The `GPOS` table has it
//! for the default instance, and names a row of variations for each number that changes
//! (OpenType `GPOS` §"ValueRecord", "VariationIndex table"). A face written at one instance has
//! no axes, so its numbers have to be those of the instance.
//!
//! Single and pair adjustments (lookup types 1 and 2) are rewritten, which is what kerning is
//! made of. The places of marks stay those of the default instance.

use super::sfnt::{i16_at, set_i16, set_u16, u16_at, u32_at};
use ttf_parser::Face;

const SINGLE: u16 = 1;
const PAIR: u16 = 2;
const EXTENSION: u16 = 9;
/// The format of a device table that names a row of variations.
const VARIATION_INDEX: u16 = 0x8000;

/// Set the numbers of `gpos`, the table of `face`, to those of the axes `face` is set to. A
/// part that is cut short stays as it is.
pub(super) fn apply(face: &Face<'_>, gpos: &mut [u8]) {
    let _ = lookups(face, gpos);
}

fn lookups(face: &Face<'_>, gpos: &mut [u8]) -> Option<()> {
    let list = usize::from(u16_at(gpos, 8)?);
    for index in 0..usize::from(u16_at(gpos, list)?) {
        let lookup = list + usize::from(u16_at(gpos, list + 2 + 2 * index)?);
        let kind = u16_at(gpos, lookup)?;
        for index in 0..usize::from(u16_at(gpos, lookup + 4)?) {
            let table = lookup + usize::from(u16_at(gpos, lookup + 6 + 2 * index)?);
            let (kind, table) = if kind == EXTENSION {
                let far = u32_at(gpos, table + 4)? as usize;
                (u16_at(gpos, table + 2)?, table + far)
            } else {
                (kind, table)
            };
            match kind {
                SINGLE => single(face, gpos, table)?,
                PAIR => pair(face, gpos, table)?,
                _ => {}
            }
        }
    }
    Some(())
}

fn single(face: &Face<'_>, gpos: &mut [u8], table: usize) -> Option<()> {
    let format = u16_at(gpos, table + 4)?;
    let (count, first) = match u16_at(gpos, table)? {
        1 => (1, table + 6),
        2 => (usize::from(u16_at(gpos, table + 6)?), table + 8),
        _ => return Some(()),
    };
    for index in 0..count {
        value(face, gpos, table, first + index * length(format), format)?;
    }
    Some(())
}

fn pair(face: &Face<'_>, gpos: &mut [u8], table: usize) -> Option<()> {
    let formats = [u16_at(gpos, table + 4)?, u16_at(gpos, table + 6)?];
    let both = length(formats[0]) + length(formats[1]);
    match u16_at(gpos, table)? {
        // A set of pairs for each first glyph: the second glyph, then both values.
        1 => {
            for index in 0..usize::from(u16_at(gpos, table + 8)?) {
                let set = table + usize::from(u16_at(gpos, table + 10 + 2 * index)?);
                for pair in 0..usize::from(u16_at(gpos, set)?) {
                    let at = set + 2 + pair * (2 + both) + 2;
                    values(face, gpos, set, at, formats)?;
                }
            }
        }
        // Both values for each class of first glyphs with each class of second ones.
        2 => {
            let classes = usize::from(u16_at(gpos, table + 12)?);
            for pair in 0..classes * usize::from(u16_at(gpos, table + 14)?) {
                values(face, gpos, table, table + 16 + pair * both, formats)?;
            }
        }
        _ => {}
    }
    Some(())
}

fn values(
    face: &Face<'_>,
    gpos: &mut [u8],
    parent: usize,
    at: usize,
    formats: [u16; 2],
) -> Option<()> {
    value(face, gpos, parent, at, formats[0])?;
    value(face, gpos, parent, at + length(formats[0]), formats[1])
}

/// The bytes of a value record: two for each bit of its format.
fn length(format: u16) -> usize {
    2 * format.count_ones() as usize
}

/// Add to each of the four numbers of a record what its device offset, counted from `parent`,
/// says. The offset is then gone, so that sets which tables share are changed once.
fn value(face: &Face<'_>, gpos: &mut [u8], parent: usize, at: usize, format: u16) -> Option<()> {
    let field = |bit: u16| at + length(format & (bit - 1));
    for number in 0..4 {
        let (bit, device) = (1u16 << number, 1u16 << (number + 4));
        if format & bit == 0 || format & device == 0 {
            continue;
        }
        let offset = usize::from(u16_at(gpos, field(device))?);
        if offset == 0 || u16_at(gpos, parent + offset + 4)? != VARIATION_INDEX {
            continue;
        }
        let row = (
            u16_at(gpos, parent + offset)?,
            u16_at(gpos, parent + offset + 2)?,
        );
        let changed = face.tables().gdef.and_then(|gdef| {
            gdef.glyph_variation_delta(row.0, row.1, face.variation_coordinates())
        });
        let sum = f32::from(i16_at(gpos, field(bit))?) + changed.unwrap_or(0.0);
        set_i16(gpos, field(bit), sum.round() as i16)?;
        set_u16(gpos, field(device), 0)?;
    }
    Some(())
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::font_files::{Origin, decode, sfnt::Tables};
    use ttf_parser::{
        Tag,
        gpos::{Device, PairAdjustment, PositioningSubtable, ValueRecord},
    };

    /// What a pair of characters adds to the first advance, by the first table that has it.
    fn between(face: &Face<'_>, pair: [char; 2]) -> f32 {
        let [first, second] = pair.map(|ch| face.glyph_index(ch).expect("a glyph"));
        let of = |record: ValueRecord<'_>| {
            let varied = match record.x_advance_device {
                Some(Device::Variation(row)) => face.tables().gdef.and_then(|gdef| {
                    let set = face.variation_coordinates();
                    gdef.glyph_variation_delta(row.outer_index, row.inner_index, set)
                }),
                Some(Device::Hinting(_)) | None => None,
            };
            f32::from(record.x_advance) + varied.unwrap_or(0.0)
        };
        let lookups = face.tables().gpos.expect("GPOS").lookups;
        let mut tables = lookups
            .into_iter()
            .flat_map(|lookup| lookup.subtables.into_iter::<PositioningSubtable<'_>>());
        let found = tables.find_map(|table| match table {
            PositioningSubtable::Pair(PairAdjustment::Format1 { coverage, sets }) => {
                sets.get(coverage.get(first)?)?.get(second)
            }
            PositioningSubtable::Pair(PairAdjustment::Format2 {
                coverage,
                classes,
                matrix,
            }) => {
                coverage.get(first)?;
                matrix.get((classes.0.get(first), classes.1.get(second)))
            }
            _ => None,
        });
        found.map_or(0.0, |(record, _)| of(record))
    }

    /// The letters have to be there too: `J` of the system font has more than 32 variations.
    #[test]
    fn a_written_letter_has_the_outline_of_the_axes() {
        let file = crate::installed_fonts::face_named(".SFNS-Regular").expect("the system font");
        let file = decode(&file, Origin::Installed).expect("a font");
        let changes = crate::font_files::FaceChanges {
            axes: vec![(*b"opsz", 17.0)],
            ..Default::default()
        };
        let written = crate::font_files::prepare(&file, &changes).expect("a face");
        let written = Face::parse(&written.bytes, 0).expect("a face");
        let mut varied = Face::parse(&file, 0).expect("a face");
        varied
            .set_variation(Tag::from_bytes(b"opsz"), 17.0)
            .expect("the axis");
        for ch in ['J', 'a', '0'] {
            let glyph = varied.glyph_index(ch).expect("a glyph");
            let [own, wanted] = [&written, &varied].map(|face| {
                let ink = face.glyph_bounding_box(glyph).expect("ink");
                [ink.x_min, ink.y_min, ink.x_max, ink.y_max]
            });
            for (own, wanted) in own.into_iter().zip(wanted) {
                assert!((own - wanted).abs() <= 1, "{ch}: {own}, not {wanted}");
            }
        }
    }

    #[test]
    fn a_written_pair_is_as_far_apart_as_in_the_variable_font() {
        let file = crate::installed_fonts::face_named(".SFNS-Regular").expect("the system font");
        let file = decode(&file, Origin::Installed).expect("a font");
        let mut varied = Face::parse(&file, 0).expect("a face");
        let pairs = [['A', 'V'], ['T', 'o'], ['W', 'a'], ['T', 'y'], ['1', '1']];
        let first = pairs.map(|pair| between(&varied, pair));
        varied
            .set_variation(Tag::from_bytes(b"opsz"), 17.0)
            .expect("the axis");
        let wanted = pairs.map(|pair| between(&varied, pair));
        assert_ne!(first, wanted, "the pairs change with the size");

        let mut tables = Tables::read(&file, 0).expect("tables");
        apply(&varied, tables.get_mut(b"GPOS").expect("GPOS"));
        tables.tables.remove(b"fvar");
        let bytes = tables.write();
        let written = Face::parse(&bytes, 0).expect("a face");
        assert_eq!(
            pairs.map(|pair| between(&written, pair)),
            wanted.map(f32::round)
        );
    }
}
