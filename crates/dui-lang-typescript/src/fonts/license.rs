//! The license text in the `name` table of a font file.

fn normalize_text(raw: &str) -> Option<String> {
    let text = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then(|| text.chars().take(512).collect())
}

fn sfnt_table<'a>(data: &'a [u8], wanted: &[u8; 4]) -> Option<&'a [u8]> {
    if data.len() < 12 || data.starts_with(b"wOF2") || data.starts_with(b"wOFF") {
        return None;
    }
    let count = u16::from_be_bytes([data[4], data[5]]) as usize;
    for index in 0..count {
        let at = 12 + index.checked_mul(16)?;
        let record = data.get(at..at + 16)?;
        if &record[..4] == wanted {
            let offset = u32::from_be_bytes(record[8..12].try_into().ok()?) as usize;
            let length = u32::from_be_bytes(record[12..16].try_into().ok()?) as usize;
            return data.get(offset..offset.checked_add(length)?);
        }
    }
    None
}

fn name_table_license(table: &[u8]) -> Option<String> {
    if table.len() < 6 {
        return None;
    }
    let count = u16::from_be_bytes([table[2], table[3]]) as usize;
    let strings = u16::from_be_bytes([table[4], table[5]]) as usize;
    let mut license = None;
    let mut license_url = None;
    for index in 0..count {
        let at = 6 + index.checked_mul(12)?;
        let record = table.get(at..at + 12)?;
        let platform = u16::from_be_bytes(record[0..2].try_into().ok()?);
        let name_id = u16::from_be_bytes(record[6..8].try_into().ok()?);
        let length = u16::from_be_bytes(record[8..10].try_into().ok()?) as usize;
        let offset = u16::from_be_bytes(record[10..12].try_into().ok()?) as usize;
        let bytes = table
            .get(strings.checked_add(offset)?..strings.checked_add(offset)?.checked_add(length)?)?;
        let text = if matches!(platform, 0 | 3) {
            let units: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|part| u16::from_be_bytes(*part))
                .collect();
            String::from_utf16_lossy(&units)
        } else {
            bytes.iter().map(|b| *b as char).collect()
        };
        if name_id == 13 {
            license = normalize_text(&text).or(license);
        } else if name_id == 14 {
            license_url = normalize_text(&text).or(license_url);
        }
    }
    license.or(license_url)
}

pub(super) fn font_license(bytes: &[u8], extension: &str) -> Option<String> {
    match extension {
        "ttf" | "otf" => sfnt_table(bytes, b"name").and_then(name_table_license),
        "woff2" => dui_built_css::woff2::Tables::parse(bytes)
            .and_then(|tables| name_table_license(tables.get(b"name")?)),
        _ => None,
    }
}
