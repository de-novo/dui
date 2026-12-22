//! The colour palette a colour font draws with (CSS Fonts 4 §9, `font-palette` and
//! `@font-palette-values`). Every text system draws a COLR glyph with the first palette of the
//! font's `CPAL` table, so the chosen palette, with its overridden entries, is written as the
//! only palette of the face.

use super::sfnt::{Tables, u16_at, u32_at};

/// Which palette of the font a face draws with.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Palette {
    pub base: BasePalette,
    /// Entries replaced by `override-colors`: index and RGBA.
    pub overrides: Vec<(u16, [u8; 4])>,
}

/// `base-palette` and the `font-palette` keywords.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum BasePalette {
    /// `normal`: the font's first palette.
    #[default]
    Normal,
    /// The first palette the font marks as usable on a light background.
    Light,
    /// The first palette the font marks as usable on a dark background.
    Dark,
    Index(u16),
}

impl Palette {
    pub fn is_normal(&self) -> bool {
        *self == Self::default()
    }
}

/// Rewrite `CPAL` so that its only palette is `palette`. A font without colour palettes is left
/// as it is: the choice changes nothing in a browser either.
pub(crate) fn apply(tables: &mut Tables, palette: &Palette) -> Result<(), String> {
    if palette.is_normal() {
        return Ok(());
    }
    let Some(cpal) = tables.get(b"CPAL") else {
        return Ok(());
    };
    let short = || "the CPAL table is cut short".to_owned();
    let entries = u16_at(cpal, 2).ok_or_else(short)?;
    let palettes = u16_at(cpal, 4).ok_or_else(short)?;
    let records = u32_at(cpal, 8).ok_or_else(short)? as usize;
    let chosen = chosen(cpal, palettes, palette.base).ok_or_else(short)?;
    let first = u16_at(cpal, 12 + 2 * usize::from(chosen)).ok_or_else(short)? as usize;
    let mut colours = Vec::with_capacity(4 * usize::from(entries));
    for entry in 0..usize::from(entries) {
        let at = records + 4 * (first + entry);
        let bgra = cpal.get(at..at + 4).ok_or_else(short)?;
        let replaced = palette
            .overrides
            .iter()
            .rev()
            .find(|(index, _)| usize::from(*index) == entry)
            .map(|(_, [r, g, b, a])| [*b, *g, *r, *a]);
        colours.extend_from_slice(&replaced.unwrap_or([bgra[0], bgra[1], bgra[2], bgra[3]]));
    }
    // CPAL version 0, one palette whose entries start at the first colour record.
    let mut table = Vec::with_capacity(14 + colours.len());
    for value in [0u16, entries, 1, entries] {
        table.extend_from_slice(&value.to_be_bytes());
    }
    table.extend_from_slice(&14u32.to_be_bytes());
    table.extend_from_slice(&0u16.to_be_bytes());
    table.extend_from_slice(&colours);
    tables.tables.insert(*b"CPAL", table);
    Ok(())
}

/// The index of the palette `base` names. An index the font does not have means the first
/// palette (CSS Fonts 4 §9.1.2).
fn chosen(cpal: &[u8], palettes: u16, base: BasePalette) -> Option<u16> {
    let flagged = |flag: u32| -> Option<u16> {
        if u16_at(cpal, 0)? < 1 {
            return Some(0);
        }
        let types = u32_at(cpal, 12 + 2 * usize::from(palettes))? as usize;
        if types == 0 {
            return Some(0);
        }
        Some(
            (0..palettes)
                .find(|index| {
                    u32_at(cpal, types + 4 * usize::from(*index))
                        .is_some_and(|value| value & flag != 0)
                })
                .unwrap_or(0),
        )
    };
    match base {
        BasePalette::Normal => Some(0),
        BasePalette::Index(index) => Some(if index < palettes { index } else { 0 }),
        BasePalette::Light => flagged(1),
        BasePalette::Dark => flagged(2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font_files::tests::fixture;

    fn first_colour(tables: &Tables) -> [u8; 4] {
        let cpal = tables.get(b"CPAL").expect("cpal");
        let records = u32_at(cpal, 8).expect("records") as usize;
        let first = u16_at(cpal, 12).expect("first") as usize;
        let at = records + 4 * first;
        [cpal[at + 2], cpal[at + 1], cpal[at], cpal[at + 3]]
    }

    #[test]
    fn the_chosen_palette_becomes_the_first() {
        let file = fixture("DuiTestColor-COLRv0.ttf");
        let mut tables = Tables::read(&file, 0).expect("tables");
        // The second palette starts with a green (0.10, 0.55, 0.20).
        let second = Palette {
            base: BasePalette::Index(1),
            overrides: Vec::new(),
        };
        apply(&mut tables, &second).expect("palette");
        assert_eq!(first_colour(&tables), [26, 140, 51, 255]);
        let mut tables = Tables::read(&file, 0).expect("tables");
        let overridden = Palette {
            base: BasePalette::Index(7),
            overrides: vec![(0, [1, 2, 3, 255])],
        };
        apply(&mut tables, &overridden).expect("palette");
        assert_eq!(first_colour(&tables), [1, 2, 3, 255]);
    }
}
