//! Colour text after substitution, as canonical hex.

use dui_core::source_model as sm;

#[derive(Clone, Copy, Debug)]
struct RgbaColor {
    red: f64,
    green: f64,
    blue: f64,
    alpha: f64,
}

fn hex_color_rgba(text: &str) -> Option<RgbaColor> {
    let hex = text.strip_prefix('#')?;
    if !matches!(hex.len(), 3 | 4 | 6 | 8) || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let expanded = if hex.len() <= 4 {
        hex.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        hex.to_owned()
    };
    let channel = |at: usize| {
        u8::from_str_radix(&expanded[at..at + 2], 16)
            .ok()
            .map(f64::from)
    };
    Some(RgbaColor {
        red: channel(0)?,
        green: channel(2)?,
        blue: channel(4)?,
        alpha: if expanded.len() == 8 {
            channel(6)? / 255.0
        } else {
            1.0
        },
    })
}

fn alpha_number(text: &str) -> Option<f64> {
    let text = text.trim();
    let value = if let Some(percent) = text.strip_suffix('%') {
        percent.parse::<f64>().ok()? / 100.0
    } else {
        text.parse::<f64>().ok()?
    };
    (value.is_finite() && (0.0..=1.0).contains(&value)).then_some(value)
}

fn rgb_channel(text: &str) -> Option<f64> {
    let text = text.trim();
    if let Some(percent) = text.strip_suffix('%') {
        return Some(percent.parse::<f64>().ok()? * 2.55);
    }
    let value = text.parse::<f64>().ok()?;
    (value.is_finite()).then_some(value.clamp(0.0, 255.0))
}

fn split_top_level_commas(text: &str) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                out.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    out.push(text[start..].trim());
    Some(out)
}

pub(super) fn split_top_level_whitespace(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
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
    if let Some(from) = start {
        out.push(&text[from..]);
    }
    out
}

fn rgb_function_rgba(text: &str) -> Option<RgbaColor> {
    let lower = text.to_ascii_lowercase();
    let name_end = lower.find('(')?;
    if !matches!(&lower[..name_end], "rgb" | "rgba") || !text.ends_with(')') {
        return None;
    }
    let inner = &text[name_end + 1..text.len() - 1];
    let parts = if inner.contains(',') {
        split_top_level_commas(inner)?
    } else {
        let (color, alpha) = inner.split_once('/').unwrap_or((inner, ""));
        let mut parts: Vec<&str> = split_top_level_whitespace(color);
        if !alpha.trim().is_empty() {
            parts.push(alpha.trim());
        }
        parts
    };
    if !(3..=4).contains(&parts.len()) {
        return None;
    }
    Some(RgbaColor {
        red: rgb_channel(parts[0])?,
        green: rgb_channel(parts[1])?,
        blue: rgb_channel(parts[2])?,
        alpha: if parts.len() == 4 {
            alpha_number(parts[3])?
        } else {
            1.0
        },
    })
}

fn parse_color_rgba(text: &str) -> Option<RgbaColor> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("transparent") {
        return Some(RgbaColor {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            alpha: 0.0,
        });
    }
    hex_color_rgba(text).or_else(|| rgb_function_rgba(text))
}

fn css_color_hex(color: RgbaColor) -> String {
    let byte = |value: f64| format!("{:02x}", value.round().clamp(0.0, 255.0) as u8);
    let mut out = format!(
        "#{}{}{}",
        byte(color.red),
        byte(color.green),
        byte(color.blue)
    );
    if color.alpha < 1.0 {
        out.push_str(&byte(color.alpha * 255.0));
    }
    out
}

fn parse_color_weight(text: &str) -> Option<(RgbaColor, Option<f64>)> {
    let parts = split_top_level_whitespace(text);
    if parts.is_empty() || parts.len() > 2 {
        return None;
    }
    let color = parse_color_rgba(parts[0])?;
    let weight = if parts.len() == 2 {
        Some(parts[1].strip_suffix('%')?.parse::<f64>().ok()? / 100.0)
    } else {
        None
    };
    Some((color, weight))
}

fn color_mix_rgba(text: &str) -> Option<RgbaColor> {
    let inner = text.trim().strip_prefix("color-mix(")?.strip_suffix(')')?;
    let parts = split_top_level_commas(inner)?;
    if parts.len() != 3 || !parts[0].eq_ignore_ascii_case("in srgb") {
        return None;
    }
    let (first, first_weight) = parse_color_weight(parts[1])?;
    let (second, second_weight) = parse_color_weight(parts[2])?;
    let (first_weight, second_weight) = match (first_weight, second_weight) {
        (Some(first), Some(second)) => (first, second),
        (Some(first), None) => (first, 1.0 - first),
        (None, Some(second)) => (1.0 - second, second),
        (None, None) => (0.5, 0.5),
    };
    if !(first_weight.is_finite() && second_weight.is_finite())
        || first_weight < 0.0
        || second_weight < 0.0
    {
        return None;
    }
    let alpha = first.alpha * first_weight + second.alpha * second_weight;
    let channel = |a: f64, b: f64| {
        if alpha > 0.0 {
            (a * first.alpha * first_weight + b * second.alpha * second_weight) / alpha
        } else {
            0.0
        }
    };
    Some(RgbaColor {
        red: channel(first.red, second.red),
        green: channel(first.green, second.green),
        blue: channel(first.blue, second.blue),
        alpha: alpha.clamp(0.0, 1.0),
    })
}

pub(super) fn parse_color_text(text: &str) -> Option<sm::StyleValue> {
    let text = text.trim();
    parse_color_rgba(text)
        .or_else(|| color_mix_rgba(text))
        .map(|color| sm::StyleValue::Color {
            value: css_color_hex(color),
            css: None,
        })
}
