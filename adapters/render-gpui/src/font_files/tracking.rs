//! The spacing of Apple's fonts at one size. Their `trak` table widens small text and narrows
//! large text (Apple TrueType Reference Manual, "The 'trak' table"). Core Text adds it to the
//! advance of each glyph of an installed font, but not to those of a face that dui wrote: on
//! macOS 26.5 a text of 24 glyphs at 17px was 10.8px wider in the written system font.

use super::sfnt::{Tables, i16_at, set_u16, u16_at, u32_at};

/// The spacing a face takes from its table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tracking {
    pub size: f64,
    /// Whether the rest of a unit counts, as in Chrome. Core Text adds whole units and drops
    /// it: so at each of 229 sizes from 6 to 120 on macOS 26.5.
    pub parts: bool,
}

/// Add the spacing at a size to the advances and remove the table. A font without it, or with
/// one that is cut short, keeps its advances.
pub(super) fn apply(tables: &mut Tables, tracking: Tracking) {
    let Some(units) = tables
        .get(b"trak")
        .and_then(|trak| units(trak, tracking.size))
    else {
        return;
    };
    let units = if tracking.parts { units } else { units.trunc() };
    let long = (tables.get(b"hhea")).and_then(|hhea| u16_at(hhea, 34));
    if let (Some(long), Some(hmtx)) = (long, tables.get_mut(b"hmtx")) {
        for at in (0..usize::from(long)).map(|glyph| glyph * 4) {
            // A glyph without an advance is a mark on the one before it.
            if let Some(advance) = u16_at(hmtx, at).filter(|advance| *advance > 0) {
                let spaced = (f64::from(advance) + units).round();
                set_u16(hmtx, at, spaced.clamp(0.0, f64::from(u16::MAX)) as u16);
            }
        }
    }
    tables.tables.remove(b"trak");
}

/// The font units that the normal track of the horizontal table adds at `size`, between the
/// sizes the table has; outside of them it stays as at the nearest.
fn units(trak: &[u8], size: f64) -> Option<f64> {
    let fixed = |at| u32_at(trak, at).map(|value| f64::from(value as i32) / 65536.0);
    let data = usize::from(u16_at(trak, 6)?);
    let (tracks, count) = (u16_at(trak, data)?, usize::from(u16_at(trak, data + 2)?));
    let sizes = u32_at(trak, data + 4)? as usize;
    let normal = (0..usize::from(tracks))
        .map(|track| data + 8 + 8 * track)
        .find(|entry| fixed(*entry) == Some(0.0))?;
    let values = usize::from(u16_at(trak, normal + 6)?);
    let point = |index: usize| {
        Some((
            fixed(sizes + 4 * index)?,
            f64::from(i16_at(trak, values + 2 * index)?),
        ))
    };
    let mut before = point(0)?;
    for index in 0..count {
        let next = point(index)?;
        if size <= next.0 {
            let wide = next.0 - before.0;
            let part = if wide > 0.0 {
                (size - before.0) / wide
            } else {
                1.0
            };
            return Some(before.1 + (next.1 - before.1) * part.max(0.0));
        }
        before = next;
    }
    Some(before.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table with one track: 82 at 6, -52 at 17 and 26 at 32.
    fn table() -> Vec<u8> {
        let mut trak = Vec::new();
        let mut words = |all: &[u16]| all.iter().for_each(|word| trak.extend(word.to_be_bytes()));
        words(&[1, 0, 0, 12, 0, 0]);
        words(&[1, 3, 0, 28]);
        words(&[0, 0, 285, 40]);
        words(&[6, 0, 17, 0, 32, 0]);
        words(&[82, (-52i16) as u16, 26]);
        trak
    }

    #[test]
    fn a_size_has_the_spacing_between_its_neighbors() {
        let at = |size| units(&table(), size).expect("units");
        assert_eq!(
            [3.0, 6.0, 17.0, 24.5, 32.0, 90.0].map(at),
            [82.0, 82.0, -52.0, -13.0, 26.0, 26.0]
        );
        assert!((at(20.0) + 36.4).abs() < 1e-9 && (at(28.0) - 5.2).abs() < 1e-9);
        assert_eq!(units(&table()[..30], 17.0), None);
    }

    /// The advances of a letter of 1024 and of a mark at `size`.
    fn spaced(size: f64, parts: bool) -> (Option<u16>, Option<u16>) {
        let mut tables = Tables::default();
        let mut hhea = vec![0; 36];
        set_u16(&mut hhea, 34, 2);
        tables.tables.insert(*b"hhea", hhea);
        tables.tables.insert(*b"hmtx", vec![4, 0, 0, 0, 0, 0, 0, 0]);
        tables.tables.insert(*b"trak", table());
        apply(&mut tables, Tracking { size, parts });
        assert!(tables.get(b"trak").is_none());
        let hmtx = tables.get(b"hmtx").expect("advances");
        (u16_at(hmtx, 0), u16_at(hmtx, 4))
    }

    #[test]
    fn the_spacing_goes_to_every_glyph_that_has_an_advance() {
        assert_eq!(spaced(17.0, false), (Some(1024 - 52), Some(0)));
    }

    #[test]
    fn a_browser_keeps_the_rest_of_a_unit() {
        // -41.6 at 19.
        assert_eq!(spaced(19.0, false), (Some(1024 - 41), Some(0)));
        assert_eq!(spaced(19.0, true), (Some(1024 - 42), Some(0)));
    }
}
