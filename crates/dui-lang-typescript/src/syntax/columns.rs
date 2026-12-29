//! Tree-sitter columns count bytes. Model columns count Unicode scalar values.
use std::sync::OnceLock;

const STRIDE: usize = 1024;

#[derive(Clone, Default)]
pub(super) struct Columns {
    /// Scalar counts at byte multiples of STRIDE, rounded down to character boundaries.
    prefixes: OnceLock<Vec<usize>>,
}

impl Columns {
    pub(super) fn column(&self, src: &str, start: usize, byte_column: usize) -> u32 {
        let line = start - byte_column;
        if byte_column < STRIDE {
            return src[line..start].chars().count() as u32 + 1;
        }
        // Minified bundles can put every declaration on one line. Count each
        // block once and scan at most the two partial blocks per location.
        let prefixes = self.prefixes.get_or_init(|| {
            let mut counts = vec![0];
            let mut previous = 0;
            let mut total = 0;
            for offset in (STRIDE..=src.len()).step_by(STRIDE) {
                let end = src.floor_char_boundary(offset);
                total += src[previous..end].chars().count();
                counts.push(total);
                previous = end;
            }
            counts
        });
        let count = |offset: usize| {
            let block = offset / STRIDE;
            let boundary = src.floor_char_boundary(block * STRIDE);
            prefixes[block] + src[boundary..offset].chars().count()
        };
        (count(start) - count(line)) as u32 + 1
    }
}

#[cfg(test)]
mod tests {
    use super::{Columns, STRIDE};

    #[test]
    fn long_columns_match_scalar_counts_across_utf8_and_line_boundaries() {
        let src = format!(
            "{}🌱{}\r\n{}\n",
            "x".repeat(STRIDE - 1),
            "가".repeat(STRIDE),
            "a🦀".repeat(STRIDE)
        );
        let columns = Columns::default();
        let mut line = 0;
        for (start, ch) in src.char_indices().chain([(src.len(), '\0')]) {
            assert_eq!(
                columns.column(&src, start, start - line),
                src[line..start].chars().count() as u32 + 1
            );
            if ch == '\n' {
                line = start + 1;
            }
        }
        assert!(columns.prefixes.get().is_some());
    }

    #[test]
    fn cascade_uses_the_original_unicode_columns_in_a_minified_sheet() {
        let prefix = format!("/*{}*/\n/*{}*/.active{{", "이".repeat(80), "🦀".repeat(800));
        let css = format!("{prefix}color:red}}");
        let mut parser = tree_sitter::Parser::new();
        let file = super::super::parse_file("built.css", css, &mut parser).expect("parse CSS");
        let table = dui_css::parse_file(&file);
        let location = &table.model.rules[0].declarations[0].from.location;
        assert_eq!(location.line, 2);
        assert_eq!(
            location.column,
            prefix.rsplit('\n').next().expect("line").chars().count() as u32 + 1
        );
        assert_eq!(location.start as usize, prefix.len());
        assert_eq!(location.end as usize, prefix.len() + "color:red".len());
        assert!(file.columns.prefixes.get().is_some());
    }
}
