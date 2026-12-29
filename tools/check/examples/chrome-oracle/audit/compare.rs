//! Whether a computed value of Chrome shows what the model declares.

use super::{color, fill};
use crate::js::{self, SPACE};
use regex::Regex;
use std::{collections::BTreeSet, sync::LazyLock};

type Pattern = LazyLock<Option<Regex>>;

static PIXELS: Pattern = LazyLock::new(|| Regex::new(r"^(-?[0-9.]+)px$").ok());

fn pixels(text: &str) -> Option<f64> {
    let found = PIXELS.as_ref()?.captures(text)?;
    Some(js::parse_float(&found[1]))
}

/// The non-empty items between separators that are outside parentheses.
pub fn split_top_level(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0_usize;
    let mut start = 0;
    for (at, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&text[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
        .into_iter()
        .map(js::trim)
        .filter(|part| !part.is_empty())
        .collect()
}

struct Shadow {
    inset: bool,
    lengths: [f64; 4],
    color: Option<color::Color>,
}

fn shadow(text: &str) -> Option<Shadow> {
    static COLOR: Pattern = LazyLock::new(|| {
        Regex::new(r"(?i)(?:rgba?|oklab|oklch|color)\([^()]*\)|#[0-9a-f]{3,8}(?-u:\b)").ok()
    });
    static LENGTH: Pattern =
        LazyLock::new(|| Regex::new(&format!(r"(?:^|{SPACE})(-?[0-9.]+)px(?-u:\b)")).ok());
    static INSET: Pattern = LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)inset(?-u:\b)").ok());
    let color = COLOR.as_ref()?.find(text);
    let rest = match color {
        Some(color) => format!("{} {}", &text[..color.start()], &text[color.end()..]),
        None => text.to_owned(),
    };
    let found: Vec<_> = LENGTH
        .as_ref()?
        .captures_iter(&rest)
        .map(|found| js::parse_float(&found[1]))
        .collect();
    if !(2..=4).contains(&found.len()) {
        return None;
    }
    let mut lengths = [0.; 4];
    lengths[..found.len()].copy_from_slice(&found);
    Some(Shadow {
        inset: INSET.as_ref()?.is_match(&rest),
        lengths,
        color: color.and_then(|color| color::parse(color.as_str())),
    })
}

/// `None` when one side is no list of shadows.
fn shadows_match(expected: &str, actual: &str) -> Option<bool> {
    static LENGTH: Pattern = LazyLock::new(|| Regex::new(r"[0-9]px(?-u:\b)").ok());
    let layers = |text: &str| -> Option<Vec<Shadow>> {
        LENGTH
            .as_ref()
            .is_some_and(|length| length.is_match(text))
            .then(|| split_top_level(text).into_iter().map(shadow).collect())?
    };
    let (expected, actual) = (layers(expected)?, layers(actual)?);
    let same = |(a, b): (&Shadow, &Shadow)| {
        a.inset == b.inset
            && !a
                .lengths
                .iter()
                .zip(&b.lengths)
                .any(|(a, b)| (a - b).abs() > 0.51)
            && match (&a.color, &b.color) {
                (Some(a), Some(b)) => color::distance(a, b) <= 2.5,
                (None, None) => true,
                (Some(_), None) | (None, Some(_)) => false,
            }
    };
    Some(expected.len() == actual.len() && expected.iter().zip(&actual).all(same))
}

/// The family without quotes. BlinkMacSystemFont is Chromium's legacy alias for system-ui.
/// Chrome also serializes that alias as a quoted family, while the authored alias may be
/// unquoted; compare the selected family rather than serialization trivia.
fn family(text: &str) -> String {
    let name = js::collapse(text).to_lowercase();
    let bare = ['"', '\'']
        .into_iter()
        .find(|quote| name.starts_with(*quote) && name.ends_with(*quote))
        .map_or(name.as_str(), |_| {
            name.get(1..name.len() - 1).unwrap_or_default()
        });
    match bare {
        "blinkmacsystemfont" => "system-ui".to_owned(),
        name => name.to_owned(),
    }
}

fn unique(names: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    names.filter(|name| seen.insert(name.clone())).collect()
}

/// The families of a declaration, in order.
pub fn family_names(text: &str) -> Vec<String> {
    unique(
        split_top_level(text)
            .into_iter()
            .map(family)
            .filter(|name| !name.is_empty()),
    )
}

/// The families of a list with at least one comma, which may stand inside quotes.
fn family_list(text: &str) -> Option<Vec<String>> {
    if !text.contains(',') {
        return None;
    }
    let mut quote = None;
    let parts = text.split(|c| {
        match quote {
            Some(open) if c == open => quote = None,
            None if matches!(c, '"' | '\'') => quote = Some(c),
            Some(_) | None => {}
        }
        c == ',' && quote.is_none()
    });
    Some(unique(parts.map(family)))
}

/// A keyword without the differences in how CSS and the model write it.
fn keyword(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value
        .chars()
        .filter(|c| !js::is_space(*c) && !matches!(c, '"' | '\''))
        .peekable();
    while let Some(c) = chars.next() {
        match chars.peek() {
            Some(next) if c == '-' && next.is_ascii_lowercase() => {
                out.push(next.to_ascii_uppercase());
                chars.next();
            }
            Some(_) | None => out.push(c),
        }
    }
    out.strip_prefix("flow").unwrap_or(&out).to_lowercase()
}

/// CSS repeats the list of these properties to match the number of layers, which
/// background-image sets (so it is not one of them). A single model value is therefore
/// equivalent to a computed list made only of that value.
const REPEATED: [&str; 7] = [
    "backgroundAttachment",
    "backgroundBlendMode",
    "backgroundClip",
    "backgroundOrigin",
    "backgroundPosition",
    "backgroundRepeat",
    "backgroundSize",
];

pub fn matches(expected: &str, actual: &str, property: &str) -> bool {
    if property == "fontFamily"
        && let (Some(expected), Some(actual)) = (family_list(expected), family_list(actual))
    {
        return expected == actual;
    }
    if expected.contains('\n') {
        return fill::matches(expected, actual);
    }
    if let (Some(expected), Some(actual)) = (color::parse(expected), color::parse(actual)) {
        return color::distance(&expected, &actual) <= 2.5;
    }
    if let Some(same) = shadows_match(expected, actual) {
        return same;
    }
    // Chromium serializes a computed letter-spacing of zero as `normal`, whether the
    // declaration was `normal`, `0` or `0px`, so a zero model length matches it and any
    // other length does not.
    if property == "letterSpacing"
        && actual == "normal"
        && let Some(px) = pixels(expected)
    {
        return px == 0.;
    }
    if let (Some(expected), Some(actual)) = (pixels(expected), pixels(actual)) {
        return (expected - actual).abs() <= 0.51;
    }
    let expected = keyword(expected);
    if REPEATED.contains(&property) {
        let layers = split_top_level(actual);
        if layers.len() > 1 && layers.iter().all(|layer| keyword(layer) == expected) {
            return true;
        }
    }
    expected == keyword(actual)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_match_across_serializations() {
        for (property, expected, actual, same) in [
            ("width", "16px", "16.5px", true),
            ("width", "16px", "16.52px", false),
            ("color", "#fff", "rgb(255, 255, 255)", true),
            ("color", "#fff", "rgba(255, 255, 255, 0.98)", false),
            ("letterSpacing", "-0px", "normal", true),
            ("letterSpacing", "0.1px", "normal", false),
            ("display", "flowRoot", "flow-root", true),
            ("display", "inline-flex", "inlineFlex", true),
            (
                "backgroundClip",
                "borderBox",
                "border-box, border-box",
                true,
            ),
            ("backgroundClip", "borderBox", "border-box, text", false),
            ("transitionProperty", "all", "all, all", false),
            ("fontFamily", "\"A, B\", C", "\"a,  b\", 'c'", true),
            ("fontFamily", "A, B", "B, A", false),
            ("fontFamily", "Inter", "\"Inter\"", true),
        ] {
            assert_eq!(
                matches(expected, actual, property),
                same,
                "{property} {expected} {actual}"
            );
        }
    }

    #[test]
    fn shadows_compare_layer_by_layer() {
        let black = "rgba(0, 0, 0, 0.1) 0px 1px 2px 0px";
        for (expected, actual, same) in [
            ("0px 1px 2px rgba(0, 0, 0, 0.1)", black, Some(true)),
            ("inset 0px 1px 2px rgba(0, 0, 0, 0.1)", black, Some(false)),
            ("0px 2px 2px rgba(0, 0, 0, 0.1)", black, Some(false)),
            ("0px 1px 2px rgba(0, 0, 0, 0.2)", black, Some(false)),
            ("0px 1px 2px", black, Some(false)),
            ("0px 1px, 0px 1px", "0px 1px", Some(false)),
            ("none", black, None),
            ("3px", black, None),
        ] {
            assert_eq!(shadows_match(expected, actual), same, "{expected}");
        }
    }

    #[test]
    fn family_names_are_unique_and_unquoted() {
        assert_eq!(
            family_names("BlinkMacSystemFont, 'system-ui',  \"Noto  Sans\", ,serif"),
            ["system-ui", "noto sans", "serif"]
        );
    }
}
