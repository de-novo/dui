//! The parts of `border` and `outline`.

use super::words::css_words;

pub(crate) fn color_like(word: &str) -> bool {
    let lower = word.trim().to_ascii_lowercase();
    if lower == "currentcolor" || crate::value::system_color_keyword(word).is_some() {
        return true;
    }
    if crate::value::color(word).is_some() {
        return true;
    }
    for prefix in [
        "rgb(",
        "rgba(",
        "hsl(",
        "hsla(",
        "hwb(",
        "lab(",
        "lch(",
        "oklab(",
        "oklch(",
        "color(",
        "color-mix(",
        "contrast-color(",
        "device-cmyk(",
        "light-dark(",
    ] {
        if lower.starts_with(prefix) && lower.ends_with(')') && lower.len() > prefix.len() {
            return true;
        }
    }
    false
}

pub(crate) struct BorderParts<'a> {
    pub(crate) width: Option<&'a str>,
    pub(crate) style: Option<&'a str>,
    pub(crate) color: Option<&'a str>,
}

pub(crate) fn parse_border_parts(raw: &str) -> Option<BorderParts<'_>> {
    let mut out = BorderParts {
        width: None,
        style: None,
        color: None,
    };
    let words = css_words(raw);
    if words.is_empty() || words.len() > 3 {
        return None;
    }
    for word in words {
        let lower = word.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "none"
                | "hidden"
                | "dotted"
                | "dashed"
                | "solid"
                | "double"
                | "groove"
                | "ridge"
                | "inset"
                | "outset"
        ) {
            if out.style.replace(word).is_some() {
                return None;
            }
        } else if crate::value::border_width_keyword_px(&lower).is_some()
            || crate::value::length(word).is_some()
        {
            if out.width.replace(word).is_some() {
                return None;
            }
        } else if color_like(word) {
            if out.color.replace(word).is_some() {
                return None;
            }
        } else {
            return None;
        }
    }
    Some(out)
}

pub(super) struct OutlineParts<'a> {
    pub(in crate::cascade) width: Option<&'a str>,
    pub(in crate::cascade) style: Option<&'a str>,
    pub(in crate::cascade) color: Option<&'a str>,
}

/// CSS Basic User Interface 4 §3.1: `<'outline-width'> || <'outline-style'> ||
/// <'outline-color'>`. The shorthand deliberately does not write `outline-offset`.
/// `auto` is ambiguous between the style and the color: a lone `auto`, or `auto` with
/// a width but no explicit color, sets both outline-style and outline-color; `auto`
/// with an explicit color sets only the style. `auto` together with an explicit line
/// style cannot mean anything and the declaration is invalid, matching the reference
/// engine.
pub(super) fn parse_outline_parts(raw: &str) -> Option<OutlineParts<'_>> {
    let mut width = None;
    let mut style = None;
    let mut color = None;
    let mut auto = None;
    let words = css_words(raw);
    if words.is_empty() || words.len() > 3 {
        return None;
    }
    for word in words {
        let lower = word.to_ascii_lowercase();
        if lower == "auto" {
            if auto.replace(word).is_some() {
                return None;
            }
        } else if matches!(
            lower.as_str(),
            "none"
                | "dotted"
                | "dashed"
                | "solid"
                | "double"
                | "groove"
                | "ridge"
                | "inset"
                | "outset"
        ) {
            if style.replace(word).is_some() {
                return None;
            }
        } else if crate::value::border_width_keyword_px(&lower).is_some()
            || crate::value::length(word).is_some()
        {
            if width.replace(word).is_some() {
                return None;
            }
        } else if color_like(word) {
            if color.replace(word).is_some() {
                return None;
            }
        } else {
            return None;
        }
    }
    if let Some(auto_word) = auto {
        if style.is_some() {
            return None;
        }
        // Without a color the ring has the initial one, `currentcolor`, as in Chrome.
        style = Some(auto_word);
    }
    Some(OutlineParts {
        width,
        style,
        color,
    })
}
