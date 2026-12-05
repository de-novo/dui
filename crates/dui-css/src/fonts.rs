//! Pure `@font-face` and stylesheet-import scanning shared by web adapters.
//!
//! This module parses facts from stylesheet text supplied by an adapter. It performs no file,
//! network, clock, process, or randomness work; callers own resource resolution and reading.

use crate::{Stylesheet, children};
use dui_core::source_model::Location;
use std::collections::BTreeMap;

/// One top-level `@font-face` block. Descriptor values are source text with comments handled by
/// the CSS parser; no font resource is fetched or trusted here.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FontFaceRule {
    pub descriptors: BTreeMap<String, String>,
    pub location: Location,
    pub start: u32,
}

/// One top-level `@import` URL.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StylesheetImport {
    pub url: String,
    pub location: Location,
}

/// Font-relevant facts in one stylesheet.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FontScan {
    pub faces: Vec<FontFaceRule>,
    pub imports: Vec<StylesheetImport>,
}

fn unquote(raw: &str) -> String {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && matches!(bytes[0], b'"' | b'\'') && bytes[bytes.len() - 1] == bytes[0] {
        trimmed[1..trimmed.len() - 1].replace('\\', "")
    } else {
        trimmed.replace('\\', "")
    }
}

fn declaration_parts(raw: &str) -> Option<(String, String)> {
    let (name, value) = raw.split_once(':')?;
    let name = name.trim().to_ascii_lowercase();
    if name.is_empty() {
        return None;
    }
    let mut value = value.trim().trim_end_matches(';').trim().to_owned();
    if let Some(stripped) = value
        .to_ascii_lowercase()
        .strip_suffix("!important")
        .map(str::len)
        .and_then(|len| value.get(..value.len() - len))
    {
        value = stripped.trim_end().to_owned();
    }
    Some((name, value))
}

fn import_url(raw: &str) -> Option<String> {
    let rest = raw.trim().strip_prefix("@import")?.trim();
    if let Some(rest) = rest.strip_prefix("url") {
        let open = rest.find('(')?;
        let close = rest[open + 1..].find(')')? + open + 1;
        return Some(unquote(&rest[open + 1..close]));
    }
    let first = rest.chars().next()?;
    if !matches!(first, '"' | '\'') {
        return None;
    }
    let mut end = 1usize;
    for (index, ch) in rest.char_indices().skip(1) {
        if ch == first {
            end = index;
            break;
        }
    }
    (end > 1).then(|| unquote(&rest[1..end]))
}

/// Scan only top-level font facts. Nested `@font-face` blocks are intentionally ignored because
/// they are not document font faces; comments never reach this AST walker.
pub fn scan_fonts<S: Stylesheet + ?Sized>(file: &S) -> FontScan {
    let mut out = FontScan::default();
    for node in children(file.tree().root_node()) {
        if node.kind() == "import_statement" {
            if let Some(url) = import_url(file.text(node)) {
                out.imports.push(StylesheetImport {
                    url,
                    location: file.loc(node),
                });
            }
            continue;
        }
        if node.kind() != "at_rule"
            || !file
                .text(node)
                .trim_start()
                .to_ascii_lowercase()
                .starts_with("@font-face")
        {
            continue;
        }
        let mut descriptors = BTreeMap::new();
        for child in children(node) {
            if child.kind() != "block" {
                continue;
            }
            for item in children(child) {
                if item.kind() != "declaration" {
                    continue;
                }
                if let Some((name, value)) = declaration_parts(file.text(item)) {
                    descriptors.insert(name, value);
                }
            }
        }
        out.faces.push(FontFaceRule {
            descriptors,
            location: file.loc(node),
            start: node.start_byte() as u32,
        });
    }
    out
}

fn split_src_list(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut quote = None;
    let mut start = 0usize;
    for (index, ch) in src.char_indices() {
        match (quote, ch) {
            (Some(_), '\\') => {}
            (Some(active), c) if c == active => quote = None,
            (None, '"' | '\'') => quote = Some(ch),
            (None, '(') => depth += 1,
            (None, ')') => depth = depth.saturating_sub(1),
            (None, ',') if depth == 0 => {
                out.push(src[start..index].trim().to_owned());
                start = index + 1;
            }
            _ => {}
        }
    }
    out.push(src[start..].trim().to_owned());
    out.into_iter().filter(|part| !part.is_empty()).collect()
}

fn function_argument<'a>(part: &'a str, name: &str) -> Option<&'a str> {
    let lower = part.to_ascii_lowercase();
    let at = lower.find(&format!("{name}("))?;
    let value_start = at + name.len() + 1;
    let after = part.get(value_start..)?;
    let mut depth = 1usize;
    let mut quote = None;
    for (index, ch) in after.char_indices() {
        match (quote, ch) {
            (Some(active), c) if c == active => quote = None,
            (None, '"' | '\'') => quote = Some(ch),
            (None, '(') => depth += 1,
            (None, ')') => {
                depth -= 1;
                if depth == 0 {
                    return after.get(..index);
                }
            }
            _ => {}
        }
    }
    None
}

/// Parse the URL entries in a font `src` descriptor. `local()` entries are represented without a
/// URL so callers can report them as unsupported archive resources rather than inventing bytes.
pub fn parse_font_src(src: &str) -> Vec<(Option<String>, Option<String>)> {
    split_src_list(src)
        .into_iter()
        .map(|part| {
            let url = function_argument(&part, "url").map(unquote);
            let format = function_argument(&part, "format").map(unquote);
            (url, format)
        })
        .collect()
}

/// Browser font container magic for the archive-supported local suffixes.
pub fn font_magic_matches(extension: &str, bytes: &[u8]) -> bool {
    match extension {
        "woff2" => bytes.starts_with(b"wOF2"),
        "woff" => bytes.starts_with(b"wOFF"),
        "ttf" => bytes.starts_with(&[0, 1, 0, 0]) || bytes.starts_with(b"true"),
        "otf" => bytes.starts_with(b"OTTO"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StylesheetFile;

    #[test]
    fn scans_top_level_faces_and_imports() {
        let file = StylesheetFile::parse(
            "style.css",
            "@import './extra.css';\n@font-face{font-family:'Fixture Sans';src:url('./a.woff2') format(\"woff2\");font-weight:400}\n@media x{@font-face{font-family:Nested}}\n"
                .into(),
        )
        .expect("parse");
        let scan = scan_fonts(&file);
        assert_eq!(scan.imports[0].url, "./extra.css");
        assert_eq!(scan.faces.len(), 1);
        assert_eq!(
            scan.faces[0]
                .descriptors
                .get("font-family")
                .map(String::as_str),
            Some("'Fixture Sans'")
        );
        assert_eq!(
            parse_font_src("local(\"A\"), url('./a.woff2') format(\"woff2\")"),
            vec![
                (None, None),
                (Some("./a.woff2".into()), Some("woff2".into()))
            ]
        );
    }
}
