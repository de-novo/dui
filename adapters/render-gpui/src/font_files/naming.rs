//! A page's face under a name of its own. GPUI finds a font by its family name, so a page font
//! that kept its own name could meet an installed font of that name, inside the page or in
//! another page. Each prepared face gets a family name nothing else has (OpenType `name`
//! table, §"Name IDs" 1, 2, 3, 4, 6, 16 and 17).

/// The name IDs the new table carries, with the text each one gets.
fn records<'a>(family: &'a str, style: &'a str, face: &'a str) -> [(u16, &'a str); 7] {
    [
        (1, family),
        (2, style),
        (3, face),
        (4, face),
        (6, face),
        (16, family),
        (17, style),
    ]
}

/// A `name` table (format 0) that names the face `family`, in Windows (UTF-16) and Macintosh
/// (Roman) records. `family` is ASCII without spaces, so it is also a valid PostScript name.
pub(crate) fn table(family: &str) -> Vec<u8> {
    table_of(family, "Regular", family)
}

/// As [`table`], for one `style` of a family. `face` is the PostScript name of the face.
pub(crate) fn table_of(family: &str, style: &str, face: &str) -> Vec<u8> {
    let mut strings = Vec::new();
    let mut entries = Vec::new();
    // Windows Unicode BMP, US English; Macintosh Roman, English. Records sort by platform.
    for (platform, encoding, language) in [(1u16, 0u16, 0u16), (3, 1, 0x409)] {
        for (id, text) in records(family, style, face) {
            let bytes: Vec<u8> = if platform == 3 {
                text.encode_utf16().flat_map(u16::to_be_bytes).collect()
            } else {
                text.bytes().collect()
            };
            entries.push([
                platform,
                encoding,
                language,
                id,
                bytes.len() as u16,
                strings.len() as u16,
            ]);
            strings.extend_from_slice(&bytes);
        }
    }
    let mut out = Vec::new();
    for value in [0u16, entries.len() as u16, 6 + 12 * entries.len() as u16] {
        out.extend_from_slice(&value.to_be_bytes());
    }
    for entry in entries {
        for value in entry {
            out.extend_from_slice(&value.to_be_bytes());
        }
    }
    out.extend_from_slice(&strings);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font_files::sfnt::u16_at;

    #[test]
    fn names_the_family_in_both_platforms() {
        let name = table("dui-0123");
        assert_eq!(u16_at(&name, 2), Some(14));
        // The first Windows record is the family: platform 3, name ID 1, 16 UTF-16 bytes.
        let windows = 6 + 12 * 7;
        assert_eq!(u16_at(&name, windows), Some(3));
        assert_eq!(u16_at(&name, windows + 6), Some(1));
        assert_eq!(u16_at(&name, windows + 8), Some(16));
        let start = u16_at(&name, 4).expect("strings") as usize;
        assert_eq!(&name[start..start + 8], b"dui-0123");
    }
}
