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

/// One top-level `@font-palette-values` block: its dashed name and descriptors.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FontPaletteRule {
    pub name: String,
    pub descriptors: BTreeMap<String, String>,
    pub location: Location,
}

impl FontPaletteRule {
    /// The `override-colors` descriptor as (palette entry, colour as `#rrggbb[aa]`) pairs
    /// (CSS Fonts 4 §9.2.3). `None` when the descriptor is absent or invalid, which leaves the
    /// base palette as it is. A colour that needs the page's context, such as `currentcolor`,
    /// makes the descriptor invalid, as in Chrome.
    pub fn overrides(&self) -> Option<Vec<(u32, String)>> {
        self.descriptors
            .get("override-colors")?
            .split(',')
            .map(|entry| {
                let (index, colour) = entry.trim().split_once(char::is_whitespace)?;
                let index = index.parse::<u32>().ok()?;
                match crate::value::color(colour)? {
                    dui_core::source_model::StyleValue::Color { value, .. }
                        if value.starts_with('#') =>
                    {
                        Some((index, value))
                    }
                    _ => None,
                }
            })
            .collect()
    }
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
    pub palettes: Vec<FontPaletteRule>,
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
        if node.kind() != "at_rule" {
            continue;
        }
        let text = file.text(node).trim_start();
        let head = text.to_ascii_lowercase();
        if head.starts_with("@font-face") {
            out.faces.push(FontFaceRule {
                descriptors: block_descriptors(file, node),
                location: file.loc(node),
                start: node.start_byte() as u32,
            });
        } else if let Some(rest) = head.strip_prefix("@font-palette-values") {
            let name = rest
                .split(['{', ' ', '\t', '\n'])
                .find(|part| !part.is_empty());
            if let Some(name) = name.filter(|name| name.starts_with("--")) {
                // The name keeps its source case: dashed idents are case-sensitive.
                let at = text.len() - rest.len() + rest.find(name).unwrap_or_default();
                out.palettes.push(FontPaletteRule {
                    name: text.get(at..at + name.len()).unwrap_or(name).to_owned(),
                    descriptors: block_descriptors(file, node),
                    location: file.loc(node),
                });
            }
        }
    }
    out
}

/// The declarations in the block of one at-rule, by lower-case name. A later declaration of
/// the same descriptor replaces an earlier one.
fn block_descriptors<S: Stylesheet + ?Sized>(
    file: &S,
    node: tree_sitter::Node<'_>,
) -> BTreeMap<String, String> {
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
    descriptors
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

/// One entry of a font `src` descriptor (CSS Fonts 4 §4.3): a `url()` with its `format()` and
/// `tech()` hints, or a `local()` name. An entry with neither has no URL and no name.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FontSrc {
    pub url: Option<String>,
    pub local: Option<String>,
    pub format: Option<String>,
    pub tech: Vec<String>,
}

/// Parse the entries of a font `src` descriptor in source order.
pub fn parse_font_src(src: &str) -> Vec<FontSrc> {
    split_src_list(src)
        .into_iter()
        .map(|part| FontSrc {
            url: function_argument(&part, "url").map(unquote),
            local: function_argument(&part, "local").map(unquote),
            format: function_argument(&part, "format").map(unquote),
            tech: function_argument(&part, "tech")
                .into_iter()
                .flat_map(|list| list.split(','))
                .map(|keyword| keyword.trim().to_ascii_lowercase())
                .filter(|keyword| !keyword.is_empty())
                .collect(),
        })
        .collect()
}

/// Browser font container magic for the archive-supported local suffixes.
pub use dui_core::source_model::font_magic_matches;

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
            parse_font_src(
                "local(\"A\"), url('./a.woff2') format(\"woff2\") tech(color-COLRv1, variations)"
            ),
            vec![
                FontSrc {
                    local: Some("A".into()),
                    ..FontSrc::default()
                },
                FontSrc {
                    url: Some("./a.woff2".into()),
                    format: Some("woff2".into()),
                    tech: vec!["color-colrv1".into(), "variations".into()],
                    ..FontSrc::default()
                }
            ]
        );
    }

    #[test]
    fn palette_rules_give_their_override_colours_as_hex() {
        let file = StylesheetFile::parse(
            "style.css",
            "@font-palette-values --mix{font-family:T;override-colors:0 #0a0, 2 rgb(240 120 0 / 50%)}\n\
             @font-palette-values --bad{override-colors:0 currentcolor}\n"
                .into(),
        )
        .expect("parse");
        let scan = scan_fonts(&file);
        assert_eq!(scan.palettes[0].name, "--mix");
        assert_eq!(
            scan.palettes[0].overrides(),
            Some(vec![(0, "#00aa00".to_owned()), (2, "#f0780080".to_owned())])
        );
        assert_eq!(scan.palettes[1].overrides(), None);
    }
}
