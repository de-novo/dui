//! Builds small font files and models for the text measuring tests.

use dui_layout::TextStyle;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::path::Path;

pub(super) fn ascii_cmap() -> Vec<u8> {
    let mut cmap = vec![0, 0, 0, 1, 0, 3, 0, 1, 0, 0, 0, 12, 0, 0, 1, 6, 0, 0];
    cmap.extend((0..256).map(|v| u8::from((32..127).contains(&v))));
    cmap
}

// Two glyphs, 1000 units per em, printable ASCII mapped to a 300-unit glyph.
pub(super) fn font() -> Vec<u8> {
    sfnt(ascii_cmap(), 300)
}

pub(super) fn sfnt(cmap: Vec<u8>, advance: u16) -> Vec<u8> {
    sfnt_with_metrics(cmap, advance, 905, -212, 33)
}

pub(super) fn name_table(family: &str) -> Vec<u8> {
    let encoded = family
        .encode_utf16()
        .flat_map(u16::to_be_bytes)
        .collect::<Vec<_>>();
    let mut table = vec![0, 0, 0, 1, 0, 18];
    table.extend([0, 3, 0, 1, 4, 9, 0, 1]);
    table.extend((encoded.len() as u16).to_be_bytes());
    table.extend([0, 0]);
    table.extend(encoded);
    table
}

pub(super) fn sfnt_with_metrics(
    cmap: Vec<u8>,
    advance: u16,
    ascender: i16,
    descender: i16,
    line_gap: i16,
) -> Vec<u8> {
    sfnt_with_metrics_and_family(cmap, advance, ascender, descender, line_gap, "Example")
}

pub(super) fn sfnt_with_metrics_and_family(
    cmap: Vec<u8>,
    advance: u16,
    ascender: i16,
    descender: i16,
    line_gap: i16,
    family: &str,
) -> Vec<u8> {
    sfnt_with_tables(cmap, advance, ascender, descender, line_gap, family, &[])
}

#[allow(clippy::too_many_arguments)]
pub(super) fn sfnt_with_tables(
    cmap: Vec<u8>,
    advance: u16,
    ascender: i16,
    descender: i16,
    line_gap: i16,
    family: &str,
    extra_tables: &[(&'static [u8; 4], Vec<u8>)],
) -> Vec<u8> {
    let [high, low] = advance.to_be_bytes();
    let mut head = vec![0; 54];
    head[18..20].copy_from_slice(&1000u16.to_be_bytes());
    let mut hhea = vec![0; 36];
    hhea[4..6].copy_from_slice(&ascender.to_be_bytes());
    hhea[6..8].copy_from_slice(&descender.to_be_bytes());
    hhea[8..10].copy_from_slice(&line_gap.to_be_bytes());
    hhea[35] = 2;
    let mut tables = vec![
        (b"cmap", cmap),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", vec![0, 0, 0, 0, high, low, 0, 0]),
        (b"maxp", vec![0, 0, 80, 0, 0, 2]),
        (b"name", name_table(family)),
    ];
    tables.extend(
        extra_tables
            .iter()
            .map(|(tag, table)| (*tag, table.clone())),
    );
    // sfnt directories are sorted by tag, including optional layout tables.
    tables.sort_by_key(|(tag, _)| *tag);
    let mut data = vec![0; 12 + 16 * tables.len()];
    data[1] = 1;
    data[5] = tables.len() as u8;
    for (i, (tag, table)) in tables.into_iter().enumerate() {
        let start = 12 + 16 * i;
        let offset = data.len() as u32;
        data[start..start + 4].copy_from_slice(tag);
        data[start + 8..start + 12].copy_from_slice(&offset.to_be_bytes());
        data[start + 12..start + 16].copy_from_slice(&(table.len() as u32).to_be_bytes());
        data.extend(table);
    }
    data
}

/// The same font as a WOFF 1.0 file, with every table stored as it is.
pub(super) fn woff(font: &[u8]) -> Vec<u8> {
    let count = usize::from(font[5]);
    let mut file = vec![0; 44 + 20 * count];
    file[..4].copy_from_slice(b"wOFF");
    file[4..8].copy_from_slice(&font[..4]);
    file[13] = font[5];
    for index in 0..count {
        let record = &font[12 + 16 * index..][..16];
        let number = |at: usize| {
            u32::from_be_bytes(record[at..at + 4].try_into().expect("four bytes")) as usize
        };
        let (from, length) = (number(8), number(12));
        let entry = 44 + 20 * index;
        let offset = file.len() as u32;
        file[entry..entry + 4].copy_from_slice(&record[..4]);
        file[entry + 4..entry + 8].copy_from_slice(&offset.to_be_bytes());
        file[entry + 8..entry + 12].copy_from_slice(&record[12..]);
        file[entry + 12..entry + 16].copy_from_slice(&record[12..]);
        file[entry + 16..entry + 20].copy_from_slice(&record[4..8]);
        file.extend(&font[from..from + length]);
    }
    let length = file.len() as u32;
    file[8..12].copy_from_slice(&length.to_be_bytes());
    file
}

pub(super) fn os2_table(use_typo_metrics: bool, typo: [i16; 3], win: [u16; 2]) -> Vec<u8> {
    let mut table = vec![0; 96];
    table[0..2].copy_from_slice(&4u16.to_be_bytes());
    table[62..64].copy_from_slice(&(u16::from(use_typo_metrics) << 7).to_be_bytes());
    for (offset, value) in [(68, typo[0]), (70, typo[1]), (72, typo[2])] {
        table[offset..offset + 2].copy_from_slice(&value.to_be_bytes());
    }
    table[74..76].copy_from_slice(&win[0].to_be_bytes());
    table[76..78].copy_from_slice(&win[1].to_be_bytes());
    table
}

pub(super) fn fixture_with_data(path: &Path, data: Vec<u8>) -> (serde_json::Value, TextStyle) {
    let sha = format!("{:x}", Sha256::digest(&data));
    let name = format!("asset-{sha}.ttf");
    std::fs::write(path.join(&name), &data).expect("write fixture");
    let model = json!({"schemaVersion":1,"extractor":{"name":"test","version":"0"},"files":[],
    "documentStyle":{"fontFaces":[{
        "id":"face","family":"Example","unicodeRange":"U+??",
        "screenEvidence":{"status":"applies"},
        "sources":[{"kind":"asset","path":"dist/font.ttf","asset":name,"sha256":sha,"bytes":data.len()}],
        "origin":"syntax","location":{"file":"dist/app.css","line":1,"column":1,"start":0,"end":1}
    }]}});
    let style = TextStyle {
        font: dui_layout::TextFont {
            family: "'Example', sans-serif".into(),
            size: 10.,
            weight: 400.,
            italic: false,
            letter_spacing: 0.,
            word_spacing: 0.0,
            features: Vec::new(),
            variation_axes: Vec::new(),
            ..Default::default()
        },
        line_height: Some(12.),
        white_space: "normal".into(),
        overflow_wrap: "normal".into(),
    };
    (model, style)
}

pub(super) fn fixture(path: &Path) -> (serde_json::Value, TextStyle) {
    fixture_with_data(path, font())
}
