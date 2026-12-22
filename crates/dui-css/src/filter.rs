//! CSS `filter` parsing into the platform-neutral filter list (Filter Effects 1 §5,
//! <https://drafts.fxtf.org/filter-effects-1/#FilterProperty>).
//!
//! Every filter function computes to its own amount: percentages become fractions, the
//! amounts that cannot exceed 100% are clamped, and a missing argument is the function's
//! default. A `url()` reference names a filter element the model does not represent, so the
//! whole value stays unparsed rather than dropping one step.
use crate::value::{color, length};
use dui_core::source_model::{self as m, StyleValue as V};

/// The list of filter functions, or `None` for a value outside this grammar. `none` is an
/// empty list.
pub fn parse(raw: &str) -> Option<Vec<m::FilterOperation>> {
    let raw = raw.trim();
    if raw.eq_ignore_ascii_case("none") {
        return Some(Vec::new());
    }
    let mut operations = Vec::new();
    let mut rest = raw;
    while !rest.is_empty() {
        let open = rest.find('(')?;
        let name = rest[..open].trim().to_ascii_lowercase();
        let close = matching_parenthesis(rest, open)?;
        let argument = rest[open + 1..close].trim();
        operations.push(operation(&name, argument)?);
        rest = rest[close + 1..].trim_start();
    }
    (!operations.is_empty()).then_some(operations)
}

fn matching_parenthesis(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (index, character) in text.char_indices().skip_while(|(index, _)| *index < open) {
        match character {
            '(' => depth += 1,
            ')' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

/// `<number> | <percentage>` as a fraction. Negative amounts are invalid.
fn amount(raw: &str, default: f64) -> Option<f64> {
    if raw.is_empty() {
        return Some(default);
    }
    let value = match raw.strip_suffix('%') {
        Some(percent) => percent.trim().parse::<f64>().ok()? / 100.0,
        None => raw.parse::<f64>().ok()?,
    };
    (value.is_finite() && value >= 0.0).then_some(value)
}

fn filter_length(raw: &str) -> Option<m::Length> {
    match length(raw)? {
        V::Length { value, unit } if unit != m::LengthUnit::Percent => {
            Some(m::Length { value, unit })
        }
        V::Length { .. }
        | V::Clamp { .. }
        | V::LengthExpression { .. }
        | V::Color { .. }
        | V::Number { .. }
        | V::Keyword { .. }
        | V::Tracks { .. }
        | V::GridAreas { .. }
        | V::GridLine { .. }
        | V::NineSlice { .. }
        | V::ImageSlice { .. }
        | V::Reflection { .. }
        | V::Transforms { .. }
        | V::FillLayers { .. }
        | V::Filters { .. }
        | V::Image { .. }
        | V::ClipShape { .. }
        | V::ScrollbarColor { .. }
        | V::FontFeatures { .. }
        | V::FontVariationAxes { .. }
        | V::DashPattern { .. }
        | V::TextShadows { .. }
        | V::BorderSpacing { .. }
        | V::Position { .. }
        | V::Token { .. }
        | V::Unresolved { .. } => None,
    }
}

fn operation(name: &str, argument: &str) -> Option<m::FilterOperation> {
    use m::FilterOperation as F;
    // Filter Effects 1 §12: grayscale, invert, opacity and sepia clamp to 100%.
    let clamped = |default| amount(argument, default).map(|value| value.min(1.0));
    Some(match name {
        "brightness" => F::Brightness {
            amount: amount(argument, 1.0)?,
        },
        "contrast" => F::Contrast {
            amount: amount(argument, 1.0)?,
        },
        "saturate" => F::Saturate {
            amount: amount(argument, 1.0)?,
        },
        "grayscale" => F::Grayscale {
            amount: clamped(1.0)?,
        },
        "invert" => F::Invert {
            amount: clamped(1.0)?,
        },
        "opacity" => F::Opacity {
            amount: clamped(1.0)?,
        },
        "sepia" => F::Sepia {
            amount: clamped(1.0)?,
        },
        "hue-rotate" => F::HueRotate {
            degrees: if argument.is_empty() {
                0.0
            } else {
                crate::gradient::angle(argument)?
            },
        },
        "blur" => F::Blur {
            radius: if argument.is_empty() {
                m::Length {
                    value: 0.0,
                    unit: m::LengthUnit::Px,
                }
            } else {
                let radius = filter_length(argument)?;
                (radius.value >= 0.0).then_some(radius)?
            },
        },
        "drop-shadow" => drop_shadow(argument)?,
        _ => return None,
    })
}

/// `drop-shadow( [ <color>? && <length>{2,3} ] )`.
fn drop_shadow(argument: &str) -> Option<m::FilterOperation> {
    let words = crate::fill::components(argument);
    let mut lengths = Vec::new();
    let mut shadow_color = None;
    let mut color_seen = false;
    // The color comes before or after the lengths, never between them.
    let mut lengths_closed = false;
    for word in words {
        if let Some(length) = filter_length(word) {
            if lengths_closed {
                return None;
            }
            lengths.push(length);
            continue;
        }
        if color_seen {
            return None;
        }
        color_seen = true;
        lengths_closed = !lengths.is_empty();
        if word.eq_ignore_ascii_case("currentcolor") {
            continue;
        }
        match color(word)? {
            V::Color { value, .. } => shadow_color = Some(value),
            V::Clamp { .. }
            | V::Length { .. }
            | V::LengthExpression { .. }
            | V::Number { .. }
            | V::Keyword { .. }
            | V::Tracks { .. }
            | V::GridAreas { .. }
            | V::GridLine { .. }
            | V::NineSlice { .. }
            | V::ImageSlice { .. }
            | V::Reflection { .. }
            | V::Transforms { .. }
            | V::FillLayers { .. }
            | V::Filters { .. }
            | V::Image { .. }
            | V::ClipShape { .. }
            | V::ScrollbarColor { .. }
            | V::FontFeatures { .. }
            | V::FontVariationAxes { .. }
            | V::DashPattern { .. }
            | V::TextShadows { .. }
            | V::BorderSpacing { .. }
            | V::Position { .. }
            | V::Token { .. }
            | V::Unresolved { .. } => return None,
        }
    }
    let zero = m::Length {
        value: 0.0,
        unit: m::LengthUnit::Px,
    };
    let mut lengths = lengths.into_iter();
    let (x, y) = (lengths.next()?, lengths.next()?);
    let blur = lengths.next().unwrap_or(zero);
    if lengths.next().is_some() || blur.value < 0.0 {
        return None;
    }
    Some(m::FilterOperation::DropShadow {
        x,
        y,
        blur,
        color: shadow_color,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use m::FilterOperation as F;

    fn px(value: f64) -> m::Length {
        m::Length {
            value,
            unit: m::LengthUnit::Px,
        }
    }

    #[test]
    fn every_function_computes_its_amount() {
        assert_eq!(parse("none"), Some(vec![]));
        assert_eq!(
            parse("brightness(150%) contrast(.5) grayscale() hue-rotate(0.25turn)"),
            Some(vec![
                F::Brightness { amount: 1.5 },
                F::Contrast { amount: 0.5 },
                F::Grayscale { amount: 1.0 },
                F::HueRotate { degrees: 90.0 },
            ])
        );
        // The amounts that are proportions of 100% clamp to it.
        assert_eq!(
            parse("invert(250%) opacity(2) sepia(40%) saturate(300%)"),
            Some(vec![
                F::Invert { amount: 1.0 },
                F::Opacity { amount: 1.0 },
                F::Sepia { amount: 0.4 },
                F::Saturate { amount: 3.0 },
            ])
        );
        assert_eq!(
            parse("blur(4px) blur()"),
            Some(vec![
                F::Blur { radius: px(4.0) },
                F::Blur { radius: px(0.0) }
            ])
        );
    }

    #[test]
    fn drop_shadow_takes_the_color_on_either_side() {
        let shadow = |color: Option<&str>, blur| F::DropShadow {
            x: px(2.0),
            y: px(-3.0),
            blur: px(blur),
            color: color.map(str::to_owned),
        };
        assert_eq!(
            parse("drop-shadow(2px -3px 4px red)"),
            Some(vec![shadow(Some("#ff0000"), 4.0)])
        );
        assert_eq!(
            parse("drop-shadow(rgb(0 0 255) 2px -3px)"),
            Some(vec![shadow(Some("#0000ff"), 0.0)])
        );
        assert_eq!(
            parse("drop-shadow(2px -3px currentcolor)"),
            Some(vec![shadow(None, 0.0)])
        );
        for invalid in [
            "drop-shadow(2px)",
            "drop-shadow(2px red 3px)",
            "drop-shadow(1px 2px 3px 4px)",
            "drop-shadow(1px 2px -3px)",
        ] {
            assert_eq!(parse(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn unknown_or_invalid_functions_leave_the_whole_list_unparsed() {
        for invalid in [
            "url(#shadow)",
            "brightness(50%) url(#a)",
            "brightness(-1)",
            "blur(10%)",
            "blur(-2px)",
            "hue-rotate(10px)",
            "invert(",
            "",
        ] {
            assert_eq!(parse(invalid), None, "{invalid}");
        }
    }
}
