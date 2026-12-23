//! The width, style and colour words of one border.

use crate::css_text::css_words;
use crate::value::color_like;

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
