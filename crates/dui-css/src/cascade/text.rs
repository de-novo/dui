//! Splits declaration text and reads strings.

#[cfg(feature = "sheets")]
use super::selector::css_unescape;

#[cfg(feature = "sheets")]
pub(super) fn keyframes_name_text(raw: &str) -> String {
    let raw = raw.trim();
    if raw.len() >= 2
        && matches!(raw.chars().next(), Some('"' | '\''))
        && raw.ends_with(raw.chars().next().expect("nonempty keyframes name"))
    {
        css_unescape(&raw[1..raw.len() - 1])
    } else {
        css_unescape(raw)
    }
}

pub fn split_declarations(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut escaped = false;
    let mut quote = None;
    for (index, c) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            ';' if depth == 0 => {
                out.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    out.push(text[start..].trim());
    out.into_iter().filter(|part| !part.is_empty()).collect()
}

#[cfg(feature = "sheets")]
pub(super) fn string_contents(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let quote = raw.chars().next()?;
    (matches!(quote, '"' | '\'') && raw.ends_with(quote) && raw.len() >= 2)
        .then(|| css_unescape(&raw[1..raw.len() - 1]))
}
