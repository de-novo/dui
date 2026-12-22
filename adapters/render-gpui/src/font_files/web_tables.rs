//! The tables of a web font a browser uses. Chrome passes a downloaded font through its
//! OpenType sanitizer, which keeps the OpenType tables and removes Apple's Advanced Typography
//! tables. CoreText, which draws for GPUI on macOS, would otherwise shape and space a page's
//! face with them: measured in Chrome 161, Apple Chancery as a web font is as wide with and
//! without its `morx` and `trak` tables (199.609px for a 20px line), while the installed font,
//! which Chrome shapes with them, is 193.188px.

use super::sfnt::Tables;

/// The tables only Apple's Advanced Typography defines (Apple TrueType Reference Manual,
/// "Font Tables"). The tables it shares with OpenType, such as `kern` and `gvar`, stay.
const APPLE_ONLY: [&[u8; 4]; 22] = [
    b"acnt", b"ankr", b"bdat", b"bhed", b"bloc", b"bsln", b"fdsc", b"feat", b"fmtx", b"fond",
    b"gcid", b"just", b"kerx", b"lcar", b"ltag", b"mort", b"morx", b"opbd", b"prop", b"trak",
    b"xref", b"Zapf",
];

/// Remove the tables a browser does not read from a web font.
pub(super) fn keep(tables: &mut Tables) {
    for tag in APPLE_ONLY {
        tables.tables.remove(tag);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font_files::tests::fixture;

    #[test]
    fn apple_layout_tables_go_and_opentype_ones_stay() {
        let mut tables = Tables::read(&fixture("DuiTestSans-Regular.ttf"), 0).expect("tables");
        tables.tables.insert(*b"morx", vec![0; 8]);
        tables.tables.insert(*b"trak", vec![0; 8]);
        let before: Vec<_> = tables.tables.keys().copied().collect();
        keep(&mut tables);
        assert!(tables.get(b"morx").is_none() && tables.get(b"trak").is_none());
        assert_eq!(tables.tables.len(), before.len() - 2);
        assert!(tables.get(b"GSUB").is_some() && tables.get(b"cmap").is_some());
    }
}
