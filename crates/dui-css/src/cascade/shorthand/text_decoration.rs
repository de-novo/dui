//! The parts of `text-decoration`.

use super::border::color_like;
use crate::css_text::css_words;

fn text_decoration_thickness_token(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    lower == "auto"
        || lower == "from-font"
        || lower == "hairline"
        || crate::value::border_width_keyword_px(&lower).is_some()
        || crate::value::length(word).is_some()
        || lower.starts_with("calc(")
        || lower.starts_with("min(")
        || lower.starts_with("max(")
        || lower.starts_with("clamp(")
}

pub(super) fn parse_text_decoration(raw: &str) -> Option<Vec<(&'static str, String)>> {
    let words = css_words(raw.trim());
    if words.is_empty() || words.len() > 7 {
        return None;
    }
    if words.len() == 1 && words[0].eq_ignore_ascii_case("none") {
        return Some(vec![
            ("text-decoration-line", "none".into()),
            ("text-decoration-style", "solid".into()),
            ("text-decoration-color", "currentcolor".into()),
            ("text-decoration-thickness", "auto".into()),
        ]);
    }
    let mut line = Vec::new();
    let mut style = None;
    let mut color = None;
    let mut thickness = None;
    for word in words {
        let lower = word.to_ascii_lowercase();
        if matches!(lower.as_str(), "spelling-error" | "grammar-error") {
            if !line.is_empty() {
                return None;
            }
            line.push(lower);
        } else if matches!(
            lower.as_str(),
            "underline" | "overline" | "line-through" | "blink"
        ) {
            if line
                .iter()
                .any(|part| matches!(part.as_str(), "spelling-error" | "grammar-error"))
                || line.contains(&lower)
            {
                return None;
            }
            line.push(lower);
        } else if matches!(
            lower.as_str(),
            "solid" | "double" | "dotted" | "dashed" | "wavy"
        ) {
            if style.replace(word).is_some() {
                return None;
            }
        } else if color_like(word) {
            if color.replace(word).is_some() {
                return None;
            }
        } else if text_decoration_thickness_token(word) {
            if thickness.replace(word).is_some() {
                return None;
            }
        } else {
            return None;
        }
    }
    if line.len() != 1
        && line
            .iter()
            .any(|part| matches!(part.as_str(), "spelling-error" | "grammar-error"))
    {
        return None;
    }
    if line.len() != 1 {
        line.sort_by_key(|part| {
            ["underline", "overline", "line-through", "blink"]
                .iter()
                .position(|keyword| keyword == part)
                .unwrap_or(usize::MAX)
        });
    }
    let line_value = if line.is_empty() {
        "none".to_owned()
    } else {
        line.join(" ")
    };
    Some(vec![
        ("text-decoration-line", line_value),
        ("text-decoration-style", style.unwrap_or("solid").into()),
        (
            "text-decoration-color",
            color.unwrap_or("currentcolor").into(),
        ),
        (
            "text-decoration-thickness",
            thickness.unwrap_or("auto").into(),
        ),
    ])
}
