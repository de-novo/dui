//! Box and text shadows.

use super::list::split_top_level;
use super::model_length;
use super::vars::split_var_inner;
use crate::css_text::unquoted_words;
use crate::value::alpha_mix;
use dui_core::source_model as m;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};
use std::collections::BTreeMap;

/// Resolve variables inside a box-shadow value. Tailwind-style custom properties set to the
/// CSS-wide `initial` keyword are absent for this purpose when a var() fallback exists: an
/// unregistered custom property has no usable initial value, and registered defaults that do
/// exist are already present as ordinary declarations in the bundled reset.
pub fn resolve_shadow_vars(
    raw: &str,
    vars: &BTreeMap<&str, Option<&str>>,
    depth: usize,
) -> Option<String> {
    if depth >= 8 {
        return None;
    }
    let mut out = String::new();
    let mut pos = 0usize;
    let mut quote = None;
    let mut escaped = false;
    while pos < raw.len() {
        let c = raw[pos..].chars().next()?;
        if let Some(mark) = quote {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == mark {
                quote = None;
            }
            pos += c.len_utf8();
            continue;
        }
        if raw[pos..].starts_with("var(") {
            let inner_start = pos + 4;
            let mut cursor = inner_start;
            let mut nesting = 1usize;
            let mut inner_quote = None;
            let mut inner_escaped = false;
            let mut end = None;
            while cursor < raw.len() {
                let inner = raw[cursor..].chars().next()?;
                if inner_escaped {
                    inner_escaped = false;
                } else if inner == '\\' {
                    inner_escaped = true;
                } else if let Some(mark) = inner_quote {
                    if inner == mark {
                        inner_quote = None;
                    }
                } else {
                    match inner {
                        '"' | '\'' => inner_quote = Some(inner),
                        '(' => nesting += 1,
                        ')' => {
                            nesting = nesting.saturating_sub(1);
                            if nesting == 0 {
                                end = Some(cursor);
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                cursor += inner.len_utf8();
            }
            let end = end?;
            let (name, fallback) = split_var_inner(&raw[inner_start..end])?;
            let replacement = match vars.get(name) {
                Some(Some(value)) if value.eq_ignore_ascii_case("initial") => fallback?,
                Some(Some(value)) => value,
                Some(None) => return None,
                None => fallback?,
            };
            out.push_str(&resolve_shadow_vars(replacement, vars, depth + 1)?);
            pos = end + 1;
            continue;
        }
        if c == '"' || c == '\'' {
            quote = Some(c);
        }
        out.push(c);
        pos += c.len_utf8();
    }
    (quote.is_none()).then_some(out)
}

pub fn shadow_color(raw: &str, vars: &BTreeMap<&str, Option<&str>>) -> Option<String> {
    if raw.eq_ignore_ascii_case("currentcolor") {
        return Some("currentcolor".into());
    }
    if raw.eq_ignore_ascii_case("transparent") {
        return Some("#00000000".into());
    }
    let parsed = if raw.starts_with("color-mix(") {
        alpha_mix(raw, vars)
    } else {
        crate::value::color(raw)
    }?;
    let V::Color { value, .. } = parsed else {
        return None;
    };
    Some(value)
}

pub fn shadow_length(raw: &str, vars: &BTreeMap<&str, Option<&str>>) -> Option<m::Length> {
    let value = model_length(P::ShadowX, raw, vars)?;
    let V::Length { value, unit } = value else {
        return None;
    };
    (unit != m::LengthUnit::Percent && value.is_finite()).then_some(m::Length { value, unit })
}

/// A length of a text shadow, which has no base for a percentage.
fn shadow_offset(raw: &str) -> Option<m::LengthSum> {
    crate::length_sum::length(raw).filter(|length| !crate::length_sum::has_percentage(length))
}

pub fn canonical_length(length: m::Length) -> String {
    let mut number = format!("{:.6}", length.value);
    while number.contains('.') && number.ends_with('0') {
        number.pop();
    }
    if number.ends_with('.') {
        number.pop();
    }
    if number == "-0" {
        number = "0".into();
    }
    let unit = match length.unit {
        m::LengthUnit::Px => "px",
        m::LengthUnit::Rem => "rem",
        m::LengthUnit::Em => "em",
        m::LengthUnit::Ch => "ch",
        m::LengthUnit::Ex => "ex",
        m::LengthUnit::Cap => "cap",
        m::LengthUnit::Ic => "ic",
        m::LengthUnit::Lh => "lh",
        m::LengthUnit::Rlh => "rlh",
        m::LengthUnit::Rex => "rex",
        m::LengthUnit::Rch => "rch",
        m::LengthUnit::Rcap => "rcap",
        m::LengthUnit::Ric => "ric",
        m::LengthUnit::Pt => "pt",
        m::LengthUnit::Dp => "px",
        m::LengthUnit::Vw => "vw",
        m::LengthUnit::Vh => "vh",
        m::LengthUnit::Svw => "svw",
        m::LengthUnit::Svh => "svh",
        m::LengthUnit::Lvw => "lvw",
        m::LengthUnit::Lvh => "lvh",
        m::LengthUnit::Dvw => "dvw",
        m::LengthUnit::Dvh => "dvh",
        m::LengthUnit::Vmin => "vmin",
        m::LengthUnit::Vmax => "vmax",
        m::LengthUnit::Cqw => "cqw",
        m::LengthUnit::Cqh => "cqh",
        m::LengthUnit::Cqi => "cqi",
        m::LengthUnit::Cqb => "cqb",
        m::LengthUnit::Cqmin => "cqmin",
        m::LengthUnit::Cqmax => "cqmax",
        m::LengthUnit::Percent => "%",
        m::LengthUnit::Sp => "sp",
    };
    number + unit
}

/// CSS Text Decoration 3 §4. Colors may precede or follow the contiguous
/// length group. Keep the whole winner unresolved if any layer is uncertain.
pub fn text_shadow(raw: &str) -> Option<V> {
    let raw = raw.trim();
    // A standalone model declaration cannot carry a CSS-wide cascade token.
    // The full cascade preserves these keywords before this conversion.
    if raw.eq_ignore_ascii_case("none") || raw.eq_ignore_ascii_case("initial") {
        return Some(V::TextShadows { layers: Vec::new() });
    }
    if raw.eq_ignore_ascii_case("inherit") || raw.eq_ignore_ascii_case("unset") {
        return Some(V::Keyword {
            value: "inherit".into(),
        });
    }
    let items = split_top_level(raw, ',')?;
    if items.is_empty() || items.len() > m::MAX_TEXT_SHADOWS {
        return None;
    }
    let vars = BTreeMap::new();
    let mut layers = Vec::with_capacity(items.len());
    // CSS lists the top layer first. The model stores painter order.
    for item in items.into_iter().rev() {
        let words = unquoted_words(item);
        let mut lengths = words.as_slice();
        let color = if let Some(first) = shadow_color(lengths.first()?, &vars) {
            lengths = &lengths[1..];
            Some(first)
        } else if let Some(last) = shadow_color(lengths.last()?, &vars) {
            lengths = &lengths[..lengths.len() - 1];
            Some(last)
        } else {
            None
        };
        let [x, y, rest @ ..] = lengths else {
            return None;
        };
        let blur = match rest {
            [] => m::LengthSum::px(0.0),
            [token] => {
                let radius = shadow_offset(token)?;
                match radius.single() {
                    Some(length) if length.value < 0.0 => {
                        if !crate::math::complete_math_function_value(token) {
                            return None;
                        }
                        m::LengthSum::px(0.0)
                    }
                    _ => radius,
                }
            }
            _ => return None,
        };
        layers.push(m::TextShadowLayer {
            x: shadow_offset(x)?,
            y: shadow_offset(y)?,
            blur,
            color: color.filter(|c| c != "currentcolor"),
        });
    }
    Some(V::TextShadows { layers })
}

/// Parse the complete CSS box-shadow list after resolving custom properties. Unknown grammar
/// makes the whole property unresolved; dropping a layer or guessing a color would invent pixels.
pub fn parse_box_shadow(raw: &str, vars: &BTreeMap<&str, Option<&str>>) -> Option<String> {
    let resolved = resolve_shadow_vars(raw, vars, 0)?;
    let resolved = resolved.trim();
    if resolved.eq_ignore_ascii_case("none") {
        return Some("none".into());
    }
    let layers = split_top_level(resolved, ',')?;
    if layers.is_empty() || layers.len() > 32 || layers.iter().any(|layer| layer.is_empty()) {
        return None;
    }
    let mut serialized = Vec::new();
    for layer in layers {
        let mut inset = false;
        let mut color = None;
        let mut lengths = Vec::new();
        for token in unquoted_words(layer) {
            if token.eq_ignore_ascii_case("inset") && !inset {
                inset = true;
                continue;
            }
            if color.is_none()
                && lengths.len() < 2
                && let Some(parsed) = shadow_color(token, vars)
            {
                color = Some(parsed);
                continue;
            }
            if color.is_none()
                && !token
                    .bytes()
                    .next()
                    .is_some_and(|b| b.is_ascii_digit() || b == b'-' || b == b'+')
                && let Some(parsed) = shadow_color(token, vars)
            {
                color = Some(parsed);
                continue;
            }
            lengths.push(shadow_length(token, vars)?);
        }
        if !(2..=4).contains(&lengths.len()) {
            return None;
        }
        while lengths.len() < 4 {
            lengths.push(m::Length {
                value: 0.,
                unit: m::LengthUnit::Px,
            });
        }
        if lengths[2].value < 0. {
            return None;
        }
        if lengths[3].value == 0. && lengths[2].value == 0. {
            lengths.truncate(2);
        } else if lengths[3].value == 0. {
            lengths.truncate(3);
        }
        let mut parts = Vec::new();
        if inset {
            parts.push("inset".into());
        }
        parts.extend(lengths.into_iter().map(canonical_length));
        if let Some(color) = color {
            parts.push(color);
        }
        serialized.push(parts.join(" "));
    }
    Some(serialized.join(", "))
}
