//! Splits CSS text into words and lists and reads CSS-wide keywords.

/// Consume a CSS number (CSS Syntax 3 §4.3.12), leaving the unit, if any,
/// for the caller. The "e" in em or ex is not an exponent.
pub fn scan_number(input: &str, at: &mut usize) -> Option<f64> {
    let bytes = input.as_bytes();
    let start = *at;
    if matches!(bytes.get(*at), Some(b'+') | Some(b'-')) {
        *at += 1;
    }
    let mut digits = false;
    while bytes.get(*at).is_some_and(|byte| byte.is_ascii_digit()) {
        digits = true;
        *at += 1;
    }
    if bytes.get(*at) == Some(&b'.') && bytes.get(*at + 1).is_some_and(|byte| byte.is_ascii_digit())
    {
        *at += 1;
        while bytes.get(*at).is_some_and(|byte| byte.is_ascii_digit()) {
            digits = true;
            *at += 1;
        }
    }
    if !digits {
        *at = start;
        return None;
    }
    if matches!(bytes.get(*at), Some(b'e') | Some(b'E')) {
        let exponent = *at;
        let mut end = *at + 1;
        if matches!(bytes.get(end), Some(b'+') | Some(b'-')) {
            end += 1;
        }
        let exponent_digits = end;
        while bytes.get(end).is_some_and(|byte| byte.is_ascii_digit()) {
            end += 1;
        }
        if end > exponent_digits {
            *at = end;
        } else {
            debug_assert_eq!(*at, exponent);
        }
    }
    input[start..*at]
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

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

/// The words of a value that holds no quoted text; brackets stay whole.
pub fn unquoted_words(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    for (index, c) in raw.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            c if c.is_ascii_whitespace() && depth == 0 => {
                if let Some(from) = start.take() {
                    out.push(&raw[from..index]);
                }
            }
            _ => {}
        }
        if !c.is_ascii_whitespace() && start.is_none() {
            start = Some(index);
        }
    }
    if let Some(from) = start {
        out.push(&raw[from..]);
    }
    out
}

/// The components of one value: `/` stands alone, and a closing parenthesis ends its
/// component whether or not a space follows, as minified CSS relies on.
pub(crate) fn components(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, ch) in raw.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
        } else if let Some(mark) = quote {
            if ch == mark {
                quote = None;
            }
        } else if depth == 0 && (ch.is_whitespace() || ch == '/') {
            if let Some(from) = start.take() {
                out.push(&raw[from..index]);
            }
            if ch == '/' {
                out.push(&raw[index..index + 1]);
            }
            continue;
        } else {
            match ch {
                '"' | '\'' => quote = Some(ch),
                '(' => depth += 1,
                ')' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        out.push(&raw[start.take().unwrap_or(index)..=index]);
                        continue;
                    }
                }
                _ => {}
            }
        }
        start.get_or_insert(index);
    }
    if let Some(from) = start {
        out.push(&raw[from..]);
    }
    out
}

pub(crate) fn words(raw: &str) -> Vec<String> {
    components(raw).into_iter().map(str::to_owned).collect()
}

pub(crate) fn split_top(raw: &str, delimiter: char) -> Option<Vec<&str>> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (i, ch) in raw.char_indices() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.checked_sub(1)?,
            c if c == delimiter && depth == 0 => {
                parts.push(&raw[start..i]);
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    (depth == 0).then(|| {
        parts.push(&raw[start..]);
        parts
    })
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
