//! Text rules of JavaScript that differ from those of Rust, and the shapes of names and paths.
use std::cmp::Ordering;

pub(super) const EXTENSIONS: [&str; 8] =
    [".tsx", ".ts", ".jsx", ".js", ".mts", ".mjs", ".cts", ".cjs"];

/// Order by UTF-16 units, as `<` compares strings in JavaScript.
pub(super) fn compare(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// The characters of `\s` in a JavaScript pattern.
fn is_space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}

/// One line of source text of at most `max` UTF-16 units. A cut inside a surrogate pair leaves
/// U+FFFD, because the model holds only well-formed text.
pub(super) fn collapse(text: &str, max: usize) -> String {
    let words: Vec<&str> = text
        .split(is_space)
        .filter(|word| !word.is_empty())
        .collect();
    let clean = words.join(" ");
    let units: Vec<u16> = clean.encode_utf16().collect();
    if units.len() <= max {
        return clean;
    }
    String::from_utf16_lossy(&units[..max - 1]) + "…"
}

/// Whether `text` is `open`, at least one character and `close`, all on one line.
fn is_between(text: &str, open: &str, close: char) -> bool {
    text.strip_prefix(open)
        .and_then(|text| text.strip_suffix(close))
        .is_some_and(|inner| {
            !inner.is_empty() && !inner.contains(['\n', '\r', '\u{2028}', '\u{2029}'])
        })
}

/// A route group such as `(tabs)`.
pub(super) fn is_group(segment: &str) -> bool {
    is_between(segment, "(", ')')
}

/// A dynamic route segment such as `[id]`.
pub(super) fn is_parameter(segment: &str) -> bool {
    is_between(segment, "[", ']')
}

/// A catch-all route segment such as `[...rest]`.
pub(super) fn is_catch_all(segment: &str) -> bool {
    is_between(segment, "[...", ']')
}

/// The groups of an array segment such as `(home,search)`.
pub(super) fn group_array(segment: &str) -> Option<Vec<String>> {
    let inner = segment.strip_prefix('(')?.strip_suffix(')')?;
    let has_two = inner
        .char_indices()
        .any(|(at, c)| c == ',' && at > 0 && at + 1 < inner.len());
    (has_two && !inner.contains(['(', ')'])).then(|| {
        inner
            .split(',')
            .map(|name| format!("({})", name.trim_matches(is_space)))
            .collect()
    })
}

/// Whether a link target leaves the app, such as `https://example.com`.
pub(super) fn has_scheme(target: &str) -> bool {
    target.split_once(':').is_some_and(|(scheme, _)| {
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
    })
}

/// The target before its query and fragment.
pub(super) fn before_query(target: &str) -> &str {
    target.split(['?', '#']).next().unwrap_or_default()
}

/// The extension with its dot, as `path.extname` gives it.
pub(super) fn extension(file: &str) -> &str {
    let name = file.rsplit('/').next().unwrap_or_default();
    match name.rfind('.') {
        Some(at) if name[..at].contains(|c| c != '.') => &name[at..],
        Some(at) if at > 0 && at + 1 < name.len() => &name[at..],
        _ => "",
    }
}

/// Whether the file has `.word` before its extension, such as `.web` in `home.web.tsx`.
pub(super) fn has_infix(file: &str, words: &[&str]) -> bool {
    file.rsplit_once('.').is_some_and(|(stem, extension)| {
        !extension.is_empty()
            && stem
                .rsplit_once('.')
                .is_some_and(|(_, word)| words.contains(&word))
    })
}

pub(super) fn is_declaration_file(file: &str) -> bool {
    [".d.ts", ".d.mts", ".d.cts"]
        .iter()
        .any(|suffix| file.ends_with(suffix))
}

pub(super) fn is_test_file(file: &str) -> bool {
    has_infix(file, &["spec", "test", "stories"])
}

/// The path without `.js`, `.mjs` or `.cjs`, since such an import can name a TypeScript source.
pub(super) fn without_js_extension(file: &str) -> Option<&str> {
    let extension = extension(file);
    matches!(extension, ".js" | ".mjs" | ".cjs").then(|| &file[..file.len() - extension.len()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_follows_utf16_units() {
        assert_eq!(compare("\u{10000}", "\u{e000}"), Ordering::Less);
        assert_eq!(compare("a", "ab"), Ordering::Less);
    }

    #[test]
    fn collapsed_text_counts_utf16_units() {
        assert_eq!(collapse("\u{feff} a \n\t b ", 160), "a b");
        assert_eq!(collapse("a\u{85}b", 160), "a\u{85}b");
        assert_eq!(collapse("😀😀", 4), "😀😀");
        assert_eq!(collapse("😀😀b", 4), "😀\u{fffd}…");
    }

    #[test]
    fn path_shapes_follow_the_router() {
        assert!(is_group("(tabs)") && !is_group("()") && !is_group("(a)b"));
        assert!(is_parameter("[...rest]") && is_catch_all("[...rest]"));
        assert!(!is_catch_all("[...]") && is_parameter("[...]"));
        assert_eq!(
            group_array("(a, b)"),
            Some(vec!["(a)".to_owned(), "(b)".to_owned()])
        );
        assert_eq!(group_array("(,a)"), None);
        assert!(has_scheme("https://a") && !has_scheme("/a:b") && !has_scheme(":a"));
        assert_eq!(extension("/a/b.ios.tsx"), ".tsx");
        assert_eq!(extension("/a.b/.js"), "");
        assert!(has_infix("a.web.tsx", &["web"]) && !has_infix("web.tsx", &["web"]));
        assert_eq!(without_js_extension("/a/b.mjs"), Some("/a/b"));
    }
}
