//! CSS longhands whose one value gives two or three simple styles.

use super::words::{auto, number, px, word_set};
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

/// CSS longhands that set more than one simple style. No single winner value covers one of
/// these properties, so expansion splits the proven winner after the cascade.
pub const SPLIT_CSS: &[(&str, P)] = &[
    ("overflow-clip-margin", P::OverflowClipBox),
    ("overflow-clip-margin", P::OverflowClipMargin),
    ("perspective-origin", P::PerspectiveOriginX),
    ("perspective-origin", P::PerspectiveOriginY),
    ("text-decoration-inset", P::TextDecorationInsetStart),
    ("text-decoration-inset", P::TextDecorationInsetEnd),
    ("initial-letter", P::InitialLetterSize),
    ("initial-letter", P::InitialLetterSink),
    ("font-size-adjust", P::FontSizeAdjust),
    ("font-size-adjust", P::FontSizeAdjustMetric),
    ("text-fit", P::TextFit),
    ("text-fit", P::TextFitMinimumSize),
    ("text-fit", P::TextFitMaximumSize),
];

/// The model values of one [`SPLIT_CSS`] declaration. `None` when the value is outside the
/// model, so that no part of it is guessed.
pub fn split(css_property: &str, raw: &str) -> Option<Vec<(P, V)>> {
    let raw = raw.trim();
    let raw = match crate::css_text::css_wide_keyword(raw) {
        // None of these properties inherits, so `unset` is `initial`.
        Some("initial" | "unset") => crate::property_values::facts(css_property)?
            .initial
            .as_str(),
        Some(_) => return None,
        None => raw,
    };
    let parts = match css_property {
        "perspective-origin" => {
            let (x, y) = crate::value::transform_origin(raw)?;
            vec![(P::PerspectiveOriginX, x), (P::PerspectiveOriginY, y)]
        }
        "overflow-clip-margin" => {
            let mut edge = None;
            let mut margin = None;
            for word in raw.split_ascii_whitespace() {
                let lower = word.to_ascii_lowercase();
                if matches!(lower.as_str(), "content-box" | "padding-box" | "border-box") {
                    if edge.replace(V::Keyword { value: lower }).is_some() {
                        return None;
                    }
                } else if margin.replace(crate::value::length(word)?).is_some() {
                    return None;
                }
            }
            let initial = || V::Keyword {
                value: "padding-box".into(),
            };
            vec![
                (P::OverflowClipBox, edge.unwrap_or_else(initial)),
                (P::OverflowClipMargin, margin.unwrap_or_else(|| px(0.0))),
            ]
        }
        "text-decoration-inset" => {
            let words: Vec<&str> = raw.split_ascii_whitespace().collect();
            let (start, end) = match words.as_slice() {
                [word] if word.eq_ignore_ascii_case("auto") => (auto(), auto()),
                [both] => (crate::value::length(both)?, crate::value::length(both)?),
                [start, end] => (crate::value::length(start)?, crate::value::length(end)?),
                _ => return None,
            };
            vec![
                (P::TextDecorationInsetStart, start),
                (P::TextDecorationInsetEnd, end),
            ]
        }
        "font-size-adjust" => {
            // CSS Fonts 5 §2.6: `none` or an optional metric followed by a number or
            // `from-font`. `from-font` stays a keyword: only the font gives its value.
            let words: Vec<String> = raw
                .split_ascii_whitespace()
                .map(str::to_ascii_lowercase)
                .collect();
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            let metric = |word: &str| {
                matches!(
                    word,
                    "ex-height" | "cap-height" | "ch-width" | "ic-width" | "ic-height"
                )
                .then(|| V::Keyword {
                    value: word.to_owned(),
                })
            };
            let ratio = |word: &str| match word {
                "from-font" => Some(V::Keyword {
                    value: "from-font".into(),
                }),
                _ => number(word)
                    .filter(|value| *value >= 0.0)
                    .map(|value| V::Number { value }),
            };
            let ex = || V::Keyword {
                value: "ex-height".into(),
            };
            let (adjust, metric) = match words.as_slice() {
                ["none"] => (
                    V::Keyword {
                        value: "none".into(),
                    },
                    ex(),
                ),
                [value] => (ratio(value)?, ex()),
                [kind, value] => (ratio(value)?, metric(kind)?),
                _ => return None,
            };
            vec![
                (P::FontSizeAdjust, adjust),
                (P::FontSizeAdjustMetric, metric),
            ]
        }
        "text-fit" => text_fit(raw)?,
        "initial-letter" => {
            let words: Vec<String> = raw
                .split_ascii_whitespace()
                .map(str::to_ascii_lowercase)
                .collect();
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            let normal = V::Keyword {
                value: "normal".into(),
            };
            let (size, sink) = match words.as_slice() {
                ["normal"] => (normal, 1.0),
                // CSS Inline 3 §7.2: without a sink the letter drops by its size rounded
                // down; `raise` is a sink of one line.
                [size] | [size, "drop"] | ["drop", size] => {
                    let size = number(size)?;
                    (V::Number { value: size }, size.floor())
                }
                [size, "raise"] | ["raise", size] => (
                    V::Number {
                        value: number(size)?,
                    },
                    1.0,
                ),
                [size, sink] => (
                    V::Number {
                        value: number(size)?,
                    },
                    number(sink)?,
                ),
                _ => return None,
            };
            vec![
                (P::InitialLetterSize, size),
                (P::InitialLetterSink, V::Number { value: sink }),
            ]
        }
        _ => return None,
    };
    parts
        .iter()
        .all(|(property, value)| dui_core::source_model::accepts_style_value(*property, value))
        .then_some(parts)
}

/// CSS Text 5 `text-fit`. A percentage is the largest size of growing text and the smallest
/// size of shrinking text.
fn text_fit(raw: &str) -> Option<Vec<(P, V)>> {
    let keyword = |value: &str| V::Keyword {
        value: value.to_owned(),
    };
    let lower = raw.to_ascii_lowercase();
    let mut size = None;
    let mut words_only = Vec::new();
    for word in lower.split_ascii_whitespace() {
        if word.ends_with('%') {
            let part = crate::value::length(word)?;
            if number(word.trim_end_matches('%'))? < 0.0 || size.replace(part).is_some() {
                return None;
            }
        } else {
            words_only.push(word);
        }
    }
    let value = if words_only == ["none"] && size.is_none() {
        "none".to_owned()
    } else {
        word_set(
            &words_only.join(" "),
            &[
                &["grow", "shrink"],
                &["consistent", "per-line", "per-line-all"],
            ],
        )
        .filter(|value| value.starts_with(['g', 's']))?
    };
    let (least, most) = if value.starts_with("shrink") {
        (size, None)
    } else {
        (None, size)
    };
    let limit = |size: Option<V>| size.unwrap_or_else(|| keyword("none"));
    Some(vec![
        (P::TextFit, keyword(&value)),
        (P::TextFitMinimumSize, limit(least)),
        (P::TextFitMaximumSize, limit(most)),
    ])
}
