//! Owns reading the JavaScript syntax tree and its string literals.

use tree_sitter::Node as Ast;

pub(super) fn children(node: Ast<'_>) -> Vec<Ast<'_>> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

pub(super) fn named_children(node: Ast<'_>) -> Vec<Ast<'_>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

pub(super) fn field<'n>(node: Ast<'n>, name: &str) -> Option<Ast<'n>> {
    node.child_by_field_name(name)
}

pub(super) fn first_named(node: Ast<'_>) -> Option<Ast<'_>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).next()
}

pub(super) fn node_text<'s>(src: &'s str, node: Ast<'_>) -> &'s str {
    node.utf8_text(src.as_bytes()).unwrap_or_default()
}

pub(super) fn js_string(raw: &str) -> String {
    let body = raw
        .strip_prefix(['"', '\'', '`'])
        .and_then(|rest| rest.strip_suffix(['"', '\'', '`']))
        .unwrap_or(raw);
    let mut out = String::new();
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let Some(escaped) = chars.next() else {
            break;
        };
        match escaped {
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'b' => out.push('\u{8}'),
            'f' => out.push('\u{c}'),
            'v' => out.push('\u{b}'),
            '0' => out.push('\0'),
            '\\' => out.push('\\'),
            '\'' => out.push('\''),
            '"' => out.push('"'),
            '`' => out.push('`'),
            '$' => out.push('$'),
            'x' => {
                let hex: String = chars.by_ref().take(2).collect();
                if let Ok(value) = u32::from_str_radix(&hex, 16)
                    && let Some(c) = char::from_u32(value)
                {
                    out.push(c);
                }
            }
            'u' => {
                if chars.peek() == Some(&'{') {
                    chars.next();
                    let mut hex = String::new();
                    for c in chars.by_ref() {
                        if c == '}' {
                            break;
                        }
                        hex.push(c);
                    }
                    if let Ok(value) = u32::from_str_radix(&hex, 16)
                        && let Some(c) = char::from_u32(value)
                    {
                        out.push(c);
                    }
                } else {
                    let hex: String = chars.by_ref().take(4).collect();
                    if let Ok(value) = u32::from_str_radix(&hex, 16)
                        && let Some(c) = char::from_u32(value)
                    {
                        out.push(c);
                    }
                }
            }
            '\n' => {}
            other => out.push(other),
        }
    }
    out
}
