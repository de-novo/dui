//! Owns splitting selector text into its parts.

fn css_escape_len(text: &str, start: usize) -> usize {
    let rest = &text[start..];
    if !rest.starts_with('\\') {
        return 0;
    }
    let Some(first) = rest[1..].chars().next() else {
        return 1;
    };
    if matches!(first, '\n' | '\r' | '\x0c') {
        return 1;
    }
    if !first.is_ascii_hexdigit() {
        return 1 + first.len_utf8();
    }
    let mut len = 1;
    for (digits, c) in rest[1..].chars().enumerate() {
        if digits == 6 || !c.is_ascii_hexdigit() {
            break;
        }
        len += c.len_utf8();
    }
    let tail = &rest[len..];
    let mut chars = tail.chars();
    match chars.next() {
        Some('\r') => {
            len += 1;
            if chars.next() == Some('\n') {
                len += 1;
            }
        }
        Some(c) if c.is_ascii_whitespace() => len += c.len_utf8(),
        _ => {}
    }
    len
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Combinator {
    Descendant,
    Child,
    Adjacent,
    Sibling,
}

pub(super) fn split_selector_list(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut depth = 0usize;
    let mut index = 0;
    while index < text.len() {
        if text.as_bytes()[index] == b'\\' {
            index += css_escape_len(text, index);
            continue;
        }
        let Some(c) = text[index..].chars().next() else {
            break;
        };
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
        index += c.len_utf8();
    }
    out.push(text[start..].trim());
    out
}

// Split a complex selector into compounds and the combinators before them. Unsupported
// nesting stays inside a compound and later becomes uncertainty rather than a wrong match.
pub(super) fn selector_parts(sel: &str) -> Option<Vec<(String, Option<Combinator>)>> {
    #[derive(Debug)]
    enum Token {
        Compound(String),
        Combinator(Combinator),
    }
    fn unescaped_whitespace_end(text: &str, mut index: usize) -> usize {
        while index < text.len() {
            if text.as_bytes()[index] == b'\\' {
                break;
            }
            let Some(c) = text[index..].chars().next() else {
                break;
            };
            if !c.is_ascii_whitespace() {
                break;
            }
            index += c.len_utf8();
        }
        index
    }
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    let trimmed = sel.trim();
    let flush = |current: &mut String, tokens: &mut Vec<Token>| {
        if !current.trim().is_empty() {
            tokens.push(Token::Compound(current.trim().to_owned()));
        }
        current.clear();
    };
    let mut index = 0;
    while index < trimmed.len() {
        if trimmed.as_bytes()[index] == b'\\' {
            let end = index + css_escape_len(trimmed, index);
            current.push_str(&trimmed[index..end]);
            index = end;
            continue;
        }
        let Some(c) = trimmed[index..].chars().next() else {
            break;
        };
        let len = c.len_utf8();
        match c {
            '(' | '[' => {
                depth += 1;
                current.push(c);
            }
            ')' | ']' => {
                depth = depth.saturating_sub(1);
                current.push(c);
            }
            c if depth == 0 && c.is_ascii_whitespace() => {
                flush(&mut current, &mut tokens);
                let next = unescaped_whitespace_end(trimmed, index + len);
                if !matches!(
                    trimmed.as_bytes().get(next),
                    Some(b'>') | Some(b'+') | Some(b'~') | None
                ) {
                    tokens.push(Token::Combinator(Combinator::Descendant));
                }
                index = next;
                continue;
            }
            '>' | '+' | '~' if depth == 0 => {
                flush(&mut current, &mut tokens);
                tokens.push(Token::Combinator(match c {
                    '>' => Combinator::Child,
                    '+' => Combinator::Adjacent,
                    _ => Combinator::Sibling,
                }));
                index = unescaped_whitespace_end(trimmed, index + len);
                continue;
            }
            _ => current.push(c),
        }
        index += len;
    }
    flush(&mut current, &mut tokens);
    if tokens.len() % 2 == 0 || !matches!(tokens.first(), Some(Token::Compound(_))) {
        return None;
    }
    let mut parts = Vec::new();
    let mut combinator = None;
    for token in tokens {
        match token {
            Token::Compound(text) => {
                parts.push((text, combinator.take()));
            }
            Token::Combinator(next) => {
                if combinator.is_some() {
                    return None;
                }
                combinator = Some(next);
            }
        }
    }
    (!parts.is_empty() && parts[0].1.is_none()).then_some(parts)
}
