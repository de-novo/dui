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

/// Whether a [`SPLIT_CSS`] longhand passes its value on to the children by itself.
fn inherits(css_property: &str) -> bool {
    SPLIT_CSS
        .iter()
        .filter(|(split, _)| *split == css_property)
        .any(|(_, property)| property.simple().is_some_and(|style| style.inherited))
}

/// Whether the declaration asks for the value of the parent, which an element without any
/// declaration of this [`SPLIT_CSS`] longhand has as well (CSS Cascade 4 §7.3).
pub fn keeps_the_parents_value(css_property: &str, raw: &str) -> bool {
    // No user or UA rule supplies font-size-adjust below the author origin.
    match crate::css_text::css_wide_keyword(raw.trim()) {
        Some("inherit" | "unset") => inherits(css_property),
        Some("revert") => css_property == "font-size-adjust",
        _ => false,
    }
}

/// The model values of one [`SPLIT_CSS`] declaration. `None` when the value is outside the
/// model, so that no part of it is guessed.
pub fn split(css_property: &str, raw: &str) -> Option<Vec<(P, V)>> {
    let raw = raw.trim();
    let facts = crate::property_values::facts(css_property)?;
    let initial = facts.initial.as_str();
    let raw = match crate::css_text::css_wide_keyword(raw) {
        Some("initial") => initial,
        Some("unset") if !inherits(css_property) => initial,
        Some(_) => return None,
        None => raw,
    };
    let parts = match css_property {
        "perspective-origin" => {
            let (x, y) = crate::value::transform_origin(raw)?;
            vec![(P::PerspectiveOriginX, x), (P::PerspectiveOriginY, y)]
        }
        "overflow-clip-margin" => overflow_clip_margin(raw)?,
        "text-decoration-inset" => text_decoration_inset(raw)?,
        "font-size-adjust" => font_size_adjust(raw)?,
        "text-fit" => text_fit(raw)?,
        "initial-letter" => initial_letter(raw)?,
        _ => return None,
    };
    parts
        .iter()
        .all(|(property, value)| dui_core::source_model::accepts_style_value(*property, value))
        .then_some(parts)
}

fn keyword(value: &str) -> V {
    V::Keyword {
        value: value.to_owned(),
    }
}

fn overflow_clip_margin(raw: &str) -> Option<Vec<(P, V)>> {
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
    Some(vec![
        (
            P::OverflowClipBox,
            edge.unwrap_or_else(|| keyword("padding-box")),
        ),
        (P::OverflowClipMargin, margin.unwrap_or_else(|| px(0.0))),
    ])
}

fn text_decoration_inset(raw: &str) -> Option<Vec<(P, V)>> {
    let words = crate::value::css_components(raw)?;
    let (start, end) = match words.as_slice() {
        [word] if word.eq_ignore_ascii_case("auto") => (auto(), auto()),
        [both] => (crate::value::length(both)?, crate::value::length(both)?),
        [start, end] => (crate::value::length(start)?, crate::value::length(end)?),
        _ => return None,
    };
    Some(vec![
        (P::TextDecorationInsetStart, start),
        (P::TextDecorationInsetEnd, end),
    ])
}

/// CSS Inline 3 §7.2: without a sink the letter drops by its size rounded down; `raise` is a
/// sink of one line.
fn initial_letter(raw: &str) -> Option<Vec<(P, V)>> {
    let lower = raw.to_ascii_lowercase();
    let words: Vec<&str> = lower.split_ascii_whitespace().collect();
    let (size, sink) = match words.as_slice() {
        ["normal"] => (None, 1.0),
        [size] | [size, "drop"] | ["drop", size] => {
            let size = number(size)?;
            (Some(size), size.floor())
        }
        [size, "raise"] | ["raise", size] => (Some(number(size)?), 1.0),
        [size, sink] => (Some(number(size)?), number(sink)?),
        _ => return None,
    };
    let size = size.map_or_else(|| keyword("normal"), |value| V::Number { value });
    Some(vec![
        (P::InitialLetterSize, size),
        (P::InitialLetterSink, V::Number { value: sink }),
    ])
}

/// CSS Fonts 5 §2.6: `none` or an optional metric followed by a number or `from-font`.
/// `from-font` stays a keyword: only the font gives its value.
fn font_size_adjust(raw: &str) -> Option<Vec<(P, V)>> {
    let lower = raw.to_ascii_lowercase();
    let words: Vec<&str> = lower.split_ascii_whitespace().collect();
    let ratio = |word: &str| match word {
        "from-font" => Some(keyword(word)),
        _ => number(word)
            .filter(|value| *value >= 0.0)
            .map(|value| V::Number { value }),
    };
    let (adjust, metric) = match words.as_slice() {
        ["none"] => (keyword("none"), "ex-height"),
        [value] => (ratio(value)?, "ex-height"),
        [
            metric @ ("ex-height" | "cap-height" | "ch-width" | "ic-width" | "ic-height"),
            value,
        ] => (ratio(value)?, *metric),
        _ => return None,
    };
    Some(vec![
        (P::FontSizeAdjust, adjust),
        (P::FontSizeAdjustMetric, keyword(metric)),
    ])
}

/// CSS Text 5 `text-fit`. A percentage is the largest size of growing text and the smallest
/// size of shrinking text.
fn text_fit(raw: &str) -> Option<Vec<(P, V)>> {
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
