//! Splits CSS text into words and lists and reads CSS-wide keywords.

/// The words of a value; quoted text and brackets stay whole.
pub(crate) fn css_words(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, c) in raw.char_indices() {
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
            c if c.is_whitespace() && depth == 0 => {
                if let Some(from) = start.take() {
                    out.push(&raw[from..index]);
                }
            }
            _ => {}
        }
        if !c.is_whitespace() && start.is_none() {
            start = Some(index);
        }
    }
    if let Some(from) = start {
        out.push(&raw[from..]);
    }
    out
}

/// The items of a comma separated list. `None` when the brackets do not match.
pub fn split_top_level_commas(text: &str) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                out.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    if depth == 0 {
        out.push(text[start..].trim());
        Some(out)
    } else {
        None
    }
}

pub(crate) fn css_wide_keyword(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "initial" => Some("initial"),
        "inherit" => Some("inherit"),
        "unset" => Some("unset"),
        "revert" => Some("revert"),
        "revert-layer" => Some("revert-layer"),
        _ => None,
    }
}
