//! SVG numbers, number lists and lengths, read only where they follow the grammar.

use super::geometry::SvgViewport;
use crate::layout_reads::elements::literal_text;
use dui_core::source_model as sm;

#[derive(Clone, Copy, Debug)]
pub(super) enum SvgLengthAxis {
    Horizontal,
    Vertical,
    Diagonal,
}

pub(super) fn svg_prop_checked(
    element: &sm::Element,
    name: &str,
) -> Result<Option<String>, String> {
    let expr = element.props.get(name).or_else(|| {
        let kebab = name.replace('_', "-");
        (kebab != name).then(|| element.props.get(&kebab)).flatten()
    });
    let Some(expr) = expr else {
        return Ok(None);
    };
    literal_text(std::slice::from_ref(expr))
        .map(Some)
        .ok_or_else(|| format!("SVG attribute {name} is not a literal value"))
}

fn parse_finite_decimal(text: &str) -> Option<f64> {
    if text.is_empty()
        || !text
            .chars()
            .all(|ch| ch.is_ascii_digit() || matches!(ch, '+' | '-' | '.' | 'e' | 'E'))
    {
        return None;
    }
    text.parse::<f64>().ok().filter(|value| value.is_finite())
}

/// Parse an SVG `<length-percentage>` attribute value (SVG 2 §8.3, CSS Values 4 §5.2).
/// Supports unitless numbers, CSS absolute length units (`px`, `pt`, `pc`, `in`, `cm`, `mm`,
/// `q`), and percentages when a proven nearest SVG viewport is available.
pub(super) fn parse_svg_length(
    raw: &str,
    name: &str,
    axis: SvgLengthAxis,
    viewport: Option<SvgViewport>,
) -> Result<f64, String> {
    let text = raw.trim();
    if let Some(prefix) = text.strip_suffix('%') {
        let percent = parse_finite_decimal(prefix)
            .ok_or_else(|| format!("SVG attribute {name} is not a proven percentage length"))?;
        let Some(vp) = viewport else {
            return Err(format!(
                "SVG attribute {name} percentage length has no proven viewport"
            ));
        };
        let basis = match axis {
            SvgLengthAxis::Horizontal => vp.width,
            SvgLengthAxis::Vertical => vp.height,
            SvgLengthAxis::Diagonal => vp.normalized_diagonal(),
        };
        let resolved = (percent / 100.0) * basis;
        if resolved.is_finite() {
            return Ok(resolved);
        }
        return Err(format!("SVG attribute {name} length is not finite"));
    }
    let unit_start = text
        .char_indices()
        .rev()
        .take_while(|(_, ch)| ch.is_ascii_alphabetic())
        .last()
        .map_or(text.len(), |(index, _)| index);
    let (number_part, unit_part) = text.split_at(unit_start);
    let factor = match unit_part.to_ascii_lowercase().as_str() {
        "" | "px" => 1.0,
        "pt" => 96.0 / 72.0,
        "pc" => 16.0,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        "q" => 96.0 / 101.6,
        _ => {
            return Err(format!(
                "SVG attribute {name} is not a proven absolute length"
            ));
        }
    };
    let value = parse_finite_decimal(number_part)
        .ok_or_else(|| format!("SVG attribute {name} is not a proven absolute length"))?;
    let resolved = value * factor;
    if resolved.is_finite() {
        Ok(resolved)
    } else {
        Err(format!("SVG attribute {name} length is not finite"))
    }
}

pub(super) fn svg_length_prop(
    element: &sm::Element,
    name: &str,
    fallback: f64,
    axis: SvgLengthAxis,
    viewport: Option<SvgViewport>,
) -> Result<f64, String> {
    let Some(raw) = svg_prop_checked(element, name)? else {
        return Ok(fallback);
    };
    parse_svg_length(&raw, name, axis, viewport)
}

/// A whitespace/comma separated SVG number list. Any other character, or a token that is
/// not a finite number, makes the whole list unproven (`None`) instead of being skipped:
/// a browser treats such a value as an error, never as the numbers around the error.
pub(super) fn svg_numbers(text: &str) -> Option<Vec<f64>> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch.is_whitespace() || ch == ',' {
            continue;
        }
        if !(ch.is_ascii_digit() || matches!(ch, '+' | '-' | '.')) {
            return None;
        }
        let mut token = String::from(ch);
        while let Some(&next) = chars.peek() {
            if next.is_ascii_digit()
                || next == '.'
                || ((next == '-' || next == '+') && matches!(token.chars().last(), Some('e' | 'E')))
                || ((next == 'e' || next == 'E') && !token.contains(['e', 'E']))
            {
                token.push(next);
                chars.next();
            } else {
                break;
            }
        }
        let value = token
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())?;
        out.push(value);
    }
    Some(out)
}

/// SVG 2 geometry properties (`x`, `y`, `width`, `height`, `cx`, `cy`, `r`, `rx`, `ry`, `d`)
/// are CSS properties whose presentation attribute is only the lowest-precedence author
/// input. The attribute value is used only when every cascade decision recorded for the
/// property on this element is that same presentation declaration; an author rule, a style
/// attribute, an unresolved override or a conditional winner leaves the geometry unproven.
pub(super) fn svg_geometry_from_attribute(
    element: &sm::Element,
    css_property: &str,
) -> Result<(), String> {
    let presentation_text =
        svg_prop_checked(element, css_property)?.map(|raw| format!("{css_property}:{raw};"));
    let is_presentation = |syntax: sm::StyleSyntax, text: &str| {
        syntax == sm::StyleSyntax::Inline && presentation_text.as_deref() == Some(text)
    };
    let modeled = match css_property {
        "width" => Some(sm::StyleProperty::Width),
        "height" => Some(sm::StyleProperty::Height),
        _ => None,
    };
    let modeled_ok = modeled.is_none_or(|property| {
        element
            .style
            .iter()
            .filter(|declaration| declaration.property == property)
            .all(|declaration| {
                declaration.when.is_none()
                    && is_presentation(declaration.from.syntax, &declaration.from.text)
            })
    });
    let unmodeled_ok = element
        .unmodeled_style
        .iter()
        .filter(|entry| entry.css_property == css_property)
        .all(|entry| is_presentation(entry.syntax, &entry.text));
    let unresolved_ok = element
        .unresolved_style
        .iter()
        .filter(|entry| entry.css_property.as_deref() == Some(css_property))
        .all(|entry| is_presentation(entry.syntax, &entry.text));
    if modeled_ok && unmodeled_ok && unresolved_ok {
        Ok(())
    } else {
        Err(format!(
            "SVG geometry property {css_property} is decided by CSS, not its attribute"
        ))
    }
}

pub(super) fn svg_geometry_length(
    element: &sm::Element,
    name: &str,
    fallback: f64,
    axis: SvgLengthAxis,
    viewport: Option<SvgViewport>,
) -> Result<f64, String> {
    svg_geometry_from_attribute(element, name)?;
    svg_length_prop(element, name, fallback, axis, viewport)
}

pub(super) fn svg_non_negative(value: f64, name: &str) -> Result<f64, String> {
    if value < 0.0 {
        Err(format!("SVG {name} is negative (an error value)"))
    } else {
        Ok(value)
    }
}

pub(super) fn svg_ellipse_radius(
    element: &sm::Element,
    name: &str,
    axis: SvgLengthAxis,
    viewport: Option<SvgViewport>,
) -> Result<Option<f64>, String> {
    svg_geometry_from_attribute(element, name)?;
    let Some(raw) = svg_prop_checked(element, name)? else {
        return Ok(None);
    };
    if raw.trim().eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    let value = parse_svg_length(&raw, name, axis, viewport)?;
    svg_non_negative(value, name).map(Some)
}
