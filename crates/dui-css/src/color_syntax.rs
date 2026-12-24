//! Which colors are written in the syntax that came after sRGB (CSS Color 4 §12.1).

use crate::value::color;
use dui_core::source_model::StyleValue;

/// The color functions whose colors blend in Oklab when nothing else is said.
const MODERN: [&str; 7] = [
    "color",
    "color-mix",
    "device-cmyk",
    "lab",
    "lch",
    "oklab",
    "oklch",
];

/// Whether the text writes some color with a newer function or relative to another color.
pub fn is_modern(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    text.match_indices('(').any(|(at, _)| {
        let word = |c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_');
        let name = text[..at].rsplit(word).next().unwrap_or_default();
        MODERN.contains(&name)
            || matches!(name, "rgb" | "rgba" | "hsl" | "hsla" | "hwb")
                && text[at + 1..].trim_start().starts_with("from ")
    })
}

/// The computed Oklab form of a color, which keeps what lies outside sRGB.
pub fn in_oklab(text: &str) -> Option<String> {
    match color(&format!("color-mix(in oklab, {text}, {text})"))? {
        StyleValue::Color { css, .. } => css,
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{in_oklab, is_modern};

    #[test]
    fn newer_functions_are_told_from_the_old_ones() {
        for text in [
            "oklch(0.7 0.2 30)",
            "1px solid LAB(50 0 0)",
            "color-mix(in srgb, red, blue)",
            "rgb(from red r g b)",
        ] {
            assert!(is_modern(text), "{text}");
        }
        for text in ["#fff", "rgb(1 2 3)", "hsl(10 90% 50%)", "var(--color)"] {
            assert!(!is_modern(text), "{text}");
        }
    }

    #[test]
    fn a_color_has_an_exact_oklab_form() {
        let text = in_oklab("oklch(0.7 0.2 30)").expect("a form");
        assert!(text.starts_with("oklab(0.7 0.1732"), "{text}");
        assert!(in_oklab("#ff0000").expect("a form").starts_with("oklab("));
        assert_eq!(in_oklab("var(--x)"), None);
    }
}
