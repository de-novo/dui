//! Width and colour scheme conditions of media queries.

use dui_core::source_model as m;
use dui_core::source_model::StyleValue as V;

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
