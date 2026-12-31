//! Stylesheet source access shared by adapters.
//!
//! Adapters own file discovery and reading. This crate receives already loaded text and, when
//! available, the tree-sitter tree produced from exactly that text.
use crate::syntax::{consume_css_escape, find_subslice, skip_string, without_unread_declarations};
use std::{borrow::Cow, ops::Range};

use dui_core::source_model::Location;
use tree_sitter::{Node as Ast, Parser, Tree};

pub trait Stylesheet {
    fn path(&self) -> &str;
    fn src(&self) -> &str;
    fn tree(&self) -> &Tree;

    fn text<'a>(&'a self, node: Ast<'_>) -> &'a str {
        &self.src()[node.byte_range()]
    }

    fn loc(&self, node: Ast<'_>) -> Location {
        let position = node.start_position();
        let src = self.src();
        Location {
            file: self.path().into(),
            line: position.row as u32 + 1,
            column: src[node.start_byte() - position.column..node.start_byte()]
                .chars()
                .count() as u32
                + 1,
            start: node.start_byte() as u32,
            end: node.end_byte() as u32,
        }
    }

    /// The place of a byte range that no node of the tree stands for.
    fn loc_of(&self, range: Range<usize>) -> Location {
        let before = &self.src()[..range.start];
        let line_start = before.rfind('\n').map_or(0, |end| end + 1);
        Location {
            file: self.path().into(),
            line: before.matches('\n').count() as u32 + 1,
            column: before[line_start..].chars().count() as u32 + 1,
            start: range.start as u32,
            end: range.end as u32,
        }
    }
}

pub fn children(node: Ast<'_>) -> Vec<Ast<'_>> {
    node.named_children(&mut node.walk())
        .filter(|child| child.kind() != "comment")
        .collect()
}

/// Owned CSS source used when a caller does not already have a parse tree.
pub struct StylesheetFile {
    pub path: String,
    pub src: String,
    pub tree: Tree,
}

impl Stylesheet for StylesheetFile {
    fn path(&self) -> &str {
        &self.path
    }

    fn src(&self) -> &str {
        &self.src
    }

    fn tree(&self) -> &Tree {
        &self.tree
    }
}

impl StylesheetFile {
    pub fn parse(path: impl Into<String>, src: String) -> Result<Self, String> {
        let mut parser = Parser::new();
        parse_stylesheet(&path.into(), src, &mut parser)
    }
}

/// Owned CSS source parsed from a slice inside an enclosing document (such as an inline `<style>`),
/// shifting reported source locations back to the enclosing file's byte, line, and column coordinates.
pub struct OffsetStylesheetFile {
    pub file: StylesheetFile,
    pub byte: u32,
    pub line: u32,
    pub column: u32,
}

impl OffsetStylesheetFile {
    pub fn new(file: StylesheetFile, byte: u32, line: u32, column: u32) -> Self {
        Self {
            file,
            byte,
            line,
            column,
        }
    }

    pub fn unshifted(file: StylesheetFile) -> Self {
        Self {
            file,
            byte: 0,
            line: 1,
            column: 1,
        }
    }
}

impl Stylesheet for OffsetStylesheetFile {
    fn path(&self) -> &str {
        self.file.path()
    }

    fn src(&self) -> &str {
        self.file.src()
    }

    fn tree(&self) -> &Tree {
        self.file.tree()
    }

    fn loc(&self, node: Ast<'_>) -> Location {
        self.shifted(self.file.loc(node))
    }

    fn loc_of(&self, range: Range<usize>) -> Location {
        self.shifted(self.file.loc_of(range))
    }
}

impl OffsetStylesheetFile {
    fn shifted(&self, mut loc: Location) -> Location {
        if loc.line == 1 {
            loc.column = self.column.saturating_add(loc.column.saturating_sub(1));
        }
        loc.line = self.line.saturating_add(loc.line.saturating_sub(1));
        loc.start = self.byte.saturating_add(loc.start);
        loc.end = self.byte.saturating_add(loc.end);
        loc
    }
}

pub fn parse_stylesheet(
    path: &str,
    src: String,
    parser: &mut Parser,
) -> Result<StylesheetFile, String> {
    parser
        .set_language(&tree_sitter_css::LANGUAGE.into())
        .map_err(|error| error.to_string())?;
    let tree = parser
        .parse(parser_input(&src).as_bytes(), None)
        .ok_or("parse interrupted")?;
    Ok(StylesheetFile {
        path: path.into(),
        src,
        tree,
    })
}

/// The text tree-sitter-css should parse for `src`.
///
/// tree-sitter-css has no url-token (CSS Syntax Level 3, "consume a url token"). It splits the
/// body of an unquoted `url(…)` into ordinary values, so a valid body that contains `[`, `]`,
/// `{`, `}` or `;` (for example a variable-font file name such as `Font[wght].ttf`) can end the
/// surrounding rule early and swallow the rules after it. A browser reads that body as one
/// token.
///
/// The returned text replaces every byte of each valid unquoted url-token body with `x`. The
/// length is unchanged, so every node keeps the byte range it has in `src`, and callers keep
/// reading declaration text from `src` itself. A quoted `url("…")`, a bad url (a quote, `(`,
/// inner whitespace or a non-printable code point in the body) and `url(` inside a comment or a
/// string are left as they are.
///
/// CSS identifiers also accept non-ASCII code points (CSS Syntax §4.2). Outside strings,
/// comments and escapes, give the grammar ASCII name bytes of equal length. Otherwise a
/// sequence of valid class names can turn the entire stylesheet into one ERROR node.
/// Escapes are valid identifier code points too (CSS Syntax §2.1): `\#` or a hex escape
/// can occur in an ID selector even though the grammar accepts escapes only in class
/// names. Replace each complete escape with same-length ASCII name bytes so the grammar
/// sees the same rule structure. What a browser drops from a block becomes spaces
/// (`syntax::unread_declarations`), and a keyframe offset gets a digit for its decimal point
/// (`keyframe_offsets`). Selectors and values still come from the original source.
pub fn parser_input(src: &str) -> Cow<'_, str> {
    crate::keyframe_offsets::without_points(without_unread_declarations(with_plain_tokens(src)))
}

/// `src` with ASCII name bytes for url bodies, escapes and non-ASCII names, and a space
/// for a slash immediately before a function.
pub(crate) fn with_plain_tokens(src: &str) -> Cow<'_, str> {
    let bytes = src.as_bytes();
    let mut masked: Option<Vec<u8>> = None;
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i = find_subslice(bytes, i + 2, b"*/").map_or(bytes.len(), |end| end + 2);
            }
            // CSS Syntax §4.3.1 gives a slash its own delimiter token.
            // tree-sitter-css instead joins it to a following function name,
            // so a fallback comma looks like a stray comma in parentheses.
            // Keep the boundary here. Value parsers read the original slash.
            b'/' if crate::syntax::consume_ident_token(src, i + 1)
                .is_some_and(|end| bytes.get(end) == Some(&b'(')) =>
            {
                masked.get_or_insert_with(|| bytes.to_vec())[i] = b' ';
                i += 1;
            }
            quote @ (b'"' | b'\'') => i = skip_string(bytes, i + 1, quote),
            b'\\' => {
                if let Some(end) = consume_css_escape(src, i) {
                    masked.get_or_insert_with(|| bytes.to_vec())[i..end].fill(b'x');
                    i = end;
                } else {
                    i += 1;
                }
            }
            0x80..=0xff => {
                let start = i;
                while bytes.get(i).is_some_and(|byte| !byte.is_ascii()) {
                    i += 1;
                }
                masked.get_or_insert_with(|| bytes.to_vec())[start..i].fill(b'x');
            }
            _ if starts_url_token(bytes, i) => {
                let open = i + 4;
                match url_token_body(bytes, open) {
                    Some((start, end, close)) => {
                        if end > start {
                            let out = masked.get_or_insert_with(|| bytes.to_vec());
                            out[start..end].fill(b'x');
                        }
                        i = close + 1;
                    }
                    None => i = open,
                }
            }
            _ => i += 1,
        }
    }
    match masked.map(String::from_utf8) {
        Some(Ok(text)) => Cow::Owned(text),
        // Only whole UTF-8 sequences are replaced by ASCII bytes, so the
        // result is always UTF-8; fall back to the source if that ever does not hold.
        Some(Err(_)) | None => Cow::Borrowed(src),
    }
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-' || byte >= 0x80
}

/// `url(` as a whole identifier followed directly by `(`, matched ASCII case-insensitively.
fn starts_url_token(bytes: &[u8], i: usize) -> bool {
    bytes
        .get(i..i + 4)
        .is_some_and(|head| head.eq_ignore_ascii_case(b"url("))
        && (i == 0 || !is_name_byte(bytes[i - 1]) && bytes[i - 1] != b'\\')
}

fn is_css_whitespace(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | b'\x0c')
}

/// For the text after `url(`, the body range and the index of the closing `)` when it is a
/// valid url-token. `None` for a function with a string argument or a bad url.
fn url_token_body(bytes: &[u8], open: usize) -> Option<(usize, usize, usize)> {
    let mut i = open;
    while i < bytes.len() && is_css_whitespace(bytes[i]) {
        i += 1;
    }
    if matches!(bytes.get(i), Some(b'"' | b'\'')) {
        return None;
    }
    let start = i;
    while i < bytes.len() {
        match bytes[i] {
            b')' => return Some((start, i, i)),
            byte if is_css_whitespace(byte) => {
                let end = i;
                while i < bytes.len() && is_css_whitespace(bytes[i]) {
                    i += 1;
                }
                return (bytes.get(i) == Some(&b')')).then_some((start, end, i));
            }
            b'"' | b'\'' | b'(' | 0x00..=0x08 | 0x0b | 0x0e..=0x1f | 0x7f => return None,
            b'\\' => {
                if matches!(bytes.get(i + 1), None | Some(b'\n' | b'\r' | b'\x0c')) {
                    return None;
                }
                i += 2;
            }
            _ => i += 1,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_input_masks_only_valid_unquoted_url_bodies() {
        let src = "a{src:url(/f/G[wght].ttf) format('x')}b{c:URL( d;e{} )}";
        assert_eq!(
            parser_input(src),
            "a{src:url(xxxxxxxxxxxxxx) format('x')}b{c:URL( xxxxx )}"
        );
        for kept in [
            "a{b:url('q[1].png')}",
            "a{b:url(\"q[1].png\")}",
            "a{b:url(a b)}",
            "a{b:url(a'b)}",
            "a{b:url(a(b)}",
            "a{b:myurl(q[1])}",
            "/* url(q[1]) */a{}",
            "a{content:\"url(q[1])\"}",
            "a{b:url(q[1]",
        ] {
            assert_eq!(parser_input(kept), kept, "{kept}");
        }
        let escaped = "a{b:url(q\\)[1])}";
        assert_eq!(parser_input(escaped), "a{b:url(xxxxxx)}");
        let wide = "a{b:url(é[1].png)}";
        let masked = parser_input(wide);
        assert_eq!(masked.len(), wide.len());
        assert!(masked.starts_with("a{b:url(x") && masked.ends_with("x)}"));
    }

    #[test]
    fn slash_before_a_function_only_separates_tokens() {
        let css =
            r#"a{content:"/var(--x,1)";/* /var( */width:calc(2px/VAR(--x,1));src:url("/var(")}"#;
        assert_eq!(parser_input(css), css.replace("/VAR(", " VAR("));
    }

    #[test]
    fn valid_ident_escapes_are_masked_without_changing_offsets() {
        let src = r"#\# .before{content:'\#'}#\31 23 .after{display:grid}";
        let masked = parser_input(src);
        assert_eq!(masked.len(), src.len());
        assert_eq!(
            masked,
            r"#xx .before{content:'\#'}#xxxx23 .after{display:grid}"
        );
        assert_eq!(parser_input(".a\\\n{color:red}"), ".a\\\n{color:red}");
    }

    #[test]
    fn non_ascii_names_keep_selector_text_offsets_and_later_rules() {
        let css = ".ͼ1.활성{color:red} .編集{display:flex} .next{display:grid}";
        let file = StylesheetFile::parse("x.css", css.into()).expect("parse");
        assert!(!file.tree.root_node().has_error());
        let table = crate::parse_file(&file);
        let rules = &table.model.rules;
        assert_eq!(rules.len(), 3);
        assert_eq!(rules[0].selector, ".ͼ1.활성");
        assert_eq!(rules[1].selector, ".編集");
        assert_eq!(rules[2].declarations[0].from.text, "display:grid");
        let escaped = r#".\한{content:"한"}/*한*/"#;
        let masked = parser_input(escaped);
        assert_eq!(masked.len(), escaped.len());
        assert_eq!(masked, ".xxxx{content:\"한\"}/*한*/");
        let file = StylesheetFile::parse("escaped.css", escaped.into()).expect("parse");
        assert!(!file.tree.root_node().has_error());
        let table = crate::parse_file(&file);
        assert_eq!(
            table.model.rules[0].selector,
            escaped.split('{').next().expect("selector")
        );
        assert_eq!(
            table.model.rules[0].selector_ast.compounds[0].classes,
            vec!["한"]
        );
    }

    #[test]
    fn a_semicolon_inside_an_unquoted_url_stays_in_the_value() {
        // CSS Syntax Level 3: `;` is an ordinary code point inside a url-token, so the
        // declaration is valid and its value is the whole token.
        let css = ".icon{background-image:url(../media/icon-a.svg;)}";
        let file = StylesheetFile::parse("x.css", css.into()).expect("parse");
        assert!(!file.tree().root_node().has_error());
        let table = crate::parse_file(&file);
        assert_eq!(table.model.rules.len(), 1);
        let declarations = &table.model.rules[0].declarations;
        assert_eq!(declarations.len(), 1, "{declarations:?}");
        assert_eq!(declarations[0].css_property, "background-image");
        assert_eq!(
            declarations[0].from.text,
            "background-image:url(../media/icon-a.svg;)"
        );
        assert!(table.model.match_limits.is_empty());
    }

    #[test]
    fn a_bracketed_url_body_does_not_swallow_the_next_rule() {
        let css = "@font-face{src:url(/f/G[wght].ttf) format('truetype');font-family:X}\n.a{text-align:center}";
        let file = StylesheetFile::parse("x.css", css.into()).expect("parse");
        assert!(
            !file.tree().root_node().has_error(),
            "{}",
            file.tree().root_node().to_sexp()
        );
        let table = crate::parse_file(&file);
        assert_eq!(table.model.rules.len(), 1);
        assert_eq!(table.model.rules[0].selector, ".a");
        assert!(
            table.model.match_limits.is_empty(),
            "{:?}",
            table.model.match_limits
        );
    }

    #[test]
    fn offset_stylesheet_shifts_first_and_subsequent_lines_and_bytes() {
        let prefix = "<!doctype html>\n<html><head><title>한글</title><style>";
        let css = "p { width: 10px; }\nspan { height: 20px; }";
        let start = prefix.len() as u32;
        let line = 2;
        let column = prefix.rsplit('\n').next().expect("line").chars().count() as u32 + 1;
        let parsed = StylesheetFile::parse("page.html", css.into()).expect("parse");
        let shifted = OffsetStylesheetFile::new(parsed, start, line, column);
        let table = crate::parse_file(&shifted);
        assert_eq!(table.model.rules.len(), 2);

        let first = &table.model.rules[0].declarations[0].from.location;
        let first_offset = css.find("width: 10px").expect("first decl") as u32;
        assert_eq!(first.file, "page.html");
        assert_eq!(first.line, 2);
        assert_eq!(first.column, column + first_offset);
        assert_eq!(first.start, start + first_offset);
        assert_eq!(
            first.end,
            start + first_offset + "width: 10px;".len() as u32
        );

        let second = &table.model.rules[1].declarations[0].from.location;
        let second_offset = css.find("height: 20px").expect("second decl") as u32;
        assert_eq!(second.file, "page.html");
        assert_eq!(second.line, 3);
        assert_eq!(second.column, "span { ".len() as u32 + 1);
        assert_eq!(second.start, start + second_offset);
        assert_eq!(
            second.end,
            start + second_offset + "height: 20px;".len() as u32
        );

        let unshifted =
            OffsetStylesheetFile::unshifted(StylesheetFile::parse("a.css", css.into()).expect("p"));
        let plain = crate::parse_file(&unshifted);
        let plain_first = &plain.model.rules[0].declarations[0].from.location;
        assert_eq!(
            (plain_first.line, plain_first.column, plain_first.start),
            (1, 5, 4)
        );
    }
}
