//! Bounded CSS cascade-environment and value evaluation primitives.

use crate::properties::{alpha_mix, css_words};
use dui_core::source_model::{self as m, StyleProperty as P, StyleValue as V};
use std::collections::BTreeMap;

// Resolve a single pixel width constraint. Other media conditions keep their uncertainty.
pub fn width_query(raw: &str, width: u32) -> Option<bool> {
    // Minifiers also emit strict ranges as the negation of an inclusive range.
    let raw = raw.trim();
    let (query, negate) = raw
        .strip_prefix("not all and ")
        .map_or((raw, false), |q| (q.trim(), true));
    let feature = query.strip_prefix('(')?.strip_suffix(')')?.trim();
    let (op, length) = if let Some((name, length)) = feature.split_once(':') {
        let op = match name.trim() {
            "min-width" => ">=",
            "max-width" => "<=",
            "width" => "=",
            _ => return None,
        };
        (op, length)
    } else {
        let range = feature.strip_prefix("width")?.trim_start();
        [">=", "<=", ">", "<", "="]
            .into_iter()
            .find_map(|op| Some((op, range.strip_prefix(op)?)))?
    };
    let length = length.trim();
    let scale = if length.ends_with("rem") || length.ends_with("em") {
        16.
    } else {
        1.
    };
    let threshold = length
        .strip_suffix("px")
        .or_else(|| length.strip_suffix("rem"))
        .or_else(|| length.strip_suffix("em"))
        .or_else(|| (length == "0").then_some(length))?
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.)?
        * scale;
    let width = f64::from(width);
    let matched = match op {
        ">=" => width >= threshold,
        "<=" => width <= threshold,
        ">" => width > threshold,
        "<" => width < threshold,
        _ => width == threshold,
    };
    Some(matched != negate)
}

pub fn merge_width_condition(base: Option<&m::Condition>, next: m::Condition) -> m::Condition {
    let mut out = base.cloned().unwrap_or(m::Condition {
        min_width: None,
        max_width: None,
        interaction: None,
        color_scheme: None,
        expr: None,
        equals: None,
        highlight: None,
    });
    if let Some(width) = next.min_width {
        out.min_width = Some(match out.min_width {
            Some(current) if current.value >= width.value => current,
            _ => width,
        });
    }
    if let Some(width) = next.max_width {
        out.max_width = Some(match out.max_width {
            Some(current) if current.value <= width.value => current,
            _ => width,
        });
    }
    if out.color_scheme.is_none() {
        out.color_scheme = next.color_scheme;
    }
    out
}

pub fn color_scheme_condition(raw: &str) -> Option<m::Condition> {
    let feature = raw.trim().strip_prefix('(')?.strip_suffix(')')?.trim();
    let (name, value) = feature.split_once(':')?;
    if name.trim() != "prefers-color-scheme" {
        return None;
    }
    let color_scheme = match value.trim() {
        "dark" => m::ColorScheme::Dark,
        "light" => m::ColorScheme::Light,
        _ => return None,
    };
    Some(m::Condition {
        min_width: None,
        max_width: None,
        interaction: None,
        color_scheme: Some(color_scheme),
        expr: None,
        equals: None,
        highlight: None,
    })
}

/// Parse a width-only media feature into the model's viewport condition. Unsupported logic stays
/// uncertain; units remain symbolic so the renderer evaluates them against each logical card.
pub fn width_condition(raw: &str) -> Option<m::Condition> {
    let raw = raw.trim();
    if raw.starts_with("not all and ") {
        return None;
    }
    let feature = raw.strip_prefix('(')?.strip_suffix(')')?.trim();
    let mut min_width = None;
    let mut max_width = None;
    if let Some((name, value)) = feature.split_once(':') {
        let V::Length { value, unit } = crate::value::length(value.trim())? else {
            return None;
        };
        if value < 0.
            || !matches!(
                unit,
                m::LengthUnit::Px | m::LengthUnit::Rem | m::LengthUnit::Em
            )
        {
            return None;
        }
        let width = Some(m::Length { value, unit });
        (min_width, max_width) = match name.trim() {
            "min-width" => (width, None),
            "max-width" => (None, width),
            _ => return None,
        };
    } else {
        let range = feature.strip_prefix("width")?;
        let range = range.trim_start();
        let (op, raw_length) = [">=", "<=", ">", "<", "="]
            .into_iter()
            .find_map(|op| Some((op, range.strip_prefix(op)?)))?;
        let V::Length { mut value, unit } = crate::value::length(raw_length.trim())? else {
            return None;
        };
        if value < 0.
            || !matches!(
                unit,
                m::LengthUnit::Px | m::LengthUnit::Rem | m::LengthUnit::Em
            )
        {
            return None;
        }
        // v1 has inclusive width bounds only. Move strict bounds by the least representable
        // epsilon; this preserves integer CSS-pixel boundary behavior such as 767/768/769
        // while keeping the uncertainty-first representation for unknown widths.
        match op {
            ">=" => min_width = Some(m::Length { value, unit }),
            "<=" => max_width = Some(m::Length { value, unit }),
            ">" => {
                value = value.next_up();
                min_width = Some(m::Length { value, unit });
            }
            "<" => {
                value = value.next_down();
                max_width = Some(m::Length { value, unit });
            }
            "=" => {
                min_width = Some(m::Length { value, unit });
                max_width = Some(m::Length { value, unit });
            }
            _ => return None,
        }
    }
    Some(m::Condition {
        min_width,
        max_width,
        interaction: None,
        color_scheme: None,
        expr: None,
        equals: None,
        highlight: None,
    })
}

pub fn split_var_inner(inner: &str) -> Option<(&str, Option<&str>)> {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, c) in inner.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                return Some((inner[..index].trim(), Some(inner[index + 1..].trim())));
            }
            _ => {}
        }
    }
    (quote.is_none()).then_some((inner.trim(), None))
}

pub fn split_var_argument(raw: &str) -> Option<(&str, Option<&str>)> {
    let inner = raw.strip_prefix("var(")?.strip_suffix(')')?;
    split_var_inner(inner)
}

/// Resolve one whole var() reference. A fallback is used only when the custom property is
/// proven absent or reset to an unusable `initial` value. An uncertain cascade never falls back:
/// whether the property exists is exactly what could not be proven.
pub fn resolved_var<'a>(
    raw: &'a str,
    vars: &BTreeMap<&'a str, Option<&'a str>>,
    depth: usize,
) -> Option<&'a str> {
    if depth >= 8 {
        return None;
    }
    let (name, fallback) = split_var_argument(raw)?;
    match vars.get(name) {
        Some(Some(value)) => {
            if value.eq_ignore_ascii_case("initial") {
                let fallback = fallback?;
                return if fallback.starts_with("var(") {
                    resolved_var(fallback, vars, depth + 1)
                } else {
                    Some(fallback)
                };
            }
            // Theme variables commonly alias another variable (`--default-font-family:
            // var(--font-sans)`). Follow that chain; a cycle or unknown link stays unresolved.
            if value.starts_with("var(") {
                resolved_var(value, vars, depth + 1)
            } else {
                Some(value)
            }
        }
        Some(None) => None,
        None => {
            let fallback = fallback?;
            if fallback.starts_with("var(") {
                resolved_var(fallback, vars, depth + 1)
            } else {
                Some(fallback)
            }
        }
    }
}

pub fn resolved_value_text<'a>(raw: &'a str, vars: &BTreeMap<&'a str, Option<&'a str>>) -> &'a str {
    if raw.starts_with("var(") {
        resolved_var(raw, vars, 0).unwrap_or(raw)
    } else {
        raw
    }
}

pub enum EmbeddedVarResolution {
    Value(String),
    Missing,
    Unknown,
}

pub fn resolve_embedded_var_parts(
    raw: &str,
    vars: &BTreeMap<&str, Option<&str>>,
    depth: usize,
) -> EmbeddedVarResolution {
    if depth >= 8 {
        return EmbeddedVarResolution::Unknown;
    }
    let mut out = String::new();
    let mut pos = 0usize;
    let mut quote = None;
    let mut escaped = false;
    while pos < raw.len() {
        let Some(c) = raw[pos..].chars().next() else {
            break;
        };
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
                let Some(inner) = raw[cursor..].chars().next() else {
                    break;
                };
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
            let Some(end) = end else {
                return EmbeddedVarResolution::Unknown;
            };
            let Some((name, fallback)) = split_var_inner(&raw[inner_start..end]) else {
                return EmbeddedVarResolution::Unknown;
            };
            let state = match vars.get(name) {
                Some(Some(value)) if !value.eq_ignore_ascii_case("initial") => {
                    resolve_embedded_var_parts(value, vars, depth + 1)
                }
                Some(Some(_)) | None => EmbeddedVarResolution::Missing,
                Some(None) => EmbeddedVarResolution::Unknown,
            };
            let resolved = match state {
                EmbeddedVarResolution::Value(value) => EmbeddedVarResolution::Value(value),
                EmbeddedVarResolution::Unknown => EmbeddedVarResolution::Unknown,
                EmbeddedVarResolution::Missing => {
                    if let Some(fallback) = fallback {
                        resolve_embedded_var_parts(fallback, vars, depth + 1)
                    } else {
                        EmbeddedVarResolution::Missing
                    }
                }
            };
            match resolved {
                EmbeddedVarResolution::Value(replacement) => out.push_str(&replacement),
                EmbeddedVarResolution::Missing => return EmbeddedVarResolution::Missing,
                EmbeddedVarResolution::Unknown => return EmbeddedVarResolution::Unknown,
            }
            pos = end + 1;
            continue;
        }
        if c == '"' || c == '\'' {
            quote = Some(c);
        }
        out.push(c);
        pos += c.len_utf8();
    }
    if quote.is_some() {
        EmbeddedVarResolution::Unknown
    } else {
        EmbeddedVarResolution::Value(out)
    }
}

pub fn resolve_embedded_vars(
    raw: &str,
    vars: &BTreeMap<&str, Option<&str>>,
    depth: usize,
) -> Option<String> {
    match resolve_embedded_var_parts(raw, vars, depth) {
        EmbeddedVarResolution::Value(value) => Some(value),
        EmbeddedVarResolution::Missing | EmbeddedVarResolution::Unknown => None,
    }
}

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

pub fn split_top_level(raw: &str, delimiter: char) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, c) in raw.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            c if c == delimiter && depth == 0 => {
                out.push(raw[start..index].trim());
                start = index + c.len_utf8();
            }
            _ => {}
        }
    }
    if quote.is_some() || depth != 0 {
        return None;
    }
    out.push(raw[start..].trim());
    Some(out)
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
        let words = css_words(item);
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
        for token in css_words(layer) {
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

pub fn valid_font_family(part: &str) -> bool {
    let part = part.trim();
    if part.is_empty() {
        return false;
    }
    let mut chars = part.char_indices();
    let Some((_, mark @ ('"' | '\''))) = chars.next() else {
        return !part.chars().any(|c| {
            c.is_control() || matches!(c, ',' | ';' | '{' | '}' | '(' | ')' | '"' | '\'')
        });
    };
    let mut escaped = false;
    for (index, c) in chars {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == mark {
            return part[index + c.len_utf8()..].trim().is_empty();
        }
    }
    false
}

pub fn valid_font_family_list(raw: &str) -> bool {
    let mut parts = 0usize;
    let mut start = 0usize;
    let mut quote = None;
    let mut escaped = false;
    let mut valid = true;
    for (index, c) in raw.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            ',' => {
                parts += 1;
                valid = valid && valid_font_family(&raw[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    quote.is_none() && valid && valid_font_family(&raw[start..]) && parts + 1 > 0
}

pub struct FontShorthand<'a> {
    pub size: &'a str,
    pub line_height: Option<&'a str>,
    pub family: &'a str,
    pub weight: Option<&'a str>,
}

pub fn font_size_token(raw: &str) -> bool {
    crate::value::numeric_length(raw).is_some()
        || matches!(
            raw,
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

pub fn font_weight_token(raw: &str) -> bool {
    matches!(raw, "normal" | "bold" | "bolder" | "lighter")
        || matches!(raw.parse::<u32>(), Ok(value) if (100..=900).contains(&value) && value % 100 == 0)
}

pub fn parse_font_shorthand(raw: &str) -> Option<FontShorthand<'_>> {
    let mut words = Vec::new();
    let mut offset = 0usize;
    for word in raw.split_ascii_whitespace() {
        let start = raw[offset..].find(word)? + offset;
        let end = start + word.len();
        words.push((word, start, end));
        offset = end;
    }
    for (index, (word, _, end)) in words.iter().enumerate() {
        let (size, line_height) = word.split_once('/').map_or((*word, None), |(size, line)| {
            (size, (!line.is_empty()).then_some(line))
        });
        if !font_size_token(size) {
            continue;
        }
        let family = raw[*end..].trim();
        if family.is_empty() || !valid_font_family_list(family) {
            return None;
        }
        // Style, variant and stretch keywords may precede the size. Weight is the
        // only one represented in the model; when omitted the shorthand resets it
        // to normal.
        let weight = words[..index]
            .iter()
            .rev()
            .find_map(|(word, _, _)| font_weight_token(word).then_some(*word));
        return Some(FontShorthand {
            size,
            line_height,
            family,
            weight,
        });
    }
    None
}

pub fn font_family_value(raw: &str, vars: &BTreeMap<&str, Option<&str>>) -> Option<V> {
    let resolved = resolve_embedded_vars(raw, vars, 0)?;
    let resolved = resolved.trim();
    valid_font_family_list(resolved).then(|| V::Keyword {
        value: resolved.into(),
    })
}

pub fn length_operand<'a>(
    raw: &'a str,
    vars: &BTreeMap<&'a str, Option<&'a str>>,
) -> Option<m::Length> {
    let raw = resolved_value_text(raw.trim(), vars);
    if raw.starts_with("calc(") {
        return calc_length(raw, vars);
    }
    crate::value::numeric_length(raw)
}

#[derive(Clone, Debug)]
pub enum CalcValue {
    Number(f64),
    Length(m::Length),
}

#[derive(Clone, Debug, PartialEq)]
pub enum CalcToken {
    Operand(String),
    Operator(char),
    Function(String),
    Open,
    Close,
    Comma,
}

pub fn calc_tokens(inner: &str) -> Option<Vec<CalcToken>> {
    let bytes = inner.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '(' {
            tokens.push(CalcToken::Open);
            i += 1;
            continue;
        }
        if c == ')' {
            tokens.push(CalcToken::Close);
            i += 1;
            continue;
        }
        if c == ',' {
            tokens.push(CalcToken::Comma);
            i += 1;
            continue;
        }
        if matches!(c, '+' | '-' | '*' | '/') {
            let unary_sign = matches!(c, '+' | '-')
                && i + 1 < bytes.len()
                && matches!(bytes[i + 1] as char, '0'..='9' | '.')
                && matches!(
                    tokens.last(),
                    None | Some(CalcToken::Operator(_) | CalcToken::Open | CalcToken::Comma)
                );
            if !unary_sign {
                tokens.push(CalcToken::Operator(c));
                i += 1;
                continue;
            }
        }
        if c.is_ascii_alphabetic() {
            let start = i;
            while i < bytes.len() && (bytes[i] as char).is_ascii_alphabetic() {
                i += 1;
            }
            let function = inner[start..i].to_ascii_lowercase();
            if !matches!(function.as_str(), "calc" | "min" | "max" | "clamp") {
                return None;
            }
            while i < bytes.len() && (bytes[i] as char).is_whitespace() {
                i += 1;
            }
            if bytes.get(i).copied() != Some(b'(') {
                return None;
            }
            tokens.push(CalcToken::Function(function));
            tokens.push(CalcToken::Open);
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || c == '.' || matches!(c, '+' | '-') {
            let start = i;
            if matches!(c, '+' | '-') {
                i += 1;
            }
            while i < bytes.len() {
                let c = bytes[i] as char;
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '%') {
                    i += 1;
                } else {
                    break;
                }
            }
            if start == i || (start + 1 == i && matches!(&inner[start..i], "+" | "-")) {
                return None;
            }
            tokens.push(CalcToken::Operand(inner[start..i].to_owned()));
            continue;
        }
        return None;
    }
    Some(tokens)
}

pub struct CalcParser<'a> {
    tokens: &'a [CalcToken],
    index: usize,
}

fn calc_function_value(function: &str, args: Vec<CalcValue>) -> Option<CalcValue> {
    if function == "calc" {
        return args.into_iter().next();
    }
    if function == "clamp" {
        return calc_clamp_value(args);
    }
    if args.is_empty() {
        return None;
    }
    let mut iter = args.into_iter();
    let first = iter.next()?;
    match first {
        CalcValue::Number(mut result) => {
            for value in iter {
                let CalcValue::Number(value) = value else {
                    return None;
                };
                result = match function {
                    "min" => result.min(value),
                    "max" => result.max(value),
                    _ => return None,
                };
            }
            result.is_finite().then_some(CalcValue::Number(result))
        }
        CalcValue::Length(mut result) => {
            for value in iter {
                let CalcValue::Length(mut value) = value else {
                    return None;
                };
                if !convert_length_unit(&mut result, &mut value) {
                    return None;
                }
                result.value = match function {
                    "min" => result.value.min(value.value),
                    "max" => result.value.max(value.value),
                    _ => return None,
                };
            }
            result
                .value
                .is_finite()
                .then_some(CalcValue::Length(result))
        }
    }
}

fn calc_clamp_value(mut args: Vec<CalcValue>) -> Option<CalcValue> {
    if args.len() != 3 {
        return None;
    }
    let max = args.pop()?;
    let preferred = args.pop()?;
    let min = args.pop()?;
    match (min, preferred, max) {
        (
            CalcValue::Length(mut min),
            CalcValue::Length(mut preferred),
            CalcValue::Length(mut max),
        ) => {
            if !convert_length_unit(&mut preferred, &mut min)
                || !convert_length_unit(&mut preferred, &mut max)
            {
                return None;
            }
            preferred.value = preferred.value.clamp(min.value, max.value);
            preferred
                .value
                .is_finite()
                .then_some(CalcValue::Length(preferred))
        }
        (CalcValue::Number(min), CalcValue::Number(preferred), CalcValue::Number(max)) => {
            let value = preferred.clamp(min, max);
            value.is_finite().then_some(CalcValue::Number(value))
        }
        _ => None,
    }
}

impl CalcParser<'_> {
    fn peek(&self) -> Option<&CalcToken> {
        self.tokens.get(self.index)
    }

    fn take_operator(&mut self, operators: &[char]) -> Option<char> {
        if let Some(CalcToken::Operator(operator)) = self.peek()
            && operators.contains(operator)
        {
            let operator = *operator;
            self.index += 1;
            return Some(operator);
        }
        None
    }

    fn expression(&mut self) -> Option<CalcValue> {
        let mut left = self.term()?;
        while let Some(operator) = self.take_operator(&['+', '-']) {
            let right = self.term()?;
            left = calc_add(left, right, operator)?;
        }
        Some(left)
    }

    fn term(&mut self) -> Option<CalcValue> {
        let mut left = self.factor()?;
        while let Some(operator) = self.take_operator(&['*', '/']) {
            let right = self.factor()?;
            left = calc_multiply_or_divide(left, right, operator)?;
        }
        Some(left)
    }

    fn factor(&mut self) -> Option<CalcValue> {
        match self.peek()? {
            CalcToken::Function(function) => {
                let function = function.clone();
                self.index += 1;
                if self.peek() != Some(&CalcToken::Open) {
                    return None;
                }
                self.index += 1;
                if function == "calc" {
                    let value = self.expression()?;
                    if self.peek() != Some(&CalcToken::Close) {
                        return None;
                    }
                    self.index += 1;
                    return Some(value);
                }
                let mut args = Vec::new();
                loop {
                    args.push(self.expression()?);
                    if self.peek() == Some(&CalcToken::Comma) {
                        self.index += 1;
                        continue;
                    }
                    if self.peek() == Some(&CalcToken::Close) {
                        self.index += 1;
                        break;
                    }
                    return None;
                }
                if function == "clamp" {
                    return calc_clamp_value(args);
                }
                calc_function_value(&function, args)
            }
            CalcToken::Operand(raw) => {
                let raw = raw.clone();
                self.index += 1;
                if let Some(length) = crate::value::numeric_length(&raw) {
                    return Some(CalcValue::Length(length));
                }
                raw.parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite())
                    .map(CalcValue::Number)
            }
            CalcToken::Open => {
                self.index += 1;
                let value = self.expression()?;
                if self.peek() != Some(&CalcToken::Close) {
                    return None;
                }
                self.index += 1;
                Some(value)
            }
            CalcToken::Operator(_) | CalcToken::Close | CalcToken::Comma => None,
        }
    }
}

pub fn convert_length_unit(left: &mut m::Length, right: &mut m::Length) -> bool {
    if left.unit == right.unit {
        return true;
    }
    use m::LengthUnit as U;
    match (left.unit, right.unit) {
        (U::Rem, U::Px) => right.value /= 16.,
        (U::Px, U::Rem) => right.value *= 16.,
        _ => return false,
    }
    right.unit = left.unit;
    true
}

pub fn calc_add(left: CalcValue, right: CalcValue, operator: char) -> Option<CalcValue> {
    match (left, right) {
        (CalcValue::Number(mut left), CalcValue::Number(right)) => {
            match operator {
                '+' => left += right,
                '-' => left -= right,
                _ => return None,
            }
            left.is_finite().then_some(CalcValue::Number(left))
        }
        (CalcValue::Length(mut left), CalcValue::Length(mut right)) => {
            if !convert_length_unit(&mut left, &mut right) {
                return None;
            }
            match operator {
                '+' => left.value += right.value,
                '-' => left.value -= right.value,
                _ => return None,
            }
            left.value.is_finite().then_some(CalcValue::Length(left))
        }
        _ => None,
    }
}

pub fn calc_multiply_or_divide(
    left: CalcValue,
    right: CalcValue,
    operator: char,
) -> Option<CalcValue> {
    match (left, right, operator) {
        (CalcValue::Number(left), CalcValue::Number(right), '*') => (left * right)
            .is_finite()
            .then_some(CalcValue::Number(left * right)),
        (CalcValue::Number(left), CalcValue::Number(right), '/') if right != 0. => (left / right)
            .is_finite()
            .then_some(CalcValue::Number(left / right)),
        (CalcValue::Length(mut length), CalcValue::Number(number), '*')
        | (CalcValue::Number(number), CalcValue::Length(mut length), '*') => {
            length.value *= number;
            length
                .value
                .is_finite()
                .then_some(CalcValue::Length(length))
        }
        (CalcValue::Length(mut length), CalcValue::Number(number), '/') if number != 0. => {
            length.value /= number;
            length
                .value
                .is_finite()
                .then_some(CalcValue::Length(length))
        }
        _ => None,
    }
}

pub fn calc_value<'a>(
    raw: &'a str,
    vars: &BTreeMap<&'a str, Option<&'a str>>,
) -> Option<CalcValue> {
    let raw = resolved_value_text(raw.trim(), vars);
    if ["calc(", "min(", "max(", "clamp("]
        .iter()
        .any(|prefix| raw.starts_with(prefix))
    {
        let tokens = calc_tokens(raw)?;
        let mut parser = CalcParser {
            tokens: &tokens,
            index: 0,
        };
        let value = parser.expression()?;
        return (parser.index == tokens.len()).then_some(value);
    }
    if let Some(length) = crate::value::numeric_length(raw) {
        return Some(CalcValue::Length(length));
    }
    raw.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .map(CalcValue::Number)
}

pub fn calc_length<'a>(
    raw: &'a str,
    vars: &BTreeMap<&'a str, Option<&'a str>>,
) -> Option<m::Length> {
    match calc_value(raw, vars)? {
        CalcValue::Length(length) => Some(length),
        CalcValue::Number(_) => None,
    }
}

pub fn numeric_calc(raw: &str) -> Option<f64> {
    match calc_value(raw, &BTreeMap::new())? {
        CalcValue::Number(value) => Some(value),
        CalcValue::Length(_) => None,
    }
}

pub fn model_length<'a>(
    property: P,
    raw: &'a str,
    vars: &BTreeMap<&'a str, Option<&'a str>>,
) -> Option<V> {
    let raw = resolved_value_text(raw.trim(), vars);
    if property == P::WordSpacing {
        return crate::value::word_spacing(raw);
    }
    if raw.starts_with("calc(") || raw.starts_with("min(") || raw.starts_with("max(") {
        if property == P::LineHeight
            && let Some(value) = numeric_calc(raw).filter(|v| *v >= 0.)
        {
            return Some(V::Number { value });
        }
        let length = calc_length(raw, vars)?;
        return Some(V::Length {
            value: length.value,
            unit: length.unit,
        });
    }
    if property == P::LineHeight
        && let Ok(value) = raw.parse::<f64>()
        && value.is_finite()
        && value >= 0.
    {
        return Some(V::Number { value });
    }
    crate::value::length(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolved_word_spacing_keeps_percentages() {
        let vars = BTreeMap::from([("--gap", Some("25%"))]);
        assert_eq!(
            model_length(P::WordSpacing, "var(--gap)", &vars),
            Some(V::Length {
                value: 25.0,
                unit: m::LengthUnit::Percent
            })
        );
        assert!(model_length(P::WordSpacing, "calc(25% + 1px)", &vars).is_some());
        assert!(model_length(P::WordSpacing, "calc(2px + 1px)", &vars).is_some());
    }

    fn length_unit(raw: &str) -> Option<(f64, m::LengthUnit)> {
        match calc_value(raw, &BTreeMap::new())? {
            CalcValue::Length(length) => Some((length.value, length.unit)),
            CalcValue::Number(_) => None,
        }
    }

    #[test]
    fn calc_parses_font_relative_units() {
        assert_eq!(
            length_unit("calc(2ch + 3ch)"),
            Some((5.0, m::LengthUnit::Ch))
        );
        assert_eq!(length_unit("calc(2ex * 3)"), Some((6.0, m::LengthUnit::Ex)));
        assert_eq!(
            length_unit("min(4cap, 2cap)"),
            Some((2.0, m::LengthUnit::Cap))
        );
        assert_eq!(length_unit("max(4ic, 2ic)"), Some((4.0, m::LengthUnit::Ic)));
        assert_eq!(
            length_unit("clamp(1lh, 2lh, 3lh)"),
            Some((2.0, m::LengthUnit::Lh))
        );
        assert_eq!(
            length_unit("calc(1rlh + 1rlh)"),
            Some((2.0, m::LengthUnit::Rlh))
        );
        // The root units are not mistaken for their element-relative suffixes.
        for (text, unit) in [
            ("calc(1rex + 1rex)", m::LengthUnit::Rex),
            ("calc(1rch + 1rch)", m::LengthUnit::Rch),
            ("calc(1rcap + 1rcap)", m::LengthUnit::Rcap),
            ("calc(1ric + 1ric)", m::LengthUnit::Ric),
        ] {
            assert_eq!(length_unit(text), Some((2.0, unit)), "{text}");
        }
    }

    #[test]
    fn calc_keeps_incommensurate_font_units_unresolved() {
        assert!(calc_value("calc(1ch + 1ex)", &BTreeMap::new()).is_none());
        assert!(calc_value("min(1ch, 1px)", &BTreeMap::new()).is_none());
    }

    #[test]
    fn calc_simplifies_nested_percentage_products_and_division() {
        assert_eq!(
            length_unit("calc(calc(1 / 2 * 100%) * -1)"),
            Some((-50.0, m::LengthUnit::Percent))
        );
        assert_eq!(
            length_unit("calc(100% / 2)"),
            Some((50.0, m::LengthUnit::Percent))
        );
        assert_eq!(
            length_unit("calc(.25rem * -52)"),
            Some((-13.0, m::LengthUnit::Rem))
        );
        assert_eq!(
            length_unit("calc(.25rem / .5)"),
            Some((0.5, m::LengthUnit::Rem))
        );
    }

    #[test]
    fn calc_keeps_unknown_percentage_bases_symbolic() {
        assert_eq!(
            length_unit("calc(25% + 25%)"),
            Some((50.0, m::LengthUnit::Percent))
        );
        assert!(calc_value("calc(-50% - 2px)", &BTreeMap::new()).is_none());
    }
}
