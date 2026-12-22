//! Selectors parsed into compounds, and their specificity.

use crate::syntax::is_css_ident_with_escapes;
use dui_core::source_model as m;
use std::collections::BTreeSet;

pub fn split_selector_list(text: &str) -> Vec<&str> {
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
            ',' if depth == 0 => {
                out.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    out.push(text[start..].trim());
    out.into_iter().filter(|s| !s.is_empty()).collect()
}

pub(super) fn css_unescape(raw: &str) -> String {
    let mut out = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let Some(first) = chars.next() else { break };
        if first.is_ascii_hexdigit() {
            let mut digits = String::from(first);
            while digits.len() < 6 && chars.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
                digits.push(chars.next().unwrap_or_default());
            }
            if let Ok(value) = u32::from_str_radix(&digits, 16)
                && let Some(c) = char::from_u32(if value == 0 { 0xfffd } else { value })
            {
                out.push(c);
            }
            if chars.peek().is_some_and(|c| c.is_whitespace()) {
                chars.next();
            }
        } else if !matches!(first, '\n' | '\r' | '\x0c') {
            out.push(first);
        }
    }
    out
}

fn ident(text: &str, pos: usize) -> (String, usize) {
    let mut end = pos;
    while end < text.len() {
        let c = text[end..].chars().next().unwrap_or('\0');
        if c == '\\' {
            if let Some(next) = crate::syntax::consume_css_escape(text, end) {
                end = next;
            } else {
                break;
            }
        } else if c.is_alphanumeric() || matches!(c, '-' | '_') || !c.is_ascii() {
            end += c.len_utf8();
        } else {
            break;
        }
    }
    (text[pos..end].into(), end)
}

fn balanced(text: &str, pos: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, c) in text[pos..].char_indices() {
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
            c if c == open => depth += 1,
            c if c == close => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(pos + index);
                }
            }
            _ => {}
        }
    }
    None
}

fn parse_attribute(content: &str) -> (m::CssAttributeSelector, bool) {
    let content = content.trim();
    let mut operator = None;
    let mut op_pos = None;
    for op in ["~=", "|=", "^=", "$=", "*=", "="] {
        if let Some(pos) = content.find(op) {
            operator = Some(match op {
                "~=" => m::CssAttributeOperator::Includes,
                "|=" => m::CssAttributeOperator::DashMatch,
                "^=" => m::CssAttributeOperator::Prefix,
                "$=" => m::CssAttributeOperator::Suffix,
                "*=" => m::CssAttributeOperator::Substring,
                _ => m::CssAttributeOperator::Equals,
            });
            op_pos = Some((pos, op.len()));
            break;
        }
    }
    let (name, rest) = if let Some((pos, len)) = op_pos {
        (content[..pos].trim(), Some(content[pos + len..].trim()))
    } else {
        (content, None)
    };
    let name_valid = !name.is_empty()
        && name
            .split('|')
            .all(|part| part == "*" || part.is_empty() || is_css_ident_with_escapes(part))
        && !name.ends_with('|');
    let mut insensitive = false;
    let mut valid = name_valid;
    let value = if let Some(raw) = rest {
        if raw.is_empty() {
            valid = false;
            None
        } else if raw.starts_with(['"', '\'']) {
            let quote = raw.as_bytes()[0];
            let mut pos = 1usize;
            let mut escaped = false;
            let mut close = None;
            while pos < raw.len() {
                let b = raw.as_bytes()[pos];
                if escaped {
                    escaped = false;
                } else if b == b'\\' {
                    escaped = true;
                } else if b == quote {
                    close = Some(pos);
                    break;
                }
                pos += 1;
            }
            if let Some(end) = close {
                let tail = raw[end + 1..].trim();
                if tail.is_empty() {
                    // no modifier
                } else if matches!(tail, "i" | "I" | "s" | "S") {
                    insensitive = matches!(tail, "i" | "I");
                } else {
                    valid = false;
                }
                Some(css_unescape(&raw[1..end]))
            } else {
                valid = false;
                None
            }
        } else {
            let (raw_ident, end) = ident(raw, 0);
            let tail = raw[end..].trim();
            if raw_ident.is_empty() || !is_css_ident_with_escapes(&raw_ident) {
                valid = false;
            } else if tail.is_empty() {
                // no modifier
            } else if end < raw.len()
                && raw[end..].starts_with(|c: char| c.is_ascii_whitespace())
                && matches!(tail, "i" | "I" | "s" | "S")
            {
                insensitive = matches!(tail, "i" | "I");
            } else {
                valid = false;
            }
            Some(css_unescape(&raw_ident))
        }
    } else {
        None
    };
    (
        m::CssAttributeSelector {
            name: css_unescape(name),
            operator,
            value,
            case_insensitive: insensitive,
        },
        valid,
    )
}

fn parse_compound(text: &str) -> (m::CssSelectorCompound, BTreeSet<String>, bool) {
    let mut out = m::CssSelectorCompound::default();
    let mut limits = BTreeSet::new();
    let mut pos = 0usize;
    let mut ok = true;
    if text.starts_with('*') {
        out.universal = true;
        pos = 1;
    } else {
        let (raw, end) = ident(text, 0);
        if !raw.is_empty() {
            out.tag = Some(css_unescape(&raw).to_ascii_lowercase());
            pos = end;
        }
    }
    while pos < text.len() {
        let c = text[pos..].chars().next().unwrap_or('\0');
        if matches!(c, '.' | '#') {
            let (raw, end) = ident(text, pos + 1);
            if raw.is_empty() {
                ok = false;
                break;
            }
            let value = css_unescape(&raw);
            if c == '.' {
                out.classes.push(value);
            } else {
                out.ids.push(value);
            }
            pos = end;
        } else if c == '[' {
            let Some(end) = balanced(text, pos, '[', ']') else {
                ok = false;
                break;
            };
            let (attr, valid) = parse_attribute(&text[pos + 1..end]);
            ok &= valid;
            out.attributes.push(attr);
            pos = end + 1;
        } else if c == ':' {
            let element = text[pos..].starts_with("::");
            pos += if element { 2 } else { 1 };
            let (raw, end) = ident(text, pos);
            if raw.is_empty() {
                ok = false;
                break;
            }
            let name = css_unescape(&raw).to_ascii_lowercase();
            pos = end;
            let mut argument = None;
            let mut selectors = Vec::new();
            if text[pos..].starts_with('(') {
                let Some(close) = balanced(text, pos, '(', ')') else {
                    ok = false;
                    break;
                };
                let arg = text[pos + 1..close].trim();
                argument = Some(arg.into());
                if matches!(name.as_str(), "is" | "where" | "not") {
                    selectors = split_selector_list(arg)
                        .into_iter()
                        .map(|part| parse_selector(part).0)
                        .collect();
                } else if name == "has" {
                    selectors = split_selector_list(arg)
                        .into_iter()
                        .map(|part| parse_relative_selector(part).0)
                        .collect();
                }
                pos = close + 1;
            }
            if name == "has" {
                limits.insert(":has()".into());
            }
            if element && !supported_pseudo_element_name(&name) {
                limits.insert(format!("pseudo-element::{name}"));
            }
            out.pseudo_classes.push(m::CssPseudoClass {
                name,
                argument,
                element,
                selectors,
            });
        } else {
            ok = false;
            break;
        }
    }
    (out, limits, ok)
}

pub(super) fn parse_relative_selector(
    selector: &str,
) -> (m::CssSelectorAst, [u32; 3], BTreeSet<String>) {
    let trimmed = selector.trim_start();
    let (leading, rest) = match trimmed.chars().next() {
        Some('>') => (Some(m::CssCombinator::Child), &trimmed[1..]),
        Some('+') => (Some(m::CssCombinator::AdjacentSibling), &trimmed[1..]),
        Some('~') => (Some(m::CssCombinator::GeneralSibling), &trimmed[1..]),
        _ => (None, trimmed),
    };
    let (mut ast, weight, limits) = parse_selector(rest);
    ast.relative_combinator = leading;
    (ast, weight, limits)
}

pub fn parse_selector(selector: &str) -> (m::CssSelectorAst, [u32; 3], BTreeSet<String>) {
    // Tokenize at top level, treating whitespace as descendant unless an explicit combinator follows.
    let mut pieces: Vec<(bool, String)> = Vec::new(); // true compound, false combinator text
    let mut start = 0usize;
    let mut pos = 0usize;
    let mut depth = 0usize;
    let mut quote = None;
    while pos < selector.len() {
        let c = selector[pos..].chars().next().unwrap_or('\0');
        if c == '\\' {
            pos = crate::syntax::consume_css_escape(selector, pos).unwrap_or(pos + 1);
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            pos += c.len_utf8();
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            c if depth == 0 && c.is_whitespace() => {
                if !selector[start..pos].trim().is_empty() {
                    pieces.push((true, selector[start..pos].trim().into()));
                }
                while pos < selector.len()
                    && selector[pos..]
                        .chars()
                        .next()
                        .is_some_and(char::is_whitespace)
                {
                    pos += selector[pos..].chars().next().unwrap_or('\0').len_utf8();
                }
                if !pieces.is_empty()
                    && pieces.last().is_some_and(|p| p.0)
                    && !selector[pos..].starts_with(['>', '+', '~'])
                    && pos < selector.len()
                {
                    pieces.push((false, " ".into()));
                }
                start = pos;
                continue;
            }
            '>' | '+' | '~' if depth == 0 => {
                if !selector[start..pos].trim().is_empty() {
                    pieces.push((true, selector[start..pos].trim().into()));
                }
                pieces.push((false, c.into()));
                pos += 1;
                while pos < selector.len()
                    && selector[pos..]
                        .chars()
                        .next()
                        .is_some_and(char::is_whitespace)
                {
                    pos += selector[pos..].chars().next().unwrap_or('\0').len_utf8();
                }
                start = pos;
                continue;
            }
            _ => {}
        }
        pos += c.len_utf8();
    }
    if !selector[start..].trim().is_empty() {
        pieces.push((true, selector[start..].trim().into()));
    }
    let compounds_text: Vec<_> = pieces
        .iter()
        .filter(|p| p.0)
        .map(|p| p.1.as_str())
        .collect();
    let combinators: Vec<_> = pieces
        .iter()
        .filter(|p| !p.0)
        .map(|p| match p.1.as_str() {
            ">" => m::CssCombinator::Child,
            "+" => m::CssCombinator::AdjacentSibling,
            "~" => m::CssCombinator::GeneralSibling,
            _ => m::CssCombinator::Descendant,
        })
        .collect();
    let mut compounds = Vec::new();
    let mut limits = BTreeSet::new();
    let mut valid = !compounds_text.is_empty() && combinators.len() + 1 == compounds_text.len();
    for text in compounds_text {
        let (compound, mut one, ok) = parse_compound(text);
        valid &= ok;
        limits.append(&mut one);
        compounds.push(compound);
    }
    let ast = m::CssSelectorAst {
        compounds,
        combinators,
        relative_combinator: None,
        parse_error: !valid,
    };
    if !valid {
        limits.insert("selector-parse-error".into());
    }
    let weight = specificity(&ast);
    (ast, weight, limits)
}

/// Standard pseudo-element names the selector machinery recognizes as pseudo-element
/// subjects. Their rules never participate in element-property candidate sets; unknown
/// pseudo-element names stay explicit match limits rather than being silently recognized.
fn supported_pseudo_element_name(name: &str) -> bool {
    matches!(
        name,
        "before" | "after" | "first-line" | "first-letter" | "selection" | "backdrop"
    )
}

/// Returns whether the rightmost subject compound is explicitly a pseudo-element.
/// Pseudo-element boxes are not the originating element's own box, so these rules must
/// not participate in element-property candidate sets. Legacy single-colon spellings of
/// the original pseudo-elements are included; unrecognised or nested forms stay
/// conservative element candidates rather than being silently dropped.
pub fn selector_subject_is_pseudo_element(ast: &m::CssSelectorAst) -> bool {
    ast.compounds.last().is_some_and(|compound| {
        compound
            .pseudo_classes
            .iter()
            .any(|pseudo| pseudo.element || supported_pseudo_element_name(&pseudo.name))
    })
}

/// Returns whether one cascade rule's subject is a pseudo-element rather than an element.
pub fn rule_targets_pseudo_element(rule: &m::BuiltCssRule) -> bool {
    selector_subject_is_pseudo_element(&rule.selector_ast)
}

fn specificity(ast: &m::CssSelectorAst) -> [u32; 3] {
    fn compound(c: &m::CssSelectorCompound) -> [u32; 3] {
        let mut out = [
            c.ids.len() as u32,
            (c.classes.len() + c.attributes.len()) as u32,
            u32::from(c.tag.is_some()),
        ];
        for pseudo in &c.pseudo_classes {
            if pseudo.element {
                out[2] += 1;
            } else if pseudo.name == "where" {
            } else if matches!(pseudo.name.as_str(), "is" | "not" | "has")
                && !pseudo.selectors.is_empty()
            {
                let best = pseudo
                    .selectors
                    .iter()
                    .map(specificity)
                    .max()
                    .unwrap_or([0, 0, 0]);
                out[0] += best[0];
                out[1] += best[1];
                out[2] += best[2];
            } else {
                out[1] += 1;
            }
        }
        out
    }
    ast.compounds
        .iter()
        .map(compound)
        .fold([0, 0, 0], |mut sum, part| {
            sum[0] += part[0];
            sum[1] += part[1];
            sum[2] += part[2];
            sum
        })
}
