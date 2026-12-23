//! One parsed stylesheet and the stylesheets it imports.

use super::document::line_column;
use super::url::Url;
use crate::syntax::children;
use dui_core::source_model as m;
use sha2::{Digest, Sha256};
use tree_sitter::{Node as Ast, Parser};

pub(super) const MAX_CSS_BYTES: u64 = 1024 * 1024;

pub(super) fn unquote_css(raw: &str) -> String {
    let raw = raw.trim();
    raw.strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .or_else(|| raw.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
        .unwrap_or(raw)
        .trim()
        .to_owned()
}

pub(super) struct CssSheet {
    pub(super) id: String,
    pub(super) src: String,
    pub(super) tree: tree_sitter::Tree,
    pub(super) fallback_location: Option<m::Location>,
    pub(super) sha256: Option<String>,
    pub(super) base_url: Option<Url>,
}

impl CssSheet {
    pub(super) fn parse(
        id: String,
        src: String,
        fallback_location: Option<m::Location>,
        base_url: Option<Url>,
    ) -> Result<Self, String> {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_css::LANGUAGE.into())
            .map_err(|e| e.to_string())?;
        let tree = parser
            .parse(dui_css::parser_input(&src).as_bytes(), None)
            .ok_or("parse interrupted")?;
        let sha256 = base_url
            .as_ref()
            .map(|_| format!("{:x}", Sha256::digest(src.as_bytes())));
        Ok(Self {
            id,
            src,
            tree,
            fallback_location,
            sha256,
            base_url,
        })
    }

    pub(super) fn text(&self, node: Ast<'_>) -> &str {
        &self.src[node.byte_range()]
    }

    pub(super) fn location(&self, node: Ast<'_>) -> m::Location {
        if let Some(fallback) = &self.fallback_location {
            return fallback.clone();
        }
        let (line, column) = line_column(&self.src, node.start_byte());
        m::Location {
            file: self.id.clone(),
            line,
            column,
            start: node.start_byte() as u32,
            end: node.end_byte() as u32,
        }
    }
}

pub(super) fn import_urls(sheet: &CssSheet) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![sheet.tree.root_node()];
    while let Some(node) = stack.pop() {
        if node.kind() == "import_statement" {
            let text = sheet.text(node);
            if let Some(rest) = text.trim_start().strip_prefix("@import") {
                let rest = rest.trim_start();
                let raw = if let Some(url) =
                    rest.strip_prefix("url(").and_then(|v| v.split(')').next())
                {
                    unquote_css(url)
                } else {
                    unquote_css(rest.split([';', ' ']).next().unwrap_or_default())
                };
                if !raw.is_empty() {
                    out.push(raw);
                }
            }
        }
        stack.extend(children(node));
    }
    out
}
