//! Parser view for source-only directive arguments that do not declare styles.
//! The AST keeps original byte offsets; selectors and declaration values always use the original text.
use std::borrow::Cow;

fn argument_range(statement: &str) -> Option<std::ops::Range<usize>> {
    let keyword_end = statement.find(char::is_whitespace)?;
    let args = statement[keyword_end..].trim();
    match &statement[..keyword_end] {
        "@source" => {
            let quote = args.chars().next()?;
            if !matches!(quote, '\'' | '"') {
                return None;
            }
            let content = args.strip_prefix(quote)?.strip_suffix(quote)?;
            if content.is_empty() || content.contains([quote, '\\', '\n', '\r']) {
                return None;
            }
        }
        "@custom-variant" => {
            let (name, condition) = args.split_once(char::is_whitespace)?;
            let condition = condition.trim();
            if !identifier(name)
                || !condition.starts_with('(')
                || !condition.ends_with(')')
                || condition.contains(['{', '}', ';', '\\'])
            {
                return None;
            }
        }
        "@container" => {
            let (name, condition) = args.split_once(char::is_whitespace)?;
            let condition = condition.trim();
            if !identifier(name) || !condition.starts_with('(') || !condition.ends_with(')') {
                return None;
            }
            // The sheet reader already leaves all container conditions uncertain.
            let start = keyword_end + statement[keyword_end..].len()
                - statement[keyword_end..].trim_start().len();
            return Some(start..start + name.len());
        }
        _ => return None,
    }
    Some(keyword_end..statement.len())
}

fn identifier(value: &str) -> bool {
    value.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

pub(crate) fn parser_input(source: &str) -> Cow<'_, [u8]> {
    let bytes = source.as_bytes();
    let mut result = Cow::Borrowed(bytes);
    let mut index = 0;
    let mut quote = None;
    let mut depth = 0usize;
    let mut parentheses = 0usize;
    let mut start = None;
    while index < bytes.len() {
        let c = bytes[index];
        if c == b'\\' {
            if depth == 0 && quote.is_none() {
                start.get_or_insert(index);
            }
            index += 2;
            continue;
        }
        if let Some(delimiter) = quote {
            if c == delimiter {
                quote = None;
            }
        } else if bytes[index..].starts_with(b"/*") {
            let Some(end) = bytes[index + 2..]
                .windows(2)
                .position(|window| window == b"*/")
            else {
                break;
            };
            index += end + 4;
            continue;
        } else if matches!(c, b'"' | b'\'') {
            if depth == 0 {
                start.get_or_insert(index);
            }
            quote = Some(c);
        } else if c == b'(' {
            parentheses += 1;
            if depth == 0 {
                start.get_or_insert(index);
            }
        } else if c == b')' {
            let Some(n) = parentheses.checked_sub(1) else {
                break;
            };
            parentheses = n;
        } else if parentheses == 0 && matches!(c, b'{' | b';') {
            if depth == 0
                && let Some(offset) = start.take()
                && bytes[offset] == b'@'
            {
                let statement = &source[offset..index];
                if (c == b'{') == statement.starts_with("@container")
                    && let Some(range) = argument_range(statement)
                {
                    for ch in &mut result.to_mut()[offset + range.start..offset + range.end] {
                        if !ch.is_ascii_whitespace() {
                            *ch = b' ';
                        }
                    }
                } else if c == b'{' && statement.starts_with("@utility") {
                    let keyword_end = "@utility".len();
                    let args = statement[keyword_end..].trim();
                    if identifier(args) {
                        let name_start =
                            offset + statement[keyword_end..].find(args).unwrap() + keyword_end;
                        if name_start > offset {
                            let bytes = result.to_mut();
                            for ch in &mut bytes[offset..name_start - 1] {
                                *ch = b' ';
                            }
                            bytes[name_start - 1] = b'.';
                        }
                    }
                }
            }
            if c == b'{' {
                depth += 1;
            }
        } else if parentheses == 0 && c == b'}' {
            let Some(n) = depth.checked_sub(1) else {
                break;
            };
            depth = n;
            if depth == 0 {
                start = None;
            }
        } else if depth == 0 && !c.is_ascii_whitespace() {
            start.get_or_insert(index);
        }
        index += 1;
    }
    result
}
