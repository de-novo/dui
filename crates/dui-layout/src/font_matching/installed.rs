//! The installed font that Chrome on Linux draws a family in when the machine does not have
//! it, as the font configuration of the system (`fc-match`) names it.
//!
//! Measured in Chrome 159.0.8154.112 with an English interface, on a machine with Liberation
//! Sans, Liberation Serif and JetBrains Mono, but without Arial, Times New Roman and Menlo:
//!
//! - `Arial`, `Helvetica`, `Times New Roman` and `Courier New` are drawn in the Liberation font
//!   of the same widths, `sans-serif` as Arial, and `serif` and the standard font as Times New
//!   Roman. `monospace` and `system-ui` are what the configuration gives for these names.
//! - The configuration has an answer for `Menlo`, `Consolas` and `Georgia` too, but Chrome
//!   passes over such a family. Only a font of the same widths stands in for another.

/// Families with the same widths, the ones that are often missing first. The pairs are those of
/// fontconfig's `30-metric-aliases.conf`.
const SAME_WIDTHS: [(&[&str], &[&str]); 3] = [
    (&["arial", "helvetica"], &["Liberation Sans", "Arimo"]),
    (
        &["times new roman", "times"],
        &["Liberation Serif", "Tinos"],
    ),
    (&["courier new", "courier"], &["Liberation Mono", "Cousine"]),
];

/// What the machine knows about its fonts.
pub struct System<'a> {
    pub installed: &'a dyn Fn(&str) -> bool,
    /// The family that the font configuration gives for a name.
    pub matched: &'a dyn Fn(&'static str) -> Option<String>,
}

impl System<'_> {
    /// The family that draws text in `name`, which is itself when nothing stands in for it.
    pub(super) fn named(&self, name: &str) -> String {
        let lower = name.to_ascii_lowercase();
        let stand_in = SAME_WIDTHS.iter().find_map(|(names, fonts)| {
            let asked = names.iter().find(|known| **known == lower)?;
            if (self.installed)(name) {
                return None;
            }
            let matched = (self.matched)(asked)?;
            fonts.contains(&matched.as_str()).then_some(matched)
        });
        stand_in.unwrap_or_else(|| name.to_owned())
    }

    /// The family of a generic name that the configuration alone decides.
    pub(super) fn generic(&self, name: &'static str) -> Option<String> {
        (self.matched)(name).filter(|family| (self.installed)(family))
    }
}

// The family list as Chrome on macOS reads it, before the shared painter maps generic
// names to installed fonts.
//
// Measured in Chrome for Testing 159 on macOS by comparing text widths with named
// families: `cursive`, `fantasy` and `math` use Apple Chancery, Papyrus and STIX Two Math.
// Chrome does not know `-apple-system`, `ui-serif`, `ui-sans-serif`, `ui-monospace`,
// `ui-rounded` or the hidden system families `SF Mono` and `.SF NS Mono` by name, so
// they match nothing and the next family in the list applies (CSS Fonts 4 §5.1 only
// defines the `ui-*` names as optional generic families).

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
pub fn chrome_family_stack(stack: &str, packaged: bool) -> String {
    stack
        .split(',')
        .filter_map(|raw| {
            let name = raw.trim().trim_matches('"').trim_matches('\'');
            let lower = name.to_ascii_lowercase();
            if UNKNOWN_TO_CHROME.contains(&lower.as_str()) {
                return None;
            }
            if packaged {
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

/// Whether a family name in small letters stands for the font of the system.
pub fn is_system_font(name: &str) -> bool {
    matches!(
        name,
        "system-ui" | "-apple-system" | "blinkmacsystemfont" | "ui-sans-serif"
    )
}

/// The families on a machine that draws with its own fonts. `system` says what stands in for
/// those of a web page that it lacks.
pub fn installed_family_names(stack: &str, web: bool, system: Option<&System>) -> Vec<String> {
    let mut families = requested_names(stack, system);
    let named = |name: &str| system.map_or_else(|| name.to_owned(), |system| system.named(name));
    let serif = named("Times New Roman");
    if web {
        if !families.contains(&serif) {
            families.push(serif);
        }
    } else if families.is_empty() {
        families.push(named("Arial"));
    }
    families
}

/// Only families requested by the model. The server must not offer an implicit fallback.
pub fn requested_names(stack: &str, system: Option<&System>) -> Vec<String> {
    let mut families = Vec::new();
    let stack = &chrome_family_stack(stack, false);
    let named = |name: &str| system.map_or_else(|| name.to_owned(), |system| system.named(name));
    let generic = |name: &'static str, own: &str| {
        (system.and_then(|system| system.generic(name))).unwrap_or_else(|| own.to_owned())
    };
    let (sans, serif) = (named("Arial"), named("Times New Roman"));
    for raw in stack.split(',') {
        let name = raw.trim().trim_matches('"').trim_matches('\'');
        if name.is_empty() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        let mapped = match lower.as_str() {
            "blinkmacsystemfont" if system.is_some() => continue,
            font if is_system_font(font) => generic("system-ui", ".SystemUIFont"),
            "sans-serif" => sans.clone(),
            "ui-monospace" | "sf mono" | ".sf ns mono" | "monospace" => {
                generic("monospace", "Menlo")
            }
            "serif" | "ui-serif" => serif.clone(),
            _ => named(name),
        };
        if !families.iter().any(|family: &String| family == &mapped) {
            families.push(mapped);
        }
    }
    families
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_passes_over_blink_before_arial_without_changing_system_ui() {
        let linux = System {
            installed: &|name| matches!(name, "Liberation Sans" | "DejaVu Sans"),
            matched: &|name| {
                Some(
                    if name == "system-ui" {
                        "DejaVu Sans"
                    } else {
                        "Liberation Sans"
                    }
                    .into(),
                )
            },
        };
        let stack = "-apple-system, BlinkMacSystemFont, Arial, sans-serif";
        assert_eq!(
            installed_family_names(stack, true, Some(&linux))[0],
            "Liberation Sans"
        );
        assert_eq!(
            installed_family_names("ui-sans-serif, system-ui", true, Some(&linux))[0],
            "DejaVu Sans"
        );
        assert_eq!(
            installed_family_names(stack, true, None)[0],
            ".SystemUIFont"
        );
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn blink_does_not_hide_a_web_monospace_face_on_linux() {
        assert_eq!(
            crate::font_matching::packaged_family("BlinkMacSystemFont, monospace"),
            crate::font_matching::WEB_MONO
        );
    }
}
