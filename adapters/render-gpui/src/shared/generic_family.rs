//! The family list as Chrome on macOS reads it, before the shared painter maps generic
//! names to installed fonts.
//!
//! Measured in Chrome for Testing 159 on macOS by comparing text widths with named
//! families: `cursive`, `fantasy` and `math` use Apple Chancery, Papyrus and STIX Two Math.
//! Chrome does not know `-apple-system`, `ui-serif`, `ui-sans-serif`, `ui-monospace`,
//! `ui-rounded` or the hidden system families `SF Mono` and `.SF NS Mono` by name, so
//! they match nothing and the next family in the list applies (CSS Fonts 4 §5.1 only
//! defines the `ui-*` names as optional generic families).

#[cfg(not(target_family = "wasm"))]
const NAMED_GENERICS: [(&str, &str); 3] = [
    ("cursive", "Apple Chancery"),
    ("fantasy", "Papyrus"),
    ("math", "STIX Two Math"),
];
/// The browser build uses its bundled fallback font for every generic name.
#[cfg(target_family = "wasm")]
const NAMED_GENERICS: [(&str, &str); 0] = [];

const UNKNOWN_TO_CHROME: [&str; 7] = [
    "-apple-system",
    "ui-serif",
    "ui-sans-serif",
    "ui-monospace",
    "ui-rounded",
    "sf mono",
    ".sf ns mono",
];

/// The family list without the names Chrome does not match, and with the generic names
/// it maps to a named installed font replaced by that name.
pub(super) fn chrome_family_stack(stack: &str) -> String {
    stack
        .split(',')
        .filter_map(|raw| {
            let name = raw.trim().trim_matches('"').trim_matches('\'');
            let lower = name.to_ascii_lowercase();
            if UNKNOWN_TO_CHROME.contains(&lower.as_str()) {
                return None;
            }
            if crate::installed_fonts::web_fonts() {
                return Some(raw.trim().to_owned());
            }
            Some(
                NAMED_GENERICS
                    .iter()
                    .find(|(generic, _)| *generic == lower)
                    .map_or_else(|| raw.trim().to_owned(), |(_, named)| (*named).to_owned()),
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_chrome_does_not_match_fall_through_to_the_next_family() {
        assert_eq!(
            chrome_family_stack("ui-monospace, \"SF Mono\", Menlo, monospace"),
            "Menlo, monospace"
        );
        assert_eq!(chrome_family_stack("-apple-system, system-ui"), "system-ui");
        #[cfg(not(target_family = "wasm"))]
        assert_eq!(chrome_family_stack("cursive"), "Apple Chancery");
    }
}
