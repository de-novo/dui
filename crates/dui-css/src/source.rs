//! Stylesheet source access shared by adapters.
//!
//! Adapters own file discovery and reading. This crate receives already loaded text and, when
//! available, the tree-sitter tree produced from exactly that text.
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

pub fn parse_stylesheet(
    path: &str,
    src: String,
    parser: &mut Parser,
) -> Result<StylesheetFile, String> {
    parser
        .set_language(&tree_sitter_css::LANGUAGE.into())
        .map_err(|error| error.to_string())?;
    let tree = parser
        .parse(src.as_bytes(), None)
        .ok_or("parse interrupted")?;
    Ok(StylesheetFile {
        path: path.into(),
        src,
        tree,
    })
}
