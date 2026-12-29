//! Width and colour scheme conditions of media queries.

use crate::cascade::size::SizeRange;
use dui_core::source_model as m;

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

// Chrome 161 agrees for stylesheet queries and matchMedia. The tolerance
// applies after unit conversion, never to strict comparisons.
const MEDIA_STEP: f64 = 1.0 / 64.0;

/// Test a single media limit, retaining strictness even inside one layout unit.
pub fn media_limit_matches(actual: f64, limit: f64, minimum: bool, strict: bool) -> bool {
    let distance = if minimum {
        actual - limit
    } else {
        limit - actual
    };
    if strict {
        distance > 0.0
    } else {
        distance >= -MEDIA_STEP
    }
}

fn width_range(raw: &str) -> Option<SizeRange> {
    let feature = raw.trim().strip_prefix('(')?.strip_suffix(')')?.trim();
    SizeRange::media(&feature.to_ascii_lowercase(), "width")
}

/// Resolve a single width constraint. Other media conditions keep their uncertainty.
pub fn width_query(raw: &str, width: u32) -> Option<bool> {
    let raw = raw.trim().to_ascii_lowercase();
    let (query, negate) = raw
        .strip_prefix("not all and ")
        .or_else(|| raw.strip_prefix("not "))
        .map_or((raw.as_str(), false), |q| (q.trim(), true));
    let range = width_range(query)?;
    let mut matched = true;
    for (minimum, bound) in [(true, range.min), (false, range.max)] {
        if let Some((length, strict)) = bound {
            let px = media_length_px(&length, 16.0).filter(|v| *v >= 0.0)?;
            matched &= media_limit_matches(f64::from(width), px, minimum, strict);
        }
    }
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

// A deferred v1 width has inclusive limits only. Resolve absolute points
// before merging with pixels. Keep whole pixel breakpoints unchanged on
// integer viewports and retain relative units until their font is known.
fn width_length((mut length, strict): (m::Length, bool), minimum: bool) -> Option<m::Length> {
    use m::LengthUnit as U;
    if length.value < 0.0 || !length.value.is_finite() {
        return None;
    }
    if length.unit == U::Pt {
        length.value = points_to_px(length.value)?;
        length.unit = U::Px;
    }
    if !matches!(length.unit, U::Px | U::Rem | U::Em) {
        return None;
    }
    if strict {
        length.value = if minimum {
            length.value.next_up()
        } else {
            length.value.next_down()
        };
    } else if length.unit == U::Px && length.value.fract() != 0.0 {
        length.value += if minimum { -MEDIA_STEP } else { MEDIA_STEP };
    }
    Some(length)
}

/// Parse a width-only media feature into the model's viewport condition.
pub fn width_condition(raw: &str) -> Option<m::Condition> {
    let range = width_range(raw)?;
    let min_width = match range.min {
        Some(bound) => Some(width_length(bound, true)?),
        None => None,
    };
    let max_width = match range.max {
        Some(bound) => Some(width_length(bound, false)?),
        None => None,
    };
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
            ("(width >= calc(390px + 1px))", false),
            ("(calc(290pt + 2.5pt) >= width)", true),
            ("(292.5pt>=width)", true),
            ("(292.5pt>width)", false),
            ("(292.5pt = width)", true),
            ("(292.51pt > width)", true),
            ("(min-width:292.51pt)", true),
            ("(min-width:292.52pt)", false),
            ("(max-width:292.49pt)", true),
            ("(max-width:292.48pt)", false),
            ("(292.49pt <= width < 292.51pt)", true),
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
