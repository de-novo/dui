//! Sizes and aspect ratios.

use super::length::{length, nonnegative_length};
use super::spacing::uniform_length;
use dui_core::source_model as m;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

/// Parse CSS Box Sizing `aspect-ratio` into its positive width/height quotient.
/// `auto` alone is the initial keyword; `auto <ratio>` keeps the ratio because it is
/// the preferred fallback when no intrinsic ratio exists. Other grammar stays unsupported.
pub fn aspect_ratio(raw: &str) -> Option<V> {
    let words: Vec<&str> = raw.split_ascii_whitespace().collect();
    let (has_auto, ratio_words) = match words.as_slice() {
        [one] if one.eq_ignore_ascii_case("auto") => {
            return Some(V::Keyword {
                value: "auto".into(),
            });
        }
        [first, rest @ ..] if first.eq_ignore_ascii_case("auto") => (true, rest),
        rest => (false, rest),
    };
    let mut ratio_text: String = ratio_words.concat();
    if ratio_text.is_empty() {
        return None;
    }
    if has_auto && ratio_text.starts_with('/') {
        ratio_text.remove(0);
    }
    let ratio = if let Some((width, height)) = ratio_text.split_once('/') {
        let width = width.parse::<f64>().ok()?;
        let height = height.parse::<f64>().ok()?;
        if width > 0.0 && height > 0.0 {
            width / height
        } else {
            return None;
        }
    } else {
        ratio_text.parse::<f64>().ok()?
    };
    (ratio.is_finite() && ratio > 0.0).then_some(V::Number { value: ratio })
}

pub fn size_property(name: &str) -> Option<P> {
    Some(match name {
        "width" => P::Width,
        "height" => P::Height,
        "border-width" => P::BorderWidth,
        "min-width" => P::MinWidth,
        "max-width" => P::MaxWidth,
        "min-height" => P::MinHeight,
        "max-height" => P::MaxHeight,
        _ => return None,
    })
}

pub fn size_value(property: P, raw: &str) -> Option<V> {
    let raw = raw.trim();
    if property == P::BorderWidth {
        return uniform_length(raw, 4, false);
    }
    if raw.eq_ignore_ascii_case("fit-content")
        && matches!(property, P::Width | P::Height | P::MinWidth)
    {
        return Some(V::Keyword {
            value: "fit".into(),
        });
    }
    // CSS Sizing 3 §4.1: the intrinsic size keywords are union-model size
    // vocabulary under their specification spellings.
    if matches!(
        raw.to_ascii_lowercase().as_str(),
        "max-content" | "min-content"
    ) {
        return Some(V::Keyword {
            value: raw.to_ascii_lowercase(),
        });
    }
    if raw.eq_ignore_ascii_case("auto") && !matches!(property, P::MaxWidth | P::MaxHeight) {
        return Some(V::Keyword {
            value: "auto".into(),
        });
    }
    if raw.eq_ignore_ascii_case("none") && matches!(property, P::MaxWidth | P::MaxHeight) {
        return Some(V::Keyword {
            value: "none".into(),
        });
    }
    if raw.parse::<f64>().ok() == Some(0.) {
        return Some(V::Length {
            value: 0.,
            unit: m::LengthUnit::Px,
        });
    }
    length(raw).filter(nonnegative_length)
}

/// Whether the SVG `width` or `height` attribute certainly holds no size. The attribute takes
/// a number, a length, a percentage or a keyword of the CSS property (SVG 2 §7.2 and §8.9);
/// negative sizes and other words are invalid, such as the `NaN` that a script writes before it
/// knows its numbers. An invalid attribute has no effect at all. A function or an unknown unit
/// stays open: `false` does not mean that the value is valid.
pub fn invalid_svg_size_attribute(raw: &str) -> bool {
    const KEYWORDS: [&str; 11] = [
        "auto",
        "contain",
        "fit-content",
        "inherit",
        "initial",
        "max-content",
        "min-content",
        "revert",
        "revert-layer",
        "stretch",
        "unset",
    ];
    let value = raw.trim();
    if value.starts_with(|first: char| first.is_ascii_alphabetic()) {
        let word = value
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '%'));
        return word
            && !KEYWORDS
                .iter()
                .any(|keyword| value.eq_ignore_ascii_case(keyword));
    }
    value.parse::<f64>().is_ok_and(|number| number < 0.0)
}

pub fn grow_factor(raw: &str) -> Option<V> {
    raw.trim()
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && *n >= 0.)
        .map(|value| V::Number { value })
}
