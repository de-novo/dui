//! Font features, variations and the `font-variant` longhands.

use crate::css_text::{css_wide_keyword, split_top_level_commas};
use dui_core::source_model as m;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

pub const FONT_SHAPING_PENDING_REASON: &str =
    "font shaping input requires cascade-time union resolution";

/// Model placeholders used to carry web font-shaping inputs from element-attached
/// script style objects into expansion. They are extraction evidence only: expansion
/// removes them before composing the union values.
pub fn font_shaping_inline_properties(css_property: &str) -> Option<Vec<P>> {
    let feature = matches!(
        css_property,
        "font"
            | "font-feature-settings"
            | "font-kerning"
            | "font-variant"
            | "font-variant-alternates"
            | "font-variant-caps"
            | "font-variant-east-asian"
            | "font-variant-emoji"
            | "font-variant-ligatures"
            | "font-variant-numeric"
            | "font-variant-position"
    );
    let axes = matches!(
        css_property,
        "font" | "font-optical-sizing" | "font-stretch" | "font-variation-settings" | "font-width"
    );
    if !feature && !axes {
        return None;
    }
    let mut out = Vec::new();
    if feature {
        out.push(P::FontFeatures);
    }
    if axes {
        out.push(P::FontVariationAxes);
    }
    Some(out)
}

fn split_whitespace_respecting_functions_and_strings(text: &str) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, character) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if character == mark {
                quote = None;
            }
            continue;
        }
        match character {
            '"' | '\'' => quote = Some(character),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.checked_sub(1)?,
            character if character.is_whitespace() && depth == 0 => {
                if let Some(from) = start.take() {
                    out.push(&text[from..index]);
                }
            }
            _ => {}
        }
        if !character.is_whitespace() && start.is_none() {
            start = Some(index);
        }
    }
    if depth != 0 || quote.is_some() {
        return None;
    }
    if let Some(from) = start {
        out.push(&text[from..]);
    }
    Some(out)
}

fn css_string_contents(token: &str) -> Option<String> {
    let mut chars = token.char_indices();
    let (_, quote @ ('"' | '\'')) = chars.next()? else {
        return None;
    };
    let content_start = quote.len_utf8();
    let mut end = None;
    let mut escaped = false;
    for (index, character) in token.char_indices().skip(1) {
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' {
            escaped = true;
            continue;
        }
        if matches!(character, '\n' | '\r' | '\x0c') {
            return None;
        }
        if character == quote {
            if index != token.len() - 1 {
                return None;
            }
            end = Some(index);
        }
    }
    let end = end?;
    (end >= content_start).then(|| crate::syntax::unescape_css(&token[content_start..end]))
}

fn opentype_tag(token: &str) -> Option<String> {
    let tag = css_string_contents(token)?;
    (tag.len() == 4 && tag.bytes().all(|byte| matches!(byte, 0x20..=0x7e))).then_some(tag)
}

pub(super) fn feature_map(entries: &[(&str, u32)]) -> V {
    let mut settings = entries
        .iter()
        .map(|(tag, value)| m::FontFeatureSetting {
            tag: (*tag).into(),
            value: *value,
        })
        .collect::<Vec<_>>();
    settings.sort_by(|left, right| left.tag.cmp(&right.tag));
    V::FontFeatures { settings }
}

fn unsupported_font_value(raw: &str, property: &str) -> V {
    V::Unresolved {
        text: raw.into(),
        reason: format!("Unsupported {property} value"),
        refinement: None,
    }
}

pub(super) fn font_feature_settings_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    if raw.trim().eq_ignore_ascii_case("normal") {
        return V::Keyword {
            value: "normal".into(),
        };
    }
    let Some(items) = split_top_level_commas(raw) else {
        return unsupported_font_value(raw, "font-feature-settings");
    };
    let mut settings: Vec<m::FontFeatureSetting> = Vec::new();
    let mut valid = !items.is_empty();
    for item in items {
        let Some(parts) = split_whitespace_respecting_functions_and_strings(item) else {
            valid = false;
            break;
        };
        let [tag, value @ ..] = parts.as_slice() else {
            valid = false;
            break;
        };
        if value.len() > 1 {
            valid = false;
            break;
        }
        let Some(tag) = opentype_tag(tag) else {
            valid = false;
            break;
        };
        let value = match value.first().map(|value| value.to_ascii_lowercase()) {
            None => Some(1),
            Some(value) if value == "on" => Some(1),
            Some(value) if value == "off" => Some(0),
            Some(value) => value.parse::<u32>().ok(),
        };
        let Some(value) = value else {
            valid = false;
            break;
        };
        if let Some(index) = settings.iter().position(|setting| setting.tag == tag) {
            settings[index].value = value;
        } else {
            settings.push(m::FontFeatureSetting { tag, value });
        }
    }
    if !valid || settings.is_empty() {
        return unsupported_font_value(raw, "font-feature-settings");
    }
    settings.sort_by(|left, right| left.tag.cmp(&right.tag));
    V::FontFeatures { settings }
}

fn number_or_calc(raw: &str) -> Option<f64> {
    if let Ok(value) = raw.trim().parse::<f64>()
        && value.is_finite()
    {
        return Some(value);
    }
    match crate::evaluation::calc_value(raw, &std::collections::BTreeMap::new()) {
        Some(crate::evaluation::CalcValue::Number(value)) if value.is_finite() => Some(value),
        _ => None,
    }
}

pub(super) fn font_variation_settings_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    if raw.trim().eq_ignore_ascii_case("normal") {
        return V::Keyword {
            value: "normal".into(),
        };
    }
    let Some(items) = split_top_level_commas(raw) else {
        return unsupported_font_value(raw, "font-variation-settings");
    };
    let mut axes: Vec<m::FontVariationAxis> = Vec::new();
    let mut valid = !items.is_empty();
    for item in items {
        let Some(parts) = split_whitespace_respecting_functions_and_strings(item) else {
            valid = false;
            break;
        };
        let [tag, value] = parts.as_slice() else {
            valid = false;
            break;
        };
        let (Some(tag), Some(value)) = (opentype_tag(tag), number_or_calc(value)) else {
            valid = false;
            break;
        };
        if let Some(index) = axes.iter().position(|axis| axis.tag == tag) {
            axes[index].value = value;
        } else {
            axes.push(m::FontVariationAxis {
                tag,
                value,
                origin: m::FontVariationAxisOrigin::Explicit,
            });
        }
    }
    if !valid || axes.is_empty() {
        return unsupported_font_value(raw, "font-variation-settings");
    }
    axes.sort_by(|left, right| left.tag.cmp(&right.tag));
    V::FontVariationAxes { axes }
}

pub(super) fn font_variant_ligatures_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let Some(tokens) = split_whitespace_respecting_functions_and_strings(raw) else {
        return unsupported_font_value(raw, "font-variant-ligatures");
    };
    let lower: Vec<String> = tokens
        .iter()
        .map(|token| token.to_ascii_lowercase())
        .collect();
    if lower == ["normal"] {
        return V::Keyword {
            value: "normal".into(),
        };
    }
    if lower == ["none"] {
        return feature_map(&[
            ("calt", 0),
            ("clig", 0),
            ("dlig", 0),
            ("hlig", 0),
            ("liga", 0),
        ]);
    }
    let mut entries = Vec::new();
    let mut groups = 0u8;
    let mut valid = !lower.is_empty();
    for token in lower {
        let (group, tags, value): (u8, &[&str], u32) = match token.as_str() {
            "common-ligatures" => (1, &["liga", "clig"], 1),
            "no-common-ligatures" => (1, &["liga", "clig"], 0),
            "discretionary-ligatures" => (2, &["dlig"], 1),
            "no-discretionary-ligatures" => (2, &["dlig"], 0),
            "historical-ligatures" => (4, &["hlig"], 1),
            "no-historical-ligatures" => (4, &["hlig"], 0),
            "contextual" => (8, &["calt"], 1),
            "no-contextual" => (8, &["calt"], 0),
            _ => {
                valid = false;
                break;
            }
        };
        if groups & group != 0 {
            valid = false;
            break;
        }
        groups |= group;
        for tag in tags {
            entries.push((*tag, value));
        }
    }
    if !valid {
        unsupported_font_value(raw, "font-variant-ligatures")
    } else {
        feature_map(&entries)
    }
}

pub(super) fn font_variant_numeric_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let Some(tokens) = split_whitespace_respecting_functions_and_strings(raw) else {
        return unsupported_font_value(raw, "font-variant-numeric");
    };
    let lower: Vec<String> = tokens
        .iter()
        .map(|token| token.to_ascii_lowercase())
        .collect();
    if lower == ["normal"] {
        return V::Keyword {
            value: "normal".into(),
        };
    }
    let mut entries = Vec::new();
    let mut groups = 0u8;
    let mut valid = !lower.is_empty();
    for token in lower {
        let (group, tag): (u8, &str) = match token.as_str() {
            "lining-nums" => (1, "lnum"),
            "oldstyle-nums" => (1, "onum"),
            "proportional-nums" => (2, "pnum"),
            "tabular-nums" => (2, "tnum"),
            "diagonal-fractions" => (4, "frac"),
            "stacked-fractions" => (4, "afrc"),
            "ordinal" => (8, "ordn"),
            "slashed-zero" => (16, "zero"),
            _ => {
                valid = false;
                break;
            }
        };
        if groups & group != 0 {
            valid = false;
            break;
        }
        groups |= group;
        entries.push((tag, 1));
    }
    if !valid {
        unsupported_font_value(raw, "font-variant-numeric")
    } else {
        feature_map(&entries)
    }
}

pub(super) fn font_variant_east_asian_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let Some(tokens) = split_whitespace_respecting_functions_and_strings(raw) else {
        return unsupported_font_value(raw, "font-variant-east-asian");
    };
    let lower: Vec<String> = tokens
        .iter()
        .map(|token| token.to_ascii_lowercase())
        .collect();
    if lower == ["normal"] {
        return V::Keyword {
            value: "normal".into(),
        };
    }
    let mut entries = Vec::new();
    let mut groups = 0u8;
    let mut valid = !lower.is_empty();
    for token in lower {
        let (group, tag): (u8, &str) = match token.as_str() {
            "jis78" => (1, "jp78"),
            "jis83" => (1, "jp83"),
            "jis90" => (1, "jp90"),
            "jis04" => (1, "jp04"),
            "simplified" => (1, "smpl"),
            "traditional" => (1, "trad"),
            "full-width" => (2, "fwid"),
            "proportional-width" => (2, "pwid"),
            "ruby" => (4, "ruby"),
            _ => {
                valid = false;
                break;
            }
        };
        if groups & group != 0 {
            valid = false;
            break;
        }
        groups |= group;
        entries.push((tag, 1));
    }
    if !valid {
        unsupported_font_value(raw, "font-variant-east-asian")
    } else {
        feature_map(&entries)
    }
}

pub(super) fn font_variant_alternates_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("normal") {
        return V::Keyword {
            value: "normal".into(),
        };
    }
    if trimmed.eq_ignore_ascii_case("historical-forms") {
        return feature_map(&[("hist", 1)]);
    }
    let valid_function_list = split_whitespace_respecting_functions_and_strings(trimmed)
        .is_some_and(|tokens| {
            !tokens.is_empty()
                && tokens.iter().all(|token| {
                    let lower = token.to_ascii_lowercase();
                    lower == "historical-forms"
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
                })
        });
    if valid_function_list {
        return V::Unresolved {
            text: raw.into(),
            reason: "font-variant-alternates font-specific feature-value names require @font-feature-values resolution".into(),
            refinement: None,
        };
    }
    unsupported_font_value(raw, "font-variant-alternates")
}

pub(super) fn font_width_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    let percent = match lower.as_str() {
        "ultra-condensed" => Some(50.0),
        "extra-condensed" => Some(62.5),
        "condensed" => Some(75.0),
        "semi-condensed" => Some(87.5),
        "normal" => Some(100.0),
        "semi-expanded" => Some(112.5),
        "expanded" => Some(125.0),
        "extra-expanded" => Some(150.0),
        "ultra-expanded" => Some(200.0),
        _ => lower
            .strip_suffix('%')
            .and_then(|number| number.parse::<f64>().ok())
            .filter(|value| value.is_finite() && *value >= 0.0),
    };
    let Some(value) = percent else {
        return unsupported_font_value(raw, "font-width");
    };
    V::FontVariationAxes {
        axes: vec![m::FontVariationAxis {
            tag: "wdth".into(),
            value,
            origin: m::FontVariationAxisOrigin::FontMatching,
        }],
    }
}

pub(super) fn simple_font_keyword_value(raw: &str, property: &str, values: &[&str]) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let lower = raw.trim().to_ascii_lowercase();
    if values.iter().any(|value| *value == lower) {
        V::Keyword { value: lower }
    } else {
        unsupported_font_value(raw, property)
    }
}

pub(super) fn declaration(name: &str, raw: &str) -> Option<(P, Option<V>)> {
    Some(match name {
        "font-feature-settings" => (P::FontFeatures, Some(font_feature_settings_value(raw))),
        "font-variation-settings" => (
            P::FontVariationAxes,
            Some(font_variation_settings_value(raw)),
        ),
        "font-variant-ligatures" => (P::FontFeatures, Some(font_variant_ligatures_value(raw))),
        "font-variant-numeric" => (P::FontFeatures, Some(font_variant_numeric_value(raw))),
        "font-variant-east-asian" => (P::FontFeatures, Some(font_variant_east_asian_value(raw))),
        "font-variant-alternates" => (P::FontFeatures, Some(font_variant_alternates_value(raw))),
        "font-width" | "font-stretch" => (P::FontVariationAxes, Some(font_width_value(raw))),
        "font-variant-caps" => (
            P::FontFeatures,
            Some(
                match simple_font_keyword_value(
                    raw,
                    "font-variant-caps",
                    &[
                        "normal",
                        "small-caps",
                        "all-small-caps",
                        "petite-caps",
                        "all-petite-caps",
                        "unicase",
                        "titling-caps",
                    ],
                ) {
                    V::Keyword { ref value } => match value.as_str() {
                        "small-caps" => feature_map(&[("smcp", 1)]),
                        "all-small-caps" => feature_map(&[("c2sc", 1), ("smcp", 1)]),
                        "petite-caps" => feature_map(&[("pcap", 1)]),
                        "all-petite-caps" => feature_map(&[("c2pc", 1), ("pcap", 1)]),
                        "unicase" => feature_map(&[("unic", 1)]),
                        "titling-caps" => feature_map(&[("titl", 1)]),
                        value => V::Keyword {
                            value: value.into(),
                        },
                    },
                    value => value,
                },
            ),
        ),
        "font-variant-position" => (
            P::FontFeatures,
            Some(
                match simple_font_keyword_value(
                    raw,
                    "font-variant-position",
                    &["normal", "sub", "super"],
                ) {
                    V::Keyword { ref value } => match value.as_str() {
                        "sub" => feature_map(&[("subs", 1)]),
                        "super" => feature_map(&[("sups", 1)]),
                        value => V::Keyword {
                            value: value.into(),
                        },
                    },
                    value => value,
                },
            ),
        ),
        "font-variant-emoji" => (
            P::FontFeatures,
            Some(simple_font_keyword_value(
                raw,
                "font-variant-emoji",
                &["normal", "text", "emoji", "unicode"],
            )),
        ),
        "font-kerning" => (
            P::FontFeatures,
            Some(simple_font_keyword_value(
                raw,
                "font-kerning",
                &["auto", "normal", "none"],
            )),
        ),
        "font-optical-sizing" => (
            P::FontVariationAxes,
            Some(simple_font_keyword_value(
                raw,
                "font-optical-sizing",
                &["auto", "none"],
            )),
        ),
        "font-weight" => (
            P::FontWeight,
            raw.parse::<f64>()
                .ok()
                .filter(|v| (1.0..=1000.0).contains(v))
                .map(|value| V::Number { value }),
        ),
        _ => return None,
    })
}
