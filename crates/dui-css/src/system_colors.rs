//! Chromium system color measurements for css-color-4 §6.2 keywords.
//!
//! The exact system colors are user-agent-defined, so they are recorded here as
//! measured official-engine data (the same method as the user-agent baseline
//! measurements), never as guessed values. Both color schemes are recorded because
//! css-color-4 computes system colors against the element's used color scheme.

use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const CHROMIUM_SYSTEM_COLORS_VERSION: u32 = 1;
pub const CHROMIUM_SYSTEM_COLORS_PATH: &str =
    "dui-css/rules/browser-chromium-system-colors.v1.json";
pub const CHROMIUM_SYSTEM_COLORS_JSON: &str =
    include_str!("../rules/browser-chromium-system-colors.v1.json");

pub struct SystemColors {
    pub light: BTreeMap<String, String>,
    pub dark: BTreeMap<String, String>,
}

/// Parse the embedded table with the same line-oriented reader as the property tables:
/// the checked-in file is generated in one stable pretty-printed shape, the unit tests
/// re-verify the entries, and this crate's production code stays free of serialization
/// dependencies. Table string values never contain quotes, backslashes or newlines.
fn parse_colors() -> SystemColors {
    let mut out = SystemColors {
        light: BTreeMap::new(),
        dark: BTreeMap::new(),
    };
    let mut scheme = "";
    for raw_line in CHROMIUM_SYSTEM_COLORS_JSON.lines() {
        let line = raw_line.trim();
        if line == "\"light\": {" {
            scheme = "light";
            continue;
        }
        if line == "\"dark\": {" {
            scheme = "dark";
            continue;
        }
        if line.starts_with('}') {
            scheme = "";
            continue;
        }
        if scheme.is_empty() {
            continue;
        }
        let cleaned = line.trim_end_matches(',');
        let Some((key, value)) = cleaned.split_once(": ") else {
            continue;
        };
        let (Some(keyword), Some(hex)) = (
            key.strip_prefix('"')
                .and_then(|rest| rest.strip_suffix('"')),
            value
                .strip_prefix('"')
                .and_then(|rest| rest.strip_suffix('"')),
        ) else {
            continue;
        };
        let target = if scheme == "light" {
            &mut out.light
        } else {
            &mut out.dark
        };
        target.insert(keyword.to_ascii_lowercase(), hex.to_owned());
    }
    out
}

fn table() -> &'static SystemColors {
    static TABLE: OnceLock<SystemColors> = OnceLock::new();
    TABLE.get_or_init(parse_colors)
}

/// The measured engine color of one css-color-4 system color keyword in one color
/// scheme, ASCII-case-insensitive. `None` for anything that is not a system color.
pub fn chromium_system_color(keyword: &str, dark: bool) -> Option<&'static str> {
    let lower = keyword.to_ascii_lowercase();
    let table = table();
    let entries = if dark { &table.dark } else { &table.light };
    entries.get(&lower).map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_css_color_4_keyword_is_measured_in_both_schemes() {
        for keyword in [
            "canvas",
            "canvastext",
            "linktext",
            "visitedtext",
            "activetext",
            "buttonface",
            "buttontext",
            "buttonborder",
            "field",
            "fieldtext",
            "highlight",
            "highlighttext",
            "selecteditem",
            "selecteditemtext",
            "mark",
            "marktext",
            "graytext",
            "accentcolor",
            "accentcolortext",
        ] {
            assert!(
                chromium_system_color(keyword, false).is_some(),
                "{keyword} light"
            );
            assert!(
                chromium_system_color(keyword, true).is_some(),
                "{keyword} dark"
            );
        }
        for keyword in table().light.keys() {
            assert!(
                crate::value::system_color_keyword(keyword).is_some(),
                "parser recognizes measured css-color-4 keyword {keyword}"
            );
        }
        // Case folding: spec keywords are ASCII-case-insensitive.
        assert_eq!(
            chromium_system_color("CanvasText", false),
            chromium_system_color("canvastext", false)
        );
        // Non system colors never resolve.
        assert!(chromium_system_color("red", false).is_none());
        assert!(chromium_system_color("currentcolor", false).is_none());
        assert!(crate::value::system_color_keyword("red").is_none());
        assert!(crate::value::system_color_keyword("currentcolor").is_none());
    }
}
