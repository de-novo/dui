//! Width and colour scheme conditions of media queries.

use dui_core::source_model as m;
use dui_core::source_model::StyleValue as V;

// CSS Values §6.2 fixes 72 points to one 96px inch.
fn points_to_px(value: f64) -> Option<f64> {
    let px = value * 96.0 / 72.0;
    px.is_finite().then_some(px)
}

/// Resolve a query bound against the environment's initial font size.
/// Model DPs are already logical pixels. Only CSS points use the inch ratio.
pub fn media_length_px(length: &m::Length, initial_font_size: f64) -> Option<f64> {
    use m::LengthUnit as U;
    let px = if matches!(length.unit, U::Px | U::Dp) {
        length.value
    } else if length.unit == U::Pt {
        return points_to_px(length.value);
    } else if matches!(length.unit, U::Em | U::Rem) {
        length.value * initial_font_size
    } else {
        return None;
    };
    px.is_finite().then_some(px)
}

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
    let length = crate::value::numeric_length(&length.trim().to_ascii_lowercase())?;
    let threshold = media_length_px(&length, 16.0).filter(|v| *v >= 0.0)?;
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

// Normalize absolute points before merging pixel bounds or advancing a
// strict bound. Font-relative units must stay symbolic until expansion.
fn width_length(raw: &str) -> Option<m::Length> {
    let V::Length { value, unit } = crate::value::length(raw.trim())? else {
        return None;
    };
    if value < 0.0 || !value.is_finite() {
        return None;
    }
    if unit == m::LengthUnit::Pt {
        return Some(m::Length {
            value: points_to_px(value)?,
            unit: m::LengthUnit::Px,
        });
    }
    matches!(
        unit,
        m::LengthUnit::Px | m::LengthUnit::Rem | m::LengthUnit::Em
    )
    .then_some(m::Length { value, unit })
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
        let width = Some(width_length(value)?);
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
        let m::Length { mut value, unit } = width_length(raw_length)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_point_widths_agree_for_selected_and_deferred_viewports() {
        for (query, matches) in [
            ("(min-width: 310pt)", false),
            ("(max-width: 310pt)", true),
            ("(width = 292.5pt)", true),
            ("(width > 292.5pt)", false),
            ("(width < 292.5pt)", false),
            ("(width >= 292.5pt)", true),
            ("(width <= 292.5pt)", true),
        ] {
            assert_eq!(width_query(query, 390), Some(matches), "{query}");
            let bound = width_condition(query).expect("typed media condition");
            for limit in bound.min_width.iter().chain(&bound.max_width) {
                assert_eq!(limit.unit, m::LengthUnit::Px);
            }
            let inside = bound.min_width.is_none_or(|min| min.value <= 390.0)
                && bound.max_width.is_none_or(|max| max.value >= 390.0);
            assert_eq!(inside, matches, "{query}");
        }
        for query in ["(min-width: 310 pt)", "(width > NaNpt)", "(width > 1ch)"] {
            assert_eq!(width_query(query, 390), None, "{query}");
            assert_eq!(width_condition(query), None, "{query}");
        }
    }

    #[test]
    fn css_points_do_not_rescale_logical_pixels_or_depend_on_the_initial_font() {
        use m::LengthUnit as U;
        for (unit, expected) in [
            (U::Pt, Some(20.0)),
            (U::Px, Some(15.0)),
            (U::Dp, Some(15.0)),
            (U::Em, Some(270.0)),
            (U::Rem, Some(270.0)),
            (U::Ch, None),
        ] {
            assert_eq!(
                media_length_px(&m::Length { value: 15.0, unit }, 18.0),
                expected
            );
        }
        assert_eq!(
            media_length_px(
                &m::Length {
                    value: f64::MAX,
                    unit: U::Pt
                },
                16.0
            ),
            None
        );
    }
}
