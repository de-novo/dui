//! Prove the whole JSX child, independently of any folded model expressions.
use std::ops::Range;
use tree_sitter::Parser;

pub fn jsx_text_range(
    source: &str,
    before: &str,
    target: Option<Range<usize>>,
) -> Result<Range<usize>, String> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_typescript::LANGUAGE_TSX.into())
        .map_err(|e| e.to_string())?;
    let tree = parser.parse(source, None).ok_or("cannot parse TSX")?;
    if tree.root_node().has_error() {
        return Err("invalid TSX".into());
    }
    let mut found = None;
    let mut cursor = tree.walk();
    loop {
        let node = cursor.node();
        if node.kind() == "jsx_text"
            && target
                .as_ref()
                .is_none_or(|range| *range == node.byte_range())
            && &source[node.byte_range()] == before
        {
            if found.is_some() {
                return Err("ambiguous JSX text".into());
            }
            // Opening tag, one text node, closing tag. Exclude mixed content and entities.
            if !node
                .parent()
                .is_some_and(|p| p.kind() == "jsx_element" && p.named_child_count() == 3)
            {
                return Err("expected a single JSX text child".into());
            }
            found = Some(node.byte_range());
        }
        if !cursor.goto_first_child() {
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    return found.ok_or_else(|| "no matching JSX text".into());
                }
            }
        }
    }
}
