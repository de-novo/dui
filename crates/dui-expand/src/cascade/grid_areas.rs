//! Canonical CSS serialization helpers for modeled grid-template-areas and named
//! grid line values during cascade expansion.

pub(super) fn format_grid_areas(rows: &[Vec<Option<String>>]) -> String {
    rows.iter()
        .map(|row| {
            let cells = row
                .iter()
                .map(|cell| cell.as_deref().unwrap_or("."))
                .collect::<Vec<_>>()
                .join(" ");
            format!("\"{cells}\"")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn format_grid_line(name: &str, index: Option<i32>, span: bool) -> String {
    match (span, index) {
        (false, None) => name.to_owned(),
        (false, Some(n)) => format!("{n} {name}"),
        (true, None) => format!("span {name}"),
        (true, Some(n)) => format!("span {n} {name}"),
    }
}
