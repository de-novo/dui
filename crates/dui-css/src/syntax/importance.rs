//! The `!important` of a declaration value and the plain keywords before it.

use super::ident::{consume_ident_token, unescape_css};
use super::string::{consume_comment_token, consume_string_token};

enum ImportanceToken {
    Bang { start: usize },
    Ident { text: String },
    Other,
}

fn importance_tokens(src: &str) -> Option<Vec<ImportanceToken>> {
    let mut tokens = Vec::new();
    let mut pos = 0usize;
    while pos < src.len() {
        let c = src[pos..].chars().next()?;
        if c.is_ascii_whitespace() {
            pos += c.len_utf8();
            continue;
        }
        if src[pos..].starts_with("/*") {
            pos = consume_comment_token(src, pos);
            continue;
        }
        if matches!(c, '"' | '\'') {
            pos = consume_string_token(src, pos);
            tokens.push(ImportanceToken::Other);
            continue;
        }
        if c == '!' {
            tokens.push(ImportanceToken::Bang { start: pos });
            pos += 1;
            continue;
        }
        if let Some(end) = consume_ident_token(src, pos) {
            let raw = &src[pos..end];
            if src[end..].starts_with('(') {
                tokens.push(ImportanceToken::Other);
            } else {
                tokens.push(ImportanceToken::Ident {
                    text: unescape_css(raw),
                });
            }
            pos = end;
            continue;
        }
        tokens.push(ImportanceToken::Other);
        pos += c.len_utf8();
    }
    Some(tokens)
}

#[cfg(feature = "sheets")]
/// Decode a list of literal keywords, excluding an optional importance suffix.
/// Functions, including pending substitutions, are never literal lists.
pub(crate) fn declaration_keywords(value: &str) -> Option<Vec<String>> {
    let mut tokens = importance_tokens(value)?;
    if matches!(tokens.as_slice(), [.., ImportanceToken::Bang { .. }, ImportanceToken::Ident { text }]
        if text.eq_ignore_ascii_case("important"))
    {
        tokens.truncate(tokens.len() - 2);
    }
    tokens
        .into_iter()
        .map(|token| match token {
            ImportanceToken::Ident { text } => Some(text.to_ascii_lowercase()),
            ImportanceToken::Bang { .. } | ImportanceToken::Other => None,
        })
        .collect()
}

/// Split a parsed CSS declaration value into its value part and proven importance.
/// CSS Cascade counts the last two non-whitespace tokens `!` and `important`
/// (ASCII case-insensitive, after CSS escape decoding) as declaration metadata.
/// `None` for the importance means the token stream could not be proven.
pub fn split_declaration_importance(value: &str) -> (&str, Option<bool>) {
    let Some(tokens) = importance_tokens(value) else {
        return (value, None);
    };
    enum Tail<'a> {
        Bang { start: usize },
        Ident(&'a str),
        Other,
    }
    let mut significant = tokens.iter().rev().map(|token| match token {
        ImportanceToken::Bang { start } => Tail::Bang { start: *start },
        ImportanceToken::Ident { text, .. } => Tail::Ident(text),
        ImportanceToken::Other => Tail::Other,
    });
    let Some(Tail::Ident(ident)) = significant.next() else {
        return (value, Some(false));
    };
    if !ident.eq_ignore_ascii_case("important") {
        return (value, Some(false));
    }
    let Some(Tail::Bang { start: bang_start }) = significant.next() else {
        return (value, Some(false));
    };
    (value[..bang_start].trim_end(), Some(true))
}

/// Reason for a style-object value (a script object handed to a UI runtime, not CSS
/// text) whose string ends in `!important`. CSS importance is declaration syntax; a
/// runtime that assigns the value through the CSSOM may drop it as invalid, and another
/// may strip the suffix and apply it as important. Which one happens is not a CSS fact.
pub const STYLE_OBJECT_IMPORTANT_REASON: &str = "a style-object value ending in !important is applied by the UI runtime, which may drop it or apply it as important";

/// Reason for an inline value whose CSS property is only one input of a model value. The
/// other inputs cascade on their own, so expansion composes them with the rule winners.
pub const INLINE_COMPOSITION_REASON: &str =
    "an inline declaration is composed with the other CSS properties of its model value";
