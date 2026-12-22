//! The parts of `border` and `outline`.

use super::expansion::Expansion;
use crate::cascade::typed_value::typed_value;
use crate::css_text::css_words;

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

/// `border`, the border of one physical or logical side, and of one logical axis.
pub(super) fn expand_border(name: &str, sides: &[&str], expansion: &mut Expansion<'_>) {
    let Some(parts) = parse_border_parts(expansion.value) else {
        return expansion.fail_shorthand(name);
    };
    for side in sides {
        for (part, found, initial) in [
            ("width", parts.width, "medium"),
            ("style", parts.style, "none"),
            ("color", parts.color, "currentcolor"),
        ] {
            let property = format!("border-{side}-{part}");
            match found {
                Some(token) => expansion.set(&property, token),
                None => expansion.reset_value(&property, typed_value(part, initial)),
            }
        }
    }
    if name == "border" {
        for (property, initial) in crate::border_image::LONGHANDS {
            expansion.reset(property, initial);
        }
    }
}

/// One of width, style and colour on both sides of a logical axis.
pub(super) fn expand_border_axis(name: &str, expansion: &mut Expansion<'_>) {
    let axis = if name.contains("-inline-") {
        "inline"
    } else {
        "block"
    };
    let part = name.rsplit('-').next().unwrap_or(name);
    let words = css_words(expansion.value);
    let (start, end) = match words.as_slice() {
        [both] => (*both, *both),
        [start, end] => (*start, *end),
        _ => return expansion.fail_shorthand(name),
    };
    if !words.iter().all(|word| border_part_word(part, word)) {
        return expansion.fail_shorthand(name);
    }
    expansion.set(&format!("border-{axis}-start-{part}"), start);
    expansion.set(&format!("border-{axis}-end-{part}"), end);
}

fn border_part_word(part: &str, word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    match part {
        "width" => {
            crate::value::border_width_keyword_px(&lower).is_some()
                || crate::value::length(word).is_some()
        }
        "style" => matches!(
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
        ),
        _ => color_like(word),
    }
}

pub(super) fn expand_outline(name: &str, expansion: &mut Expansion<'_>) {
    let Some(parts) = parse_outline_parts(expansion.value) else {
        return expansion.fail_shorthand(name);
    };
    expansion.set_or_reset("outline-width", parts.width, "medium");
    expansion.set_or_reset("outline-style", parts.style, "none");
    expansion.set_or_reset("outline-color", parts.color, "auto");
}

pub(super) fn expand_border_image(name: &str, expansion: &mut Expansion<'_>) {
    let Some(parts) = crate::border_image::split_shorthand(expansion.value) else {
        return expansion.fail_shorthand(name);
    };
    for ((property, initial), part) in crate::border_image::LONGHANDS.iter().zip(parts) {
        expansion.set_or_reset(property, part.as_deref(), initial);
    }
}

/// `-webkit-mask-box-image`, which keeps the middle slice whether or not it says `fill`.
pub(super) fn expand_mask_box_image(name: &str, expansion: &mut Expansion<'_>) {
    let Some(mut parts) = crate::border_image::split_shorthand(expansion.value) else {
        return expansion.fail_shorthand(name);
    };
    if let [_, Some(slice), ..] = &mut parts
        && !slice.to_ascii_lowercase().contains("fill")
    {
        slice.push_str(" fill");
    }
    for ((property, initial), part) in crate::mask_border::LONGHANDS.iter().zip(parts) {
        expansion.set_or_reset(property, part.as_deref(), initial);
    }
}
