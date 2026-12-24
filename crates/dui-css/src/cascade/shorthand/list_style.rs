//! The parts of `list-style`.

use crate::css_text::css_words;

/// Expand a list marker shorthand to its three component values, including
/// resets for omitted components. Callers handle CSS-wide keywords first.
pub fn parse_list_style(raw: &str) -> Option<Vec<(&'static str, String)>> {
    let words = css_words(raw.trim());
    if words.is_empty() {
        return None;
    }
    let mut type_ = None::<String>;
    let mut image = None::<String>;
    let mut position = None::<String>;
    let mut none_count = 0usize;
    for word in words {
        let lower = word.to_ascii_lowercase();
        if matches!(lower.as_str(), "inside" | "outside") {
            if position.replace(word.to_owned()).is_some() {
                return None;
            }
        } else if lower == "none" {
            none_count += 1;
            if none_count > 2 {
                return None;
            }
        } else if lower.starts_with("url(")
            || lower.starts_with("image(")
            || lower.starts_with("image-set(")
            || lower.starts_with("-webkit-image-set(")
            || lower.contains("gradient(")
        {
            if image.replace(word.to_owned()).is_some() {
                return None;
            }
        } else if (lower.contains('(') && !lower.starts_with("symbols("))
            || type_.replace(word.to_owned()).is_some()
        {
            return None;
        }
    }
    match none_count {
        0 => {}
        1 => {
            if type_.is_some() && image.is_none() {
                image = Some("none".to_owned());
            } else if image.is_some() && type_.is_none() {
                type_ = Some("none".to_owned());
            } else if type_.is_none() && image.is_none() {
                type_ = Some("none".to_owned());
                image = Some("none".to_owned());
            } else {
                return None;
            }
        }
        2 => {
            if type_.is_some() || image.is_some() {
                return None;
            }
            type_ = Some("none".to_owned());
            image = Some("none".to_owned());
        }
        _ => return None,
    }
    Some(vec![
        (
            "list-style-type",
            type_.unwrap_or_else(|| "disc".to_owned()),
        ),
        (
            "list-style-position",
            position.unwrap_or_else(|| "outside".to_owned()),
        ),
        (
            "list-style-image",
            image.unwrap_or_else(|| "none".to_owned()),
        ),
    ])
}
