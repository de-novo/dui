//! The character map (`cmap`) of a prepared face. GPUI on macOS measures with the letter `m`
//! and refuses to load a face that has no glyph for it, which a face with a `unicode-range`
//! subset often lacks. Such a face gets `m` mapped to the glyph of its first character; Core
//! Text counts glyph 0 as no glyph. The page's text never reaches it there: which face draws a
//! character is decided from the original map before GPUI is asked.

use super::sfnt::Tables;
use ttf_parser::Face;

/// Map `m` to the glyph of the face's first character when `face` has no glyph for it.
pub(crate) fn apply(face: &[u8], tables: &mut Tables) -> Result<(), String> {
    let face = Face::parse(face, 0).map_err(|error| format!("the font does not parse: {error}"))?;
    if face.glyph_index('m').is_some() {
        return Ok(());
    }
    let mut mapped: Vec<(u32, u16)> = Vec::new();
    for subtable in face
        .tables()
        .cmap
        .into_iter()
        .flat_map(|cmap| cmap.subtables)
    {
        if !subtable.is_unicode() {
            continue;
        }
        subtable.codepoints(|code| {
            if let Some(glyph) = subtable.glyph_index(code) {
                mapped.push((code, glyph.0));
            }
        });
    }
    mapped.sort_unstable();
    mapped.dedup_by_key(|(code, _)| *code);
    let Some(&(_, first)) = mapped.iter().find(|(_, glyph)| *glyph != 0) else {
        return Err("the font maps no character to a glyph".to_owned());
    };
    let at = mapped.partition_point(|(code, _)| *code < u32::from('m'));
    mapped.insert(at, (u32::from('m'), first));
    tables.tables.insert(*b"cmap", table(&mapped));
    Ok(())
}

/// A `cmap` with one format 12 subtable for Unicode (platform 0 encoding 4, and platform 3
/// encoding 10) holding `mapped`, sorted by code point.
fn table(mapped: &[(u32, u16)]) -> Vec<u8> {
    let mut groups: Vec<(u32, u32, u32)> = Vec::new();
    for &(code, glyph) in mapped {
        let glyph = u32::from(glyph);
        match groups.last_mut() {
            Some((start, end, first)) if *end + 1 == code && *first + (code - *start) == glyph => {
                *end = code;
            }
            _ => groups.push((code, code, glyph)),
        }
    }
    let length = 16 + 12 * groups.len() as u32;
    let mut out = Vec::new();
    // Version 0, two encoding records, both pointing at the subtable after the header.
    for value in [0u16, 2, 0, 4] {
        out.extend_from_slice(&value.to_be_bytes());
    }
    out.extend_from_slice(&20u32.to_be_bytes());
    for value in [3u16, 10] {
        out.extend_from_slice(&value.to_be_bytes());
    }
    out.extend_from_slice(&20u32.to_be_bytes());
    for value in [12u16, 0] {
        out.extend_from_slice(&value.to_be_bytes());
    }
    for value in [length, 0, groups.len() as u32] {
        out.extend_from_slice(&value.to_be_bytes());
    }
    for (start, end, glyph) in groups {
        for value in [start, end, glyph] {
            out.extend_from_slice(&value.to_be_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font_files::tests::fixture;

    #[test]
    fn a_face_without_m_answers_m_with_a_glyph_of_its_own_and_keeps_the_rest() {
        let file = fixture("DuiTestDigits.ttf");
        let original = Face::parse(&file, 0).expect("face");
        let seven = original.glyph_index('7');
        // The digits face of the fixtures has an `m`; take it away first.
        let mut tables = Tables::read(&file, 0).expect("tables");
        let without_m: Vec<(u32, u16)> = ('0'..='9')
            .filter_map(|digit| Some((u32::from(digit), original.glyph_index(digit)?.0)))
            .collect();
        tables.tables.insert(*b"cmap", table(&without_m));
        let stripped = tables.write();
        assert!(
            Face::parse(&stripped, 0)
                .expect("face")
                .glyph_index('m')
                .is_none()
        );
        apply(&stripped, &mut tables).expect("cmap");
        let written = tables.write();
        let face = Face::parse(&written, 0).expect("face");
        assert_eq!(face.glyph_index('m'), original.glyph_index('0'));
        assert_eq!(face.glyph_index('7'), seven);
        assert!(face.glyph_index('a').is_none());
    }
}
