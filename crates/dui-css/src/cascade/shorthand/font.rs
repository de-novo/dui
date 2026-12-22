//! The parts of `font` and `font-variant`.

use super::words::css_words;
use crate::declaration::declaration;
use dui_core::source_model as m;
use std::collections::BTreeMap;

fn font_size_word(word: &str) -> bool {
    let lower = word.split('/').next().unwrap_or(word).to_ascii_lowercase();
    crate::value::length(&lower).is_some()
        || matches!(
            lower.as_str(),
            "xx-small"
                | "x-small"
                | "small"
                | "medium"
                | "large"
                | "x-large"
                | "xx-large"
                | "xxx-large"
                | "smaller"
                | "larger"
        )
}

pub(super) fn parse_font(raw: &str) -> Option<Vec<(&'static str, String)>> {
    let words = css_words(raw.trim());
    if words.len() < 2 {
        return None;
    }
    if matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "caption" | "icon" | "menu" | "message-box" | "small-caption" | "status-bar"
    ) {
        return None;
    }
    let mut style: Option<String> = None;
    let mut variant_caps: Option<&str> = None;
    let mut weight: Option<&str> = None;
    let mut width: Option<&str> = None;
    let mut size_index = None;
    let mut index = 0usize;
    while index < words.len() {
        let word = words[index];
        let first = word.split('/').next().unwrap_or(word);
        if font_size_word(first) {
            size_index = Some(index);
            break;
        }
        let lower = word.to_ascii_lowercase();
        match lower.as_str() {
            "italic" | "oblique" => {
                if style.is_some() {
                    return None;
                }
                let mut parsed_style = lower.clone();
                if lower == "oblique"
                    && let Some(angle) = words.get(index + 1)
                    && let Some(degrees) = angle
                        .strip_suffix("deg")
                        .and_then(|number| number.parse::<f64>().ok())
                    && degrees.is_finite()
                    && (-90.0..=90.0).contains(&degrees)
                {
                    parsed_style.push(' ');
                    parsed_style.push_str(angle);
                    index += 1;
                }
                style = Some(parsed_style);
            }
            "small-caps" => {
                if variant_caps.replace(word).is_some() {
                    return None;
                }
            }
            "ultra-condensed" | "extra-condensed" | "condensed" | "semi-condensed"
            | "semi-expanded" | "expanded" | "extra-expanded" | "ultra-expanded" => {
                if width.replace(word).is_some() {
                    return None;
                }
            }
            "normal" => {
                // `normal` is legal for several optional prefix longhands. All of those
                // initial values are `normal`, so the shorthand need not disambiguate it.
            }
            _ if matches!(lower.as_str(), "bold" | "bolder" | "lighter")
                || word
                    .parse::<f64>()
                    .is_ok_and(|number| number.is_finite() && (1.0..=1000.0).contains(&number)) =>
            {
                if weight.replace(word).is_some() {
                    return None;
                }
            }
            _ => return None,
        }
        index += 1;
    }
    let size_index = size_index?;
    if size_index + 1 >= words.len() {
        return None;
    }
    let size_word = words[size_index];
    let (size, mut line_height) = if let Some((size, line)) = size_word.split_once('/') {
        if line.is_empty() || line.contains('/') {
            return None;
        }
        (size, Some(line.to_owned()))
    } else {
        (size_word, None)
    };
    if !font_size_word(size) {
        return None;
    }
    let mut family_start = size_index + 1;
    if line_height.is_none() && words.get(family_start) == Some(&"/") {
        line_height = words.get(family_start + 1).map(|v| (*v).to_owned());
        family_start += 2;
    }
    if family_start >= words.len() || line_height.as_deref() == Some("") {
        return None;
    }
    let family = words[family_start..].join(" ");
    if family.is_empty() || family.ends_with(',') {
        return None;
    }
    let mut out = vec![
        ("font-style", style.unwrap_or_else(|| "normal".to_owned())),
        (
            "font-variant-caps",
            variant_caps.unwrap_or("normal").to_owned(),
        ),
        ("font-weight", weight.unwrap_or("normal").to_owned()),
        ("font-width", width.unwrap_or("normal").to_owned()),
        ("font-size", size.to_owned()),
        (
            "line-height",
            line_height.unwrap_or_else(|| "normal".into()),
        ),
        ("font-family", family),
    ];
    out.sort_by_key(|(name, _)| *name);
    Some(out)
}

fn font_variant_token_category(token: &str) -> Option<&'static str> {
    let lower = token.to_ascii_lowercase();
    if [
        "common-ligatures",
        "no-common-ligatures",
        "discretionary-ligatures",
        "no-discretionary-ligatures",
        "historical-ligatures",
        "no-historical-ligatures",
        "contextual",
        "no-contextual",
    ]
    .contains(&lower.as_str())
    {
        return Some("font-variant-ligatures");
    }
    if [
        "small-caps",
        "all-small-caps",
        "petite-caps",
        "all-petite-caps",
        "unicase",
        "titling-caps",
    ]
    .contains(&lower.as_str())
    {
        return Some("font-variant-caps");
    }
    if lower == "historical-forms"
        || [
            "stylistic(",
            "styleset(",
            "character-variant(",
            "swash(",
            "ornaments(",
            "annotation(",
        ]
        .iter()
        .any(|prefix| lower.starts_with(prefix) && lower.ends_with(')'))
    {
        return Some("font-variant-alternates");
    }
    if [
        "lining-nums",
        "oldstyle-nums",
        "proportional-nums",
        "tabular-nums",
        "diagonal-fractions",
        "stacked-fractions",
        "ordinal",
        "slashed-zero",
    ]
    .contains(&lower.as_str())
    {
        return Some("font-variant-numeric");
    }
    if [
        "jis78",
        "jis83",
        "jis90",
        "jis04",
        "simplified",
        "traditional",
        "full-width",
        "proportional-width",
        "ruby",
    ]
    .contains(&lower.as_str())
    {
        return Some("font-variant-east-asian");
    }
    if matches!(lower.as_str(), "sub" | "super") {
        return Some("font-variant-position");
    }
    if matches!(lower.as_str(), "text" | "emoji" | "unicode") {
        return Some("font-variant-emoji");
    }
    None
}

pub(super) fn parse_font_variant(raw: &str) -> Option<Vec<(&'static str, String)>> {
    const LONGHANDS: [&str; 7] = [
        "font-variant-ligatures",
        "font-variant-caps",
        "font-variant-alternates",
        "font-variant-numeric",
        "font-variant-east-asian",
        "font-variant-position",
        "font-variant-emoji",
    ];
    let words = css_words(raw.trim());
    if words.is_empty() {
        return None;
    }
    if words.len() == 1 && words[0].eq_ignore_ascii_case("normal") {
        return Some(
            LONGHANDS
                .iter()
                .map(|property| (*property, "normal".to_owned()))
                .collect(),
        );
    }
    if words.len() == 1 && words[0].eq_ignore_ascii_case("none") {
        return Some(
            LONGHANDS
                .iter()
                .map(|property| {
                    (
                        *property,
                        if *property == "font-variant-ligatures" {
                            "none".to_owned()
                        } else {
                            "normal".to_owned()
                        },
                    )
                })
                .collect(),
        );
    }
    let mut groups: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for word in words {
        let category = font_variant_token_category(word)?;
        groups.entry(category).or_default().push(word);
    }
    let mut out = Vec::new();
    for property in LONGHANDS {
        let value = groups
            .get(property)
            .map(|tokens| tokens.join(" "))
            .unwrap_or_else(|| "normal".to_owned());
        if groups.contains_key(property) {
            let parsed = declaration(property, &value)?;
            if matches!(parsed.1, m::StyleValue::Unresolved { .. }) {
                // When one component cannot even be decomposed locally, keep the whole
                // shorthand unresolved instead of accidentally applying only part of it.
                // Valid but font-dependent alternates use the same conservative path.
                return None;
            }
        }
        out.push((property, value));
    }
    Some(out)
}
