//! Model values written back as CSS text.

use crate::cascade::grid_areas;
use dui_core::source_model as sm;

#[derive(Clone, Debug)]
pub(super) enum CustomEnvironmentValue {
    Missing,
    Invalid,
    Value {
        raw: String,
        typed: sm::StyleValue,
        element: Option<usize>,
    },
    Unknown,
}

fn length_unit_name(unit: sm::LengthUnit) -> &'static str {
    match unit {
        sm::LengthUnit::Vw => "vw",
        sm::LengthUnit::Vh => "vh",
        sm::LengthUnit::Svw => "svw",
        sm::LengthUnit::Svh => "svh",
        sm::LengthUnit::Lvw => "lvw",
        sm::LengthUnit::Lvh => "lvh",
        sm::LengthUnit::Dvw => "dvw",
        sm::LengthUnit::Dvh => "dvh",
        sm::LengthUnit::Vmin => "vmin",
        sm::LengthUnit::Vmax => "vmax",
        sm::LengthUnit::Cqw => "cqw",
        sm::LengthUnit::Cqh => "cqh",
        sm::LengthUnit::Cqi => "cqi",
        sm::LengthUnit::Cqb => "cqb",
        sm::LengthUnit::Cqmin => "cqmin",
        sm::LengthUnit::Cqmax => "cqmax",
        sm::LengthUnit::Px => "px",
        sm::LengthUnit::Rem => "rem",
        sm::LengthUnit::Em => "em",
        sm::LengthUnit::Ch => "ch",
        sm::LengthUnit::Ex => "ex",
        sm::LengthUnit::Cap => "cap",
        sm::LengthUnit::Ic => "ic",
        sm::LengthUnit::Lh => "lh",
        sm::LengthUnit::Rlh => "rlh",
        sm::LengthUnit::Rex => "rex",
        sm::LengthUnit::Rch => "rch",
        sm::LengthUnit::Rcap => "rcap",
        sm::LengthUnit::Ric => "ric",
        sm::LengthUnit::Percent => "%",
        sm::LengthUnit::Pt => "pt",
        sm::LengthUnit::Dp => "dp",
        sm::LengthUnit::Sp => "sp",
    }
}

fn css_number(value: f64) -> String {
    let mut out = format!("{value}");
    if out.ends_with(".0") {
        out.truncate(out.len() - 2);
    }
    out
}

fn css_length_text(length: &sm::Length) -> String {
    format!(
        "{}{}",
        css_number(length.value),
        length_unit_name(length.unit)
    )
}

fn length_expression_css_text(expression: &sm::LengthExpressionNode) -> String {
    use sm::LengthExpressionNode as Node;
    match expression {
        Node::Dimension { value, unit } => css_length_text(&sm::Length {
            value: *value,
            unit: *unit,
        }),
        Node::Number { value } => css_number(*value),
        Node::Sum { terms } => format!(
            "calc({})",
            terms
                .iter()
                .map(length_expression_css_text)
                .collect::<Vec<_>>()
                .join(" + ")
        ),
        Node::Negate { value } => format!("calc(-1 * {})", length_expression_css_text(value)),
        Node::Product { factors } => format!(
            "calc({})",
            factors
                .iter()
                .map(length_expression_css_text)
                .collect::<Vec<_>>()
                .join(" * ")
        ),
        Node::Invert { value } => format!("calc(1 / {})", length_expression_css_text(value)),
        Node::Min { values } | Node::Max { values } => {
            let name = if matches!(expression, Node::Min { .. }) {
                "min"
            } else {
                "max"
            };
            format!(
                "{name}({})",
                values
                    .iter()
                    .map(length_expression_css_text)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
        Node::Clamp {
            min,
            preferred,
            max,
        } => format!(
            "clamp({}, {}, {})",
            length_expression_css_text(min),
            length_expression_css_text(preferred),
            length_expression_css_text(max)
        ),
        Node::Anchor {
            size,
            name,
            side,
            fallback,
        } => {
            let mut arguments: Vec<String> = name.iter().cloned().collect();
            if !side.is_empty() {
                arguments.push(side.clone());
            }
            let mut text = arguments.join(" ");
            if let Some(fallback) = fallback {
                text = format!("{text}, {}", length_expression_css_text(fallback));
            }
            let function = if *size { "anchor-size" } else { "anchor" };
            format!("{function}({text})")
        }
    }
}

fn position_axis_css_text(axis: &sm::FillAxisPosition) -> String {
    let alignment = css_number(axis.alignment * 100.0);
    let Some(offset) = &axis.offset else {
        return format!("{alignment}%");
    };
    let offset_text = css_length_text(offset);
    if axis.alignment == 0.0 {
        return offset_text;
    }
    if axis.alignment == 1.0 && offset.value < 0.0 {
        return format!(
            "calc(100% - {})",
            css_length_text(&sm::Length {
                value: -offset.value,
                unit: offset.unit,
            })
        );
    }
    if offset.value < 0.0 {
        return format!(
            "calc({alignment}% - {})",
            css_length_text(&sm::Length {
                value: -offset.value,
                unit: offset.unit,
            })
        );
    }
    format!("calc({alignment}% + {offset_text})")
}

pub(super) fn style_value_css_text(value: &sm::StyleValue) -> Option<String> {
    match value {
        sm::StyleValue::Length { value, unit } => Some(css_length_text(&sm::Length {
            value: *value,
            unit: *unit,
        })),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => Some(format!(
            "clamp({}, {}, {})",
            css_length_text(min),
            css_length_text(preferred),
            css_length_text(max)
        )),
        sm::StyleValue::LengthExpression { expression } => {
            Some(length_expression_css_text(expression))
        }
        sm::StyleValue::BorderSpacing {
            horizontal,
            vertical,
        } => {
            let horizontal = length_expression_css_text(horizontal);
            let vertical = length_expression_css_text(vertical);
            Some(if horizontal == vertical {
                horizontal
            } else {
                format!("{horizontal} {vertical}")
            })
        }
        sm::StyleValue::Color { value, .. } => Some(value.clone()),
        sm::StyleValue::ScrollbarColor {
            thumb,
            thumb_css,
            track,
            track_css,
        } => Some(format!(
            "{} {}",
            thumb_css.as_deref().unwrap_or(thumb),
            track_css.as_deref().unwrap_or(track)
        )),
        sm::StyleValue::Number { value } => Some(css_number(*value)),
        sm::StyleValue::Keyword { value } => Some(value.clone()),
        sm::StyleValue::Position { x, y } => Some(format!(
            "{} {}",
            position_axis_css_text(x),
            position_axis_css_text(y)
        )),
        sm::StyleValue::Unresolved { text, .. } => Some(text.clone()),
        sm::StyleValue::FontFeatures { settings } => Some(
            settings
                .iter()
                .map(|setting| {
                    format!(
                        "\"{}\" {}",
                        setting.tag.replace('\\', "\\\\").replace('"', "\\\""),
                        setting.value
                    )
                })
                .collect::<Vec<_>>()
                .join(", "),
        ),
        sm::StyleValue::FontVariationAxes { axes } => Some(
            axes.iter()
                .map(|axis| {
                    format!(
                        "\"{}\" {}",
                        axis.tag.replace('\\', "\\\\").replace('"', "\\\""),
                        css_number(axis.value)
                    )
                })
                .collect::<Vec<_>>()
                .join(", "),
        ),
        sm::StyleValue::TextShadows { layers } => Some(if layers.is_empty() {
            "none".into()
        } else {
            layers
                .iter()
                .rev()
                .map(|layer| {
                    format!(
                        "{} {} {} {}",
                        layer.color.as_deref().unwrap_or("currentcolor"),
                        css_length_text(&layer.x),
                        css_length_text(&layer.y),
                        css_length_text(&layer.blur)
                    )
                })
                .collect::<Vec<_>>()
                .join(", ")
        }),
        sm::StyleValue::DashPattern { dashes } => Some(
            dashes
                .iter()
                .map(css_length_text)
                .collect::<Vec<_>>()
                .join(" "),
        ),
        sm::StyleValue::GridAreas { rows } => Some(grid_areas::format_grid_areas(rows)),
        sm::StyleValue::GridLine { name, index, span } => {
            Some(grid_areas::format_grid_line(name, *index, *span))
        }
        sm::StyleValue::Tracks { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::Token { .. } => None,
    }
}

pub(super) fn custom_declaration_raw_text(text: &str) -> Option<&str> {
    let (_, raw) = text.split_once(':')?;
    let raw = raw.trim().trim_end_matches(';').trim();
    let raw = raw
        .strip_suffix("!important")
        .map(str::trim_end)
        .unwrap_or(raw);
    Some(raw)
}

pub(super) fn css_wide_keyword_name(value: &sm::StyleValue) -> Option<&'static str> {
    let text = match value {
        sm::StyleValue::Keyword { value } => value.as_str(),
        // Shorthand fallback evidence can carry a CSS-wide keyword as unresolved text
        // when decomposition is deferred. Exactly matching text is still the same
        // cascaded keyword; arbitrary unresolved expressions never match here.
        sm::StyleValue::Unresolved { text, .. } => text.trim(),
        _ => return None,
    };
    match text.to_ascii_lowercase().as_str() {
        "initial" => Some("initial"),
        "inherit" => Some("inherit"),
        "unset" => Some("unset"),
        "revert" => Some("revert"),
        "revert-layer" => Some("revert-layer"),
        _ => None,
    }
}

pub(super) fn raw_text(value: &sm::StyleValue) -> Option<&str> {
    match value {
        sm::StyleValue::Keyword { value } => Some(value.as_str()),
        sm::StyleValue::Unresolved { text, .. } => Some(text.as_str()),
        sm::StyleValue::Token { resolved, .. } => resolved.as_deref().and_then(raw_text),
        sm::StyleValue::Length { .. }
        | sm::StyleValue::Clamp { .. }
        | sm::StyleValue::LengthExpression { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::Position { .. } => None,
    }
}
