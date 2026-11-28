// Inside the experimental checkout's TypeScript adapter. Reparse the changed file in
// both states and accept only an actual JSX text node or a quoted JSX title.
pub fn route_literal_span(old: &str, new: &str) -> Option<(usize, usize, String, String)> {
    let prefix = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    if prefix >= old.len() || prefix >= new.len() {
        return None;
    }
    let suffix = old.as_bytes()[prefix..]
        .iter()
        .rev()
        .zip(new.as_bytes()[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    fn token(source: &str, start: usize, end: usize) -> Option<(usize, usize, String, String)> {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_typescript::LANGUAGE_TSX.into())
            .ok()?;
        let tree = parser.parse(source, None)?;
        if tree.root_node().has_error() {
            return None;
        }
        let mut n = tree
            .root_node()
            .named_descendant_for_byte_range(start, end)?;
        loop {
            if n.kind() == "jsx_text" {
                let text = source.get(n.byte_range())?;
                return Some((
                    n.start_byte(),
                    n.end_byte(),
                    String::from("text"),
                    text.into(),
                ));
            }
            if n.kind() == "string" {
                let attr = n.parent()?;
                if attr.kind() != "jsx_attribute"
                    || source.get(attr.named_child(0)?.byte_range())? != "title"
                {
                    return None;
                }
                return Some((
                    n.start_byte() + 1,
                    n.end_byte() - 1,
                    String::from("title"),
                    source.get(n.start_byte() + 1..n.end_byte() - 1)?.into(),
                ));
            }
            n = n.parent()?;
        }
    }
    let a = token(old, prefix, old.len() - suffix)?;
    let b = token(new, prefix, new.len() - suffix)?;
    if a.0 != b.0
        || a.2 != b.2
        || a.3.is_empty()
        || b.3.is_empty()
        || a.3 == b.3
        || !a
            .3
            .chars()
            .chain(b.3.chars())
            .all(|c| c.is_alphanumeric() || " -.,:!?".contains(c))
    {
        return None;
    }
    Some((a.0, a.1, a.3, b.3))
}
