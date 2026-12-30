//! The parts of `font` and `font-variant`.

use super::expansion::Expansion;
use super::targets::shorthand_targets;
use crate::css_text::css_words;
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

/// The optional words before the size: style, caps, weight and width in any order.
#[derive(Default)]
struct FontPrefix<'a> {
    style: Option<String>,
    variant_caps: Option<&'a str>,
    weight: Option<&'a str>,
    width: Option<&'a str>,
}

impl<'a> FontPrefix<'a> {
    /// The prefix and the index of the size word.
    fn read(words: &[&'a str]) -> Option<(Self, usize)> {
        let mut out = Self::default();
        let mut index = 0usize;
        while let Some(word) = words.get(index).copied() {
            if font_size_word(word) {
                return Some((out, index));
            }
            let lower = word.to_ascii_lowercase();
            let repeated = match lower.as_str() {
                "italic" => out.style.replace(lower).is_some(),
                "oblique" => {
                    let style = if let Some(angle) =
                        words.get(index + 1).filter(|word| is_oblique_angle(word))
                    {
                        index += 1;
                        format!("{lower} {angle}")
                    } else {
                        lower
                    };
                    out.style.replace(style).is_some()
                }
                "small-caps" => out.variant_caps.replace(word).is_some(),
                "ultra-condensed" | "extra-condensed" | "condensed" | "semi-condensed"
                | "semi-expanded" | "expanded" | "extra-expanded" | "ultra-expanded" => {
                    out.width.replace(word).is_some()
                }
                // `normal` is legal for several optional prefix longhands. All of those
                // initial values are `normal`, so the shorthand need not disambiguate it.
                "normal" => false,
                _ if is_font_weight(&lower) => out.weight.replace(word).is_some(),
                _ => return None,
            };
            if repeated {
                return None;
            }
            index += 1;
        }
        None
    }
}

fn is_oblique_angle(word: &str) -> bool {
    word.strip_suffix("deg")
        .and_then(|number| number.parse::<f64>().ok())
        .is_some_and(|degrees| (-90.0..=90.0).contains(&degrees))
}

fn is_font_weight(lower: &str) -> bool {
    matches!(lower, "bold" | "bolder" | "lighter")
        || lower
            .parse::<f64>()
            .is_ok_and(|number| (1.0..=1000.0).contains(&number))
}

/// The longhands that a `font` value writes itself. `None` for a system font and for a value
/// that does not fit.
pub fn parse_font(raw: &str) -> Option<Vec<(&'static str, String)>> {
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
    let (prefix, size_index) = FontPrefix::read(&words)?;
    let (size, mut line_height) = match words[size_index].split_once('/') {
        Some((_, line)) if line.is_empty() || line.contains('/') => return None,
        Some((size, line)) => (size, Some(line)),
        None => (words[size_index], None),
    };
    let mut family_start = size_index + 1;
    if line_height.is_none() && words.get(family_start) == Some(&"/") {
        line_height = words.get(family_start + 1).copied();
        family_start += 2;
    }
    if family_start >= words.len() || line_height == Some("") {
        return None;
    }
    let family = words[family_start..].join(" ");
    if family.is_empty() || family.ends_with(',') {
        return None;
    }
    let normal_or = |word: Option<&str>| word.unwrap_or("normal").to_owned();
    Some(vec![
        ("font-family", family),
        ("font-size", size.to_owned()),
        ("font-style", normal_or(prefix.style.as_deref())),
        ("font-variant-caps", normal_or(prefix.variant_caps)),
        ("font-weight", normal_or(prefix.weight)),
        ("font-width", normal_or(prefix.width)),
        ("line-height", normal_or(line_height)),
    ])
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

pub(super) fn expand_font(expansion: &mut Expansion<'_>) {
    let Some(parts) = parse_font(expansion.value) else {
        return expansion.fail(font_targets());
    };
    expansion.set_all(parts);
    // CSS Fonts 4 §3.1 resets every font sub-property not written by the
    // shorthand. The reset evidence stays for the properties this model
    // consumes; the font-language-override reset is not emitted because no
    // part of the pipeline can consume that property at any value: at its
    // initial value the entry only falsely degraded every font-shorthand
    // element as unmodeled, while a direct author declaration still surfaces
    // through the ordinary unmodeled-evidence path.
    for (property, initial) in [
        ("font-size-adjust", "none"),
        ("font-feature-settings", "normal"),
        ("font-kerning", "auto"),
        ("font-optical-sizing", "auto"),
        ("font-variant-alternates", "normal"),
        ("font-variant-east-asian", "normal"),
        ("font-variant-emoji", "normal"),
        ("font-variant-ligatures", "normal"),
        ("font-variant-numeric", "normal"),
        ("font-variant-position", "normal"),
        ("font-variation-settings", "normal"),
    ] {
        expansion.reset(property, initial);
    }
}

pub(super) fn expand_font_variant(name: &str, expansion: &mut Expansion<'_>) {
    match parse_font_variant(expansion.value) {
        Some(parts) => expansion.set_all(parts),
        None => expansion.fail_shorthand(name),
    }
}

/// `font` resets `font-language-override` per CSS Fonts 4 §3.1, but no part of the
/// pipeline can consume that property at any value: emitting its undecomposed entry
/// only falsely degraded every element whose font shorthand cannot be expanded
/// locally. A direct author declaration still surfaces through the ordinary
/// unmodeled-evidence path.
pub(super) fn font_targets() -> impl Iterator<Item = &'static str> {
    shorthand_targets("font")
        .unwrap_or_default()
        .into_iter()
        .filter(|property| *property != "font-language-override")
}
