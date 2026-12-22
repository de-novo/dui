//! Multi-column layout and breaks inside columns.

use crate::value::length;
use dui_core::source_model::{LengthUnit, StyleProperty as P, StyleValue as V};

pub(super) fn declaration(name: &str, raw: &str) -> Option<(P, Option<V>)> {
    Some(match name {
        "column-count" => (
            P::ColumnCount,
            if raw.trim().eq_ignore_ascii_case("auto") {
                Some(V::Keyword {
                    value: "auto".into(),
                })
            } else {
                raw.trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|value| value.is_finite() && *value >= 1.0 && value.fract() == 0.0)
                    .map(|value| V::Number { value })
            },
        ),
        "column-width" => (
            P::ColumnWidth,
            if raw.trim().eq_ignore_ascii_case("auto") {
                Some(V::Keyword {
                    value: "auto".into(),
                })
            } else {
                length(raw).filter(|value| {
                    crate::value::nonnegative_length(value)
                        && !matches!(value, V::Length { unit, .. } if *unit == LengthUnit::Percent)
                })
            },
        ),
        "column-fill" => {
            let lower = raw.trim().to_ascii_lowercase();
            (
                P::ColumnFill,
                matches!(lower.as_str(), "auto" | "balance" | "balance-all")
                    .then(|| V::Keyword { value: lower }),
            )
        }
        "column-span" => {
            let lower = raw.trim().to_ascii_lowercase();
            (
                P::ColumnSpan,
                matches!(lower.as_str(), "none" | "all").then(|| V::Keyword { value: lower }),
            )
        }
        "break-inside" => {
            let lower = raw.trim().to_ascii_lowercase();
            (
                P::BreakInside,
                matches!(
                    lower.as_str(),
                    "auto" | "avoid" | "avoid-page" | "avoid-column" | "avoid-region"
                )
                .then(|| V::Keyword { value: lower }),
            )
        }
        // CSS Fragmentation 3 §3.4: the legacy shorthands accept only `auto | avoid`.
        "page-break-inside" | "-webkit-column-break-inside" => {
            let lower = raw.trim().to_ascii_lowercase();
            (
                P::BreakInside,
                matches!(lower.as_str(), "auto" | "avoid").then(|| V::Keyword { value: lower }),
            )
        }
        _ => return None,
    })
}
