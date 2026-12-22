//! Owns the regular expressions that JavaScript and the evaluator read alike.

use super::model_values::literal;
use crate::syntax::{File, field};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

/// Validates the bounded JavaScript regular-expression subset accepted for `RegExp.test`.
/// The subset is deliberately regular-only: ASCII literals and `.`, character classes,
/// `\s`/``\d`/`\w` and negations, anchors, plain or non-capturing groups, alternation,
/// and simple quantifiers. Look-around, backreferences, Unicode modes, properties, and
/// every other construct stay unproven. Escaped syntax characters are literal in both
/// JavaScript and Rust for exactly the spellings accepted here.
struct Pattern<'p> {
    bytes: &'p [u8],
    index: usize,
}

impl Pattern<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.index).copied()
    }

    fn take(&mut self, expected: u8) -> bool {
        let found = self.peek() == Some(expected);
        self.index += usize::from(found);
        found
    }

    fn take_digits(&mut self) -> usize {
        let start = self.index;
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.index += 1;
        }
        self.index - start
    }

    fn check(mut self) -> Option<()> {
        let mut depth = 0usize;
        while let Some(byte) = self.peek() {
            self.index += 1;
            match byte {
                b'\\' => self.escape()?,
                b'[' => {
                    self.class()?;
                    continue;
                }
                b']' | b'{' | b'}' => return None,
                b'(' => {
                    if self.take(b'?') && !self.take(b':') {
                        return None;
                    }
                    depth += 1;
                }
                b')' => depth = depth.checked_sub(1)?,
                byte if byte.is_ascii_control() => return None,
                _ => {}
            }
            self.quantifier()?;
        }
        (depth == 0).then_some(())
    }

    /// The character after a backslash.
    fn escape(&mut self) -> Option<()> {
        let escaped = self.peek()?;
        self.index += 1;
        (matches!(escaped, b's' | b'S' | b'd' | b'D' | b'w' | b'W')
            || b"\\/[]{}()^$*+?.|-".contains(&escaped))
        .then_some(())
    }

    /// The rest of a character class after its opening bracket.
    fn class(&mut self) -> Option<()> {
        self.take(b'^');
        loop {
            let byte = self.peek()?;
            self.index += 1;
            match byte {
                b'\\' => self.escape()?,
                b']' => return Some(()),
                b'[' => return None,
                _ => {}
            }
        }
    }

    /// A following `{m}`, `{m,}` or `{m,n}` is a simple quantifier. Validate its exact bounded
    /// spelling rather than treating braces as literals.
    fn quantifier(&mut self) -> Option<()> {
        if !self.take(b'{') {
            return Some(());
        }
        if self.take_digits() == 0 {
            return None;
        }
        if self.take(b',') {
            self.take_digits();
        }
        if !self.take(b'}') {
            return None;
        }
        self.take(b'?');
        Some(())
    }
}

/// The evaluator's form of a regular-expression literal.
pub(super) fn regex_literal(file: &File, node: Ast<'_>) -> Option<m::Expr> {
    let pattern = file.text(field(node, "pattern")?);
    let flags = field(node, "flags").map_or("", |flags| file.text(flags));
    if !pattern.is_ascii() || pattern.is_empty() {
        return None;
    }
    Pattern {
        bytes: pattern.as_bytes(),
        index: 0,
    }
    .check()?;
    if flags.chars().any(|flag| flag != 'g') {
        return None;
    }
    Some(m::Expr::Object {
        properties: BTreeMap::from([
            ("$duiPureRegex".into(), literal(true)),
            ("pattern".into(), literal(pattern)),
            ("global".into(), literal(flags == "g")),
        ]),
    })
}
