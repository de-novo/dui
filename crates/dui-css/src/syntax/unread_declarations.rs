//! Text in a block that is no declaration, no rule and no at-rule, such as
//! `--color Organic: red;` or `*zoom: 1;`.
//!
//! A browser drops it up to its semicolon and reads on (CSS Syntax 3 §5.5.4). The grammar
//! instead gives up on the rest of the block or the whole sheet, so the parser gets spaces
//! in its place. The byte ranges of everything else stay.
//!
//! The condition of a container gets spaces too: in the block of a rule the grammar takes
//! `@container card (width > 1px) { --a: b;` for one statement, which lost that declaration and
//! gave the rest of the block to the rule around it, without the condition. A comparison in a
//! media query can also lose the entire rule at the top level when a length comes first.
//! Give the grammar a simple query with the same source span. The cascade reads the
//! actual comparison from the original text.

use super::ident::consume_ident_token;
use super::string::{find_subslice, skip_string};
use std::{borrow::Cow, ops::Range};

/// `text` with spaces for what a browser drops from the blocks.
pub(crate) fn without_unread_declarations(text: Cow<'_, str>) -> Cow<'_, str> {
    let mut scan = Scan::new(&text);
    scan.run();
    let Scan {
        empty,
        unread,
        queries,
        ..
    } = scan;
    let blanks: Vec<_> = empty.into_iter().chain(unread).collect();
    if blanks.is_empty() {
        return text;
    }
    let mut out = text.into_owned();
    for range in blanks {
        let line_kept = |c: char| if matches!(c, '\n' | '\r') { c } else { ' ' };
        // One space for each byte, so nothing moves.
        let blank: String = out[range.clone()]
            .chars()
            .flat_map(|c| std::iter::repeat_n(line_kept(c), c.len_utf8()))
            .collect();
        out.replace_range(range, &blank);
    }
    for at in queries {
        out.replace_range(at..at + 1, "x");
    }
    Cow::Owned(out)
}

/// The ranges a browser drops from the blocks of `text`, in order, without the semicolons.
pub(crate) fn unread_declarations(text: &str) -> Vec<Range<usize>> {
    let mut scan = Scan::new(text);
    scan.run();
    scan.unread
}

struct Scan<'a> {
    text: &'a str,
    bytes: &'a [u8],
    at: usize,
    depth: usize,
    unread: Vec<Range<usize>>,
    /// Semicolons that end nothing, and conditions of containers, that the grammar cannot read.
    empty: Vec<Range<usize>>,
    /// Where to put a word back into a blanked media query.
    queries: Vec<usize>,
}

impl<'a> Scan<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text,
            bytes: text.as_bytes(),
            at: 0,
            depth: 0,
            unread: Vec::new(),
            empty: Vec::new(),
            queries: Vec::new(),
        }
    }

    fn run(&mut self) {
        loop {
            self.at = self.after_spaces(self.at);
            match self.bytes.get(self.at) {
                None => return,
                Some(b'}') => {
                    self.depth = self.depth.saturating_sub(1);
                    self.at += 1;
                }
                Some(b';') if self.depth > 0 => {
                    self.empty.push(self.at..self.at + 1);
                    self.at += 1;
                }
                Some(_) => self.item(),
            }
        }
    }

    /// Reads one item: an at-rule, a rule up to its block, or a declaration.
    fn item(&mut self) {
        let start = self.at;
        let at_rule = self.bytes[start] == b'@';
        let name = (!at_rule).then(|| self.declared_name(start)).flatten();
        if self.depth > 0 && name.is_some_and(|name| name.starts_with("--")) {
            // The value of a custom property may hold blocks of its own.
            self.at = self.end_of(start, b";}");
            return self.skip_semicolon();
        }
        let stops: &[u8] = match (at_rule, self.depth) {
            // Outside a block only an opening brace ends the start of a rule.
            (false, 0) => b"{",
            _ => b"{;}",
        };
        let end = self.end_of(start, stops);
        self.at = end;
        if self.bytes.get(end) == Some(&b'{') {
            if at_rule && self.depth > 0 {
                self.empty.extend(self.condition("@container", start, end));
            }
            if at_rule && let Some(query) = self.condition("@media", start, end) {
                let text = self.text[query.clone()].trim_end();
                if self.depth > 0 && query.start > start + "@media".len() {
                    self.queries.push(query.start);
                    self.empty.push(query);
                } else if let Some(open) = text.find('(')
                    && text.ends_with(')')
                    && let Some(op) = text[open..].find(['<', '>', '='])
                {
                    // Keep both parentheses, even in compact @media(…) rules. Blanking
                    // the inside preserves the query node's extent and every newline.
                    self.queries.push(query.start + open + op);
                    self.empty
                        .push(query.start + open + 1..query.start + text.len() - 1);
                }
            }
            self.depth += 1;
            self.at += 1;
            return;
        }
        if self.depth > 0 && !at_rule && name.is_none() {
            let kept = self.text[start..end].trim_end().len();
            self.unread.push(start..start + kept);
            if self.bytes.get(end) == Some(&b';') {
                self.empty.push(end..end + 1);
            }
        }
        self.skip_semicolon();
    }

    /// What stands between `keyword` and the block in the at-rule from `start` to `end`.
    fn condition(&self, keyword: &str, start: usize, end: usize) -> Option<Range<usize>> {
        let after = start + keyword.len();
        let written = self.text.get(start..after)?;
        let from = self.after_spaces(after);
        let has_condition = after < from && from < end || self.bytes.get(after) == Some(&b'(');
        (written.eq_ignore_ascii_case(keyword) && has_condition).then_some(from..end)
    }

    fn skip_semicolon(&mut self) {
        if self.bytes.get(self.at) == Some(&b';') {
            self.at += 1;
        }
    }

    /// The name of the declaration that starts here: an identifier and its colon.
    fn declared_name(&self, start: usize) -> Option<&'a str> {
        let end = consume_ident_token(self.text, start)?;
        (self.bytes.get(self.after_spaces(end)) == Some(&b':')).then(|| &self.text[start..end])
    }

    /// The first of `stops` from `at` on that is outside every string, comment and bracket.
    fn end_of(&self, mut at: usize, stops: &[u8]) -> usize {
        let mut open: Vec<u8> = Vec::new();
        while let Some(&byte) = self.bytes.get(at) {
            if open.is_empty() && stops.contains(&byte) {
                return at;
            }
            match byte {
                b'(' => open.push(b')'),
                b'[' => open.push(b']'),
                b'{' => open.push(b'}'),
                _ if open.last() == Some(&byte) => {
                    open.pop();
                }
                _ => {}
            }
            at = self.after_token(at);
        }
        self.bytes.len()
    }

    /// The index past the comment, the string or the byte at `at`.
    fn after_token(&self, at: usize) -> usize {
        match self.bytes[at] {
            b'/' if self.bytes.get(at + 1) == Some(&b'*') => {
                find_subslice(self.bytes, at + 2, b"*/").map_or(self.bytes.len(), |end| end + 2)
            }
            quote @ (b'"' | b'\'') => skip_string(self.bytes, at + 1, quote).max(at + 1),
            _ => at + 1,
        }
    }

    fn after_spaces(&self, mut at: usize) -> usize {
        while let Some(&byte) = self.bytes.get(at) {
            let comment = byte == b'/' && self.bytes.get(at + 1) == Some(&b'*');
            if !comment && !matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | b'\x0c') {
                break;
            }
            at = self.after_token(at);
        }
        at
    }
}

#[cfg(test)]
mod tests {
    use super::{unread_declarations, without_unread_declarations};
    use std::borrow::Cow;

    #[test]
    fn a_browser_drops_what_is_neither_a_declaration_nor_a_rule() {
        for (css, dropped) in [
            (
                "a{--color-Organic Search: red;--b:c}",
                vec!["--color-Organic Search: red"],
            ),
            ("a{*zoom:1;color:red}", vec!["*zoom:1"]),
            ("a{color:red;oops}", vec!["oops"]),
            ("a{color:red;oops", vec!["oops"]),
            ("@media print{a{x y;b:c}}", vec!["x y"]),
            ("a{1px (;}) ;b:c}", vec!["1px (;})"]),
            ("a{\"b;c\" d;e:f}", vec!["\"b;c\" d"]),
        ] {
            let found: Vec<_> = unread_declarations(css)
                .into_iter()
                .map(|range| &css[range])
                .collect();
            assert_eq!(found, dropped, "{css}");
        }
    }

    #[test]
    fn everything_a_browser_reads_stays() {
        for css in [
            "",
            "a{color:red}",
            "a{color /* c */ : red;}",
            "a b;c d{e:f}",
            "@import 'a;b';a{b:c}",
            "a{&:hover{b:c}.d &{e:f}@media{g:h}i:j}",
            "a{--x:{b c;d};--y:;e:f}",
            "@font-face{src:url(a;b)}",
            "@keyframes k{33.3%{a:b}to{c:d}}",
            "@layer base{:where(.a)[b=c],d>e{f:g}}",
            "a:hover{b:c}}d{e:f}",
            "a{@containers b{c:d}@container{e:f}}",
            "@container a (b){c{d:e}}",
        ] {
            assert!(unread_declarations(css).is_empty(), "{css}");
            assert_eq!(without_unread_declarations(Cow::Borrowed(css)), css);
        }
    }

    #[test]
    fn dropped_text_becomes_spaces_and_every_other_byte_stays() {
        for (css, read) in [
            ("a{b c;d:e}", "a{    d:e}"),
            ("a{b\n c;d:e}", "a{ \n   d:e}"),
            ("a{;b:c;;}", "a{ b:c; }"),
            ("a{é \"é\";b:c}", "a{        b:c}"),
            (
                "a{@container b-c (width>1px){--d:e;f:g}}",
                "a{@container                {--d:e;f:g}}",
            ),
            (
                "a{@media (width>1px){b:c}}@media (d){e{f:g}}",
                "a{@media x          {b:c}}@media (d){e{f:g}}",
            ),
            ("a{@media(b){;c:d}}", "a{@media(b){ c:d}}"),
            ("a{@container(b){--c: ;d:e}}", "a{@container   {--c: ;d:e}}"),
            (
                "@layer a{b{@Container c not (d){e:f}}}",
                "@layer a{b{@Container          {e:f}}}",
            ),
        ] {
            assert_eq!(without_unread_declarations(Cow::Borrowed(css)), read);
        }
    }
}
