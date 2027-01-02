//! Which settings of the Astro configuration move or add pages. dui does not run the
//! configuration, so it names them and does not guess what they do.

use dui_core::source_model::Diagnostic;
use serde_json::Value;
use std::path::Path;

pub(crate) const UNREAD: &str = "route-settings-unread";
const NAMES: [&str; 4] = ["srcDir", "base", "trailingSlash", "i18n"];

/// The configuration file of the project and those of its settings that dui does not read.
pub(super) fn unread(root: &Path) -> (String, Vec<&'static str>) {
    let stacks = crate::stacks::by_adapter("astro");
    let detections = stacks.filter_map(|stack| stack.detection.as_ref());
    let names = detections.flat_map(|found| {
        let extensions = &found.config_extensions;
        found.config_prefixes.iter().flat_map(move |prefix| {
            extensions
                .iter()
                .map(move |extension| format!("{prefix}.{extension}"))
        })
    });
    for name in names {
        if let Ok(text) = std::fs::read_to_string(root.join(&name)) {
            let given = own_settings(&text);
            let given = NAMES.into_iter().filter(|name| given.contains(name));
            return (name, given.collect());
        }
    }
    (String::new(), Vec::new())
}

/// Why the project has no page where dui looks.
pub(super) fn no_pages(root: &Path) -> String {
    let (config, unread) = unread(root);
    if unread.contains(&"srcDir") {
        return format!(
            "No page found in src/pages. {config} sets srcDir, which dui does not read. Build the project and run `dui map` again: with dist/ the pages come from the build"
        );
    }
    "Astro static build is missing: dist/, and no page was found in src/pages. Build the project, or run `dui map` in the folder of the app".to_owned()
}

/// The setting that a map says once at its top, from what was found in the sources.
pub(crate) fn note(diagnostics: &[Diagnostic]) -> Option<Value> {
    let found = diagnostics.iter().find(|found| found.code == UNREAD)?;
    Some(serde_json::json!({"status": "settings-unread", "reason": found.message}))
}

/// The keys of the configuration object itself, not those of an object in it.
fn own_settings(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut keys = Vec::new();
    let mut braces = 0;
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        let rest = &text[at..];
        let length = match byte {
            b'/' if rest.starts_with("//") => rest.find('\n').unwrap_or(rest.len()),
            b'/' if rest.starts_with("/*") => rest.find("*/").map_or(rest.len(), |end| end + 2),
            b'"' | b'\'' | b'`' => quoted(rest, char::from(byte)),
            b'{' => {
                braces += 1;
                1
            }
            b'}' => {
                braces -= 1;
                1
            }
            _ if byte.is_ascii_alphabetic() => {
                let is_part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '$');
                let end = rest.find(|c| !is_part(c)).unwrap_or(rest.len());
                let next = rest[end..].trim_start();
                if &rest[..end] == "import" && braces == 0 {
                    // The names it takes are no settings. It ends with the quoted module.
                    let start = rest.find(['"', '\'']).unwrap_or(rest.len());
                    let quote = rest[start..].chars().next();
                    at += start + quote.map_or(0, |quote| quoted(&rest[start..], quote));
                    continue;
                }
                if braces == 1 && next.starts_with([':', ',', '}']) {
                    keys.push(&rest[..end]);
                }
                end
            }
            _ => rest.chars().next().map_or(1, char::len_utf8),
        };
        at += length;
    }
    keys
}

/// How long the text in quotes at the start of `text` is, with both quotes.
fn quoted(text: &str, quote: char) -> usize {
    let mut is_escaped = false;
    for (at, letter) in text.char_indices().skip(1) {
        match letter {
            _ if is_escaped => is_escaped = false,
            '\\' => is_escaped = true,
            _ if letter == quote => return at + 1,
            _ => {}
        }
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_setting_of_the_configuration_itself_counts() {
        let cases: [(&str, &[&str]); 6] = [
            (
                "export default defineConfig({ site: 'https://a.b', base: '/docs' });",
                &["base"],
            ),
            (
                "// srcDir: 'x'\nexport default { /* base: 1 */ i18n: { locales: ['en'] } }",
                &["i18n"],
            ),
            (
                "import { base } from './x';\nexport default defineConfig({ vite: { base: '/' }, integrations: [sitemap({ i18n: {} })] })",
                &[],
            ),
            (
                "export default defineConfig(({ mode }) => ({ trailingSlash: \"never\" }))",
                &["trailingSlash"],
            ),
            ("export default { site: 'it\\'s base: {' }", &[]),
            ("export default { srcDir }", &["srcDir"]),
        ];
        for (text, expected) in cases {
            let dir = tempfile::tempdir().expect("project");
            std::fs::write(dir.path().join("astro.config.mjs"), text).expect("configuration");
            assert_eq!(unread(dir.path()).1, expected, "{text}");
        }
    }
}
