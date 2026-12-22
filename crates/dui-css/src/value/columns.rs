//! The `columns` shorthand.

use super::length::{length, nonnegative_length};
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

/// Decompose the CSS Multi-column `columns` shorthand (CSS Multi-column 1 §3.3):
/// `<column-width> || <column-count>`. An omitted longhand resets to its initial `auto`.
pub fn columns_shorthand(name: &str, raw: &str) -> Option<Vec<(P, V)>> {
    if name != "columns" {
        return None;
    }
    let words: Vec<&str> = raw.split_ascii_whitespace().collect();
    if words.is_empty() || words.len() > 2 {
        return None;
    }
    let mut width = None;
    let mut count = None;
    for word in words {
        if word.eq_ignore_ascii_case("auto") {
            if width.is_none() {
                width = Some(V::Keyword {
                    value: "auto".into(),
                });
            } else if count.is_none() {
                count = Some(V::Keyword {
                    value: "auto".into(),
                });
            } else {
                return None;
            }
        } else if let Ok(number) = word.parse::<f64>()
            && number.is_finite()
            && number >= 1.0
            && number.fract() == 0.0
        {
            if count.replace(V::Number { value: number }).is_some() {
                return None;
            }
        } else {
            let value = length(word).filter(nonnegative_length)?;
            if width.replace(value).is_some() {
                return None;
            }
        }
    }
    let auto = || V::Keyword {
        value: "auto".into(),
    };
    Some(vec![
        (P::ColumnWidth, width.unwrap_or_else(auto)),
        (P::ColumnCount, count.unwrap_or_else(auto)),
    ])
}
