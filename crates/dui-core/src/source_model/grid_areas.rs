//! Named grid areas.

use std::collections::BTreeMap;

/// 1-based CSS Grid line bounds for one named area derived from `grid-template-areas`
/// (CSS Grid 1 §7.3).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GridAreaBounds {
    pub row_start: u16,
    pub row_end: u16,
    pub column_start: u16,
    pub column_end: u16,
}

/// Whether `name` is a CSS Grid 1 §7.3 named cell token (a non-empty sequence of
/// CSS ident code points).
pub fn is_valid_grid_area_cell_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-') || !c.is_ascii())
}

/// Whether `name` is a valid unescaped CSS Grid 1 §8.3 `<custom-ident>` for named
/// grid line / area placement (excluding `auto`, `span`, `default`, and CSS-wide keywords).
pub fn is_valid_grid_line_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let is_ident_start = |c: char| c.is_ascii_alphabetic() || c == '_' || !c.is_ascii();
    let is_ident_char =
        |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-') || !c.is_ascii();
    if first == '-' {
        let Some(second) = chars.next() else {
            return false;
        };
        if second != '-' && !is_ident_start(second) {
            return false;
        }
    } else if !is_ident_start(first) {
        return false;
    }
    if !chars.all(is_ident_char) {
        return false;
    }
    !matches!(
        name.to_ascii_lowercase().as_str(),
        "auto" | "span" | "default" | "inherit" | "initial" | "unset" | "revert" | "revert-layer"
    )
}

/// Validate a `grid-template-areas` cell matrix per CSS Grid 1 §7.3 and compute the
/// 1-based line bounds of each named area. Every row must be non-empty and have the
/// same column count, every named cell token must consist of ident code points, and
/// every named area must form a single filled rectangle.
pub fn grid_template_area_rects(
    rows: &[Vec<Option<String>>],
) -> Result<BTreeMap<String, GridAreaBounds>, &'static str> {
    if rows.is_empty() {
        return Err("grid-template-areas requires at least one row");
    }
    let cols = rows[0].len();
    if cols == 0 {
        return Err("Empty row string in grid-template-areas");
    }
    if rows.len() >= usize::from(u16::MAX) || cols >= usize::from(u16::MAX) {
        return Err("grid-template-areas exceeds line index range");
    }
    let mut spans: BTreeMap<&str, (usize, usize, usize, usize, usize)> = BTreeMap::new();
    for (row_index, row) in rows.iter().enumerate() {
        if row.len() != cols {
            return Err("Mismatched column count in grid-template-areas");
        }
        for (col_index, cell) in row.iter().enumerate() {
            let Some(name) = cell.as_deref() else {
                continue;
            };
            if !is_valid_grid_area_cell_name(name) {
                return Err("Invalid named cell token in grid-template-areas");
            }
            let entry = spans
                .entry(name)
                .or_insert((row_index, row_index, col_index, col_index, 0));
            entry.0 = entry.0.min(row_index);
            entry.1 = entry.1.max(row_index);
            entry.2 = entry.2.min(col_index);
            entry.3 = entry.3.max(col_index);
            entry.4 += 1;
        }
    }
    let mut out = BTreeMap::new();
    for (name, (min_r, max_r, min_c, max_c, count)) in spans {
        let expected = (max_r - min_r + 1).checked_mul(max_c - min_c + 1);
        if expected != Some(count) {
            return Err("Non-rectangular named grid area in grid-template-areas");
        }
        out.insert(
            name.to_owned(),
            GridAreaBounds {
                row_start: (min_r + 1) as u16,
                row_end: (max_r + 2) as u16,
                column_start: (min_c + 1) as u16,
                column_end: (max_c + 2) as u16,
            },
        );
    }
    Ok(out)
}
