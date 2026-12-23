//! Cascade layer names and their order (CSS Cascade 5 §6.4).

use super::ident::{consume_css_escape, is_css_ident_char, is_css_ident_with_escapes};
use crate::source::children;
use tree_sitter::Node as Ast;

/// CSS Cascading and Inheritance Level 5 layer tree.
///
/// Layers are ordered by first appearance within their parent, and every nested sub-layer has
/// lower normal-cascade priority than unlayered rules directly inside its parent layer
/// (depth-first post-order).
#[derive(Default)]
pub struct LayerTree {
    roots: Vec<LayerNode>,
    next_id: usize,
    next_anonymous: usize,
}

struct LayerNode {
    pub(super) id: usize,
    segment: String,
    full_name: String,
    children: Vec<LayerNode>,
}

impl LayerTree {
    /// Register a `<layer-name>` (single or dot-separated) relative to `parent`, returning its
    /// stable layer ID and full canonical name.
    pub fn register(&mut self, parent: Option<&str>, name: &str) -> (usize, String) {
        let mut segments: Vec<&str> = Vec::new();
        if let Some(parent) = parent {
            segments.extend(parent.split('.').filter(|s| !s.is_empty()));
        }
        segments.extend(name.split('.').filter(|s| !s.is_empty()));
        self.register_segments(&segments)
    }

    /// Register a unique anonymous layer (`@layer { ... }`) under `parent`.
    pub fn register_anonymous(&mut self, parent: Option<&str>) -> (usize, String) {
        let token = format!("<anonymous#{}>", self.next_anonymous);
        self.next_anonymous += 1;
        let mut segments: Vec<&str> = Vec::new();
        if let Some(parent) = parent {
            segments.extend(parent.split('.').filter(|s| !s.is_empty()));
        }
        segments.push(&token);
        self.register_segments(&segments)
    }

    fn register_segments(&mut self, segments: &[&str]) -> (usize, String) {
        let mut prefix = String::new();
        let mut current = &mut self.roots;
        let mut last_id = 0usize;
        let mut last_full = String::new();
        for segment in segments {
            if !prefix.is_empty() {
                prefix.push('.');
            }
            prefix.push_str(segment);
            let pos = if let Some(pos) = current.iter().position(|node| node.segment == *segment) {
                pos
            } else {
                let id = self.next_id;
                self.next_id += 1;
                current.push(LayerNode {
                    id,
                    segment: (*segment).to_owned(),
                    full_name: prefix.clone(),
                    children: Vec::new(),
                });
                current.len() - 1
            };
            last_id = current[pos].id;
            last_full = current[pos].full_name.clone();
            current = &mut current[pos].children;
        }
        (last_id, last_full)
    }

    /// Emit all registered layer names in CSS Cascade 5 priority order (lowest priority first).
    pub fn ordered_names(&self) -> Vec<String> {
        let mut out = Vec::with_capacity(self.next_id);
        fn visit(nodes: &[LayerNode], out: &mut Vec<String>) {
            for node in nodes {
                visit(&node.children, out);
                out.push(node.full_name.clone());
            }
        }
        visit(&self.roots, &mut out);
        out
    }

    /// Map each layer `id` returned by `register*` to its CSS Cascade 5 post-order rank.
    pub fn post_order_ranks(&self) -> Vec<usize> {
        let mut ranks = vec![0usize; self.next_id];
        let mut order = 0usize;
        fn visit(nodes: &[LayerNode], ranks: &mut [usize], order: &mut usize) {
            for node in nodes {
                visit(&node.children, ranks, order);
                ranks[node.id] = *order;
                *order += 1;
            }
        }
        visit(&self.roots, &mut ranks, &mut order);
        ranks
    }
}

/// Validate a CSS Cascade 5 `<layer-name>`: `<ident> [ '.' <ident> ]*` with no internal whitespace.
pub fn is_layer_name(name: &str) -> bool {
    !name.is_empty() && name.split('.').all(is_css_ident_with_escapes)
}

/// Result of recovering a dotted `@layer` rule split across sibling AST nodes by `tree-sitter-css`.
pub enum DottedLayer<'a> {
    Statement {
        names: Vec<String>,
        next_index: usize,
        range: (usize, usize),
        /// When a following rule (e.g. `[attr]{...}` or `.foo{...}`) immediately follows
        /// `@layer a.b;`, `tree-sitter-css` may merge `.b;` into that rule's selector list.
        /// `(rule_node, selector_start_byte)` preserves that following rule intact.
        trailing_rule: Option<(Ast<'a>, usize)>,
    },
    Block {
        name: String,
        block: Ast<'a>,
        next_index: usize,
        header_range: (usize, usize),
    },
}

fn skip_ws_and_comments(src: &str, mut pos: usize) -> usize {
    let bytes = src.as_bytes();
    while pos < bytes.len() {
        if bytes[pos].is_ascii_whitespace() {
            pos += 1;
        } else if bytes[pos] == b'/' && bytes.get(pos + 1) == Some(&b'*') {
            pos += 2;
            while pos + 1 < bytes.len() && !(bytes[pos] == b'*' && bytes[pos + 1] == b'/') {
                pos += 1;
            }
            pos = (pos + 2).min(bytes.len());
        } else {
            break;
        }
    }
    pos
}

fn parse_layer_name_at(src: &str, start: usize) -> Option<(String, usize)> {
    let bytes = src.as_bytes();
    let mut pos = start;
    while pos < bytes.len() {
        let c = src[pos..].chars().next()?;
        if c == '\\' {
            pos = consume_css_escape(src, pos)?;
        } else if is_css_ident_char(c) || c == '.' {
            pos += c.len_utf8();
        } else {
            break;
        }
    }
    let slice = &src[start..pos];
    if is_layer_name(slice) {
        Some((slice.to_owned(), pos))
    } else {
        None
    }
}

/// Attempt to recover a dotted `@layer` statement or block starting at `kids[index]`.
///
/// `tree-sitter-css` does not allow `.` inside `@layer` names, so it ends the `at_rule` with a
/// `MISSING ";"` before the first `.` and parses `.sub;` as an `ERROR` node or `.sub { ... }` as
/// a following `rule_set`. This helper reassembles the spec-valid `@layer` rule without consuming
/// any unrelated syntax after `;` or `{`.
pub fn parse_dotted_layer_at<'a>(
    src: &str,
    kids: &[Ast<'a>],
    index: usize,
) -> Option<DottedLayer<'a>> {
    let first = *kids.get(index)?;
    if first.kind() != "at_rule" {
        return None;
    }
    let head = src.get(first.start_byte()..first.end_byte())?;
    let after_kw = head.get(..6)?;
    if !after_kw.eq_ignore_ascii_case("@layer") {
        return None;
    }
    if !src
        .as_bytes()
        .get(first.start_byte() + 6)
        .is_some_and(|b| b.is_ascii_whitespace() || *b == b'/')
    {
        return None;
    }
    if children(first).iter().any(|c| c.kind() == "block") {
        return None;
    }
    let mut cursor = first.walk();
    let has_missing_semi = first
        .children(&mut cursor)
        .any(|c| c.is_missing() && c.kind() == ";");
    if !has_missing_semi {
        return None;
    }
    let mut pos = skip_ws_and_comments(src, first.start_byte() + 6);
    let mut names = Vec::new();
    let mut saw_dot = false;
    loop {
        let (name, next) = parse_layer_name_at(src, pos)?;
        if name.contains('.') {
            saw_dot = true;
        }
        names.push(name);
        pos = skip_ws_and_comments(src, next);
        match src.as_bytes().get(pos) {
            Some(b',') => {
                pos = skip_ws_and_comments(src, pos + 1);
            }
            Some(b';') if saw_dot => {
                let end = pos + 1;
                let mut end_idx = index;
                while let Some(next_node) = kids.get(end_idx + 1) {
                    if next_node.start_byte() < end {
                        end_idx += 1;
                    } else {
                        break;
                    }
                }
                if kids[end_idx].end_byte() == end {
                    return Some(DottedLayer::Statement {
                        names,
                        next_index: end_idx + 1,
                        range: (first.start_byte(), end),
                        trailing_rule: None,
                    });
                }
                if kids[end_idx].kind() == "rule_set"
                    && let Some(block) = children(kids[end_idx])
                        .into_iter()
                        .find(|c| c.kind() == "block")
                    && block.start_byte() > end
                {
                    return Some(DottedLayer::Statement {
                        names,
                        next_index: end_idx + 1,
                        range: (first.start_byte(), end),
                        trailing_rule: Some((kids[end_idx], end)),
                    });
                }
                return None;
            }
            Some(b'{') if saw_dot && names.len() == 1 => {
                let brace = pos;
                let mut j = index + 1;
                while let Some(candidate) = kids.get(j) {
                    if candidate.start_byte() > brace {
                        return None;
                    }
                    if candidate.kind() == "rule_set"
                        && let Some(block) = children(*candidate)
                            .into_iter()
                            .find(|c| c.kind() == "block" && c.start_byte() == brace)
                    {
                        return Some(DottedLayer::Block {
                            name: names.into_iter().next()?,
                            block,
                            next_index: j + 1,
                            header_range: (first.start_byte(), brace),
                        });
                    }
                    if candidate.end_byte() > brace {
                        return None;
                    }
                    j += 1;
                }
                return None;
            }
            _ => return None,
        }
    }
}

pub(super) fn collect_dotted_layer_ranges(src: &str, root: Ast<'_>) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if !node.has_error() {
            continue;
        }
        let kids = children(node);
        if matches!(node.kind(), "stylesheet" | "block") {
            let mut i = 0usize;
            while i < kids.len() {
                match parse_dotted_layer_at(src, &kids, i) {
                    Some(DottedLayer::Statement {
                        next_index,
                        range,
                        trailing_rule,
                        ..
                    }) => {
                        ranges.push(range);
                        if let Some((rule_node, _)) = trailing_rule
                            && let Some(block) = children(rule_node)
                                .into_iter()
                                .find(|c| c.kind() == "block")
                        {
                            pending.push(block);
                        }
                        i = next_index;
                    }
                    Some(DottedLayer::Block {
                        block,
                        next_index,
                        header_range,
                        ..
                    }) => {
                        ranges.push(header_range);
                        pending.push(block);
                        i = next_index;
                    }
                    None => {
                        pending.push(kids[i]);
                        i += 1;
                    }
                }
            }
        } else {
            pending.extend(kids);
        }
    }
    ranges
}
