//! Font family lists.

/// Validated family names in declaration order, retaining quotes and escaped commas.
pub fn font_family_parts(raw: &str) -> Option<Vec<String>> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut escaped = false;
    for c in raw.trim().chars() {
        if escaped {
            current.push(c);
            escaped = false;
            continue;
        }
        if c == '\\' {
            current.push(c);
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            current.push(c);
            continue;
        }
        match c {
            '"' | '\'' => {
                quote = Some(c);
                current.push(c);
            }
            ',' => {
                parts.push(current.trim().to_owned());
                current.clear();
            }
            _ => current.push(c),
        }
    }
    if quote.is_some() {
        return None;
    }
    parts.push(current.trim().to_owned());
    if parts.iter().any(|part| part.is_empty()) {
        return None;
    }
    fn valid_unquoted_identifiers(part: &str) -> bool {
        part.split_ascii_whitespace().all(|word| {
            let mut chars = word.chars();
            let Some(first) = chars.next() else {
                return false;
            };
            let valid_start = |c: char| c.is_ascii_alphabetic() || c == '_' || !c.is_ascii();
            let valid_continue =
                |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_') || !c.is_ascii();
            (valid_start(first) || first == '-' && chars.clone().next().is_some_and(valid_start))
                && chars.all(valid_continue)
        })
    }
    fn valid_quoted_family(part: &str) -> bool {
        let Some(mark) = part.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
            return false;
        };
        let mut escaped = false;
        for (index, c) in part.char_indices().skip(1) {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == mark {
                return part[index + c.len_utf8()..].trim().is_empty();
            }
        }
        false
    }
    for part in parts.iter() {
        if matches!(
            part.to_ascii_lowercase().as_str(),
            "initial" | "inherit" | "unset" | "revert" | "revert-layer" | "default"
        ) {
            return None;
        }
        let valid = if part.starts_with('"') || part.starts_with('\'') {
            valid_quoted_family(part)
        } else {
            valid_unquoted_identifiers(part)
        };
        if !valid {
            return None;
        }
    }
    Some(parts)
}

pub fn font_family_list(raw: &str) -> Option<String> {
    let parts = font_family_parts(raw)?;
    let parts: Vec<String> = parts
        .into_iter()
        .map(|part| {
            if part == "BlinkMacSystemFont" {
                "\"system-ui\"".into()
            } else if !part.starts_with('"')
                && !part.starts_with('\'')
                && part.split_ascii_whitespace().count() > 1
            {
                format!("\"{part}\"")
            } else {
                part
            }
        })
        .collect();
    Some(parts.join(", "))
}
