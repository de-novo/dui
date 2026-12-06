//! Static entry-document mount ancestry proof.
//!
//! The extractor never executes the document. It supports the direct React mount forms it can
//! prove lexically (`document.body`, `getElementById`, or an id-only `querySelector`) and the
//! static attributes parsed from the entry HTML. Anything more dynamic simply has no chain.

use crate::{fonts, syntax::File};
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

#[derive(Clone, Debug, Eq, PartialEq)]
enum MountTarget {
    Body,
    Id(String),
}

fn identifier_boundary(src: &str, at: usize, end: usize) -> bool {
    let before = at == 0
        || !src.as_bytes()[at - 1].is_ascii_alphanumeric() && src.as_bytes()[at - 1] != b'_';
    let after = end == src.len()
        || !src.as_bytes()[end].is_ascii_alphanumeric() && src.as_bytes()[end] != b'_';
    before && after
}

fn first_argument(src: &str, open: usize) -> Option<&str> {
    let bytes = src.as_bytes();
    let mut depth = 1usize;
    let mut quote = None::<u8>;
    let mut escaped = false;
    let mut pos = open + 1;
    while pos < bytes.len() {
        let byte = bytes[pos];
        if let Some(mark) = quote {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == mark {
                quote = None;
            }
            pos += 1;
            continue;
        }
        match byte {
            b'"' | b'\'' | b'`' => quote = Some(byte),
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(src[open + 1..pos].trim());
                }
            }
            b',' if depth == 1 => return Some(src[open + 1..pos].trim()),
            _ => {}
        }
        pos += 1;
    }
    None
}

fn quoted_string(text: &str) -> Option<String> {
    let text = text.trim();
    for mark in ['"', '\''] {
        if let Some(rest) = text.strip_prefix(mark)
            && let Some(value) = rest.strip_suffix(mark)
            && !value.is_empty()
        {
            return Some(value.to_owned());
        }
    }
    None
}

fn call_string_argument<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let start = text.find(name)? + name.len();
    let rest = text[start..].trim_start();
    let open = rest.find('(')?;
    first_argument(rest, open)
}

fn mount_argument_target(argument: &str) -> Option<MountTarget> {
    let mut compact = argument.trim().trim_end_matches('!').trim();
    if let Some(stripped) = compact.strip_prefix('(')
        && let Some(inner) = stripped.strip_suffix(')')
    {
        compact = inner.trim().trim_end_matches('!').trim();
    }
    if compact == "document.body" {
        return Some(MountTarget::Body);
    }
    if compact.starts_with("document.getElementById") {
        let raw = call_string_argument(compact, "document.getElementById")?;
        return quoted_string(raw).map(MountTarget::Id);
    }
    if compact.starts_with("document.querySelector") {
        let raw = call_string_argument(compact, "document.querySelector")?;
        let selector = quoted_string(raw)?;
        if let Some(id) = selector.strip_prefix('#')
            && !id.is_empty()
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b':'))
        {
            return Some(MountTarget::Id(id.to_owned()));
        }
    }
    None
}

fn mount_target(src: &str) -> Option<MountTarget> {
    for (at, _) in src.match_indices("createRoot") {
        let end = at + "createRoot".len();
        if !identifier_boundary(src, at, end) {
            continue;
        }
        let rest = src[end..].trim_start();
        if !rest.starts_with('(') {
            continue;
        }
        let open = src.len() - rest.len();
        if let Some(argument) = first_argument(src, open)
            && let Some(target) = mount_argument_target(argument)
        {
            return Some(target);
        }
    }
    None
}

fn html_attributes(tag: Ast<'_>, src: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut cursor = tag.walk();
    for attribute in tag
        .children(&mut cursor)
        .filter(|child| child.kind() == "attribute")
    {
        let mut attribute_cursor = attribute.walk();
        let children: Vec<_> = attribute.children(&mut attribute_cursor).collect();
        let Some(name_node) = children.first() else {
            continue;
        };
        let name = src[name_node.byte_range()].to_ascii_lowercase();
        let mut value = String::new();
        for child in children.iter().skip(1) {
            match child.kind() {
                "attribute_value" => {
                    value = src[child.byte_range()].to_owned();
                    break;
                }
                "quoted_attribute_value" => {
                    let mut value_cursor = child.walk();
                    value = child
                        .children(&mut value_cursor)
                        .find(|part| part.kind() == "attribute_value")
                        .map(|part| src[part.byte_range()].to_owned())
                        .unwrap_or_default();
                    break;
                }
                _ => {}
            }
        }
        out.insert(name, value);
    }
    out
}

struct ParsedElement {
    fact: m::DocumentElementFacts,
    parent: Option<usize>,
}

fn parse_html_elements(path: &str, src: &str) -> Vec<ParsedElement> {
    let mut parser = tree_sitter::Parser::new();
    if parser
        .set_language(&tree_sitter_html::LANGUAGE.into())
        .is_err()
    {
        return Vec::new();
    }
    let Some(tree) = parser.parse(src, None) else {
        return Vec::new();
    };
    if tree.root_node().has_error() {
        return Vec::new();
    }
    let mut out = Vec::new();
    fn visit(
        node: Ast<'_>,
        parent: Option<usize>,
        path: &str,
        src: &str,
        out: &mut Vec<ParsedElement>,
    ) {
        let mut current_parent = parent;
        if node.kind() == "element" {
            let mut cursor = node.walk();
            if let Some(tag) = node
                .children(&mut cursor)
                .find(|child| matches!(child.kind(), "start_tag" | "self_closing_tag"))
            {
                let mut tag_cursor = tag.walk();
                if let Some(name_node) = tag
                    .children(&mut tag_cursor)
                    .find(|child| child.kind() == "tag_name")
                {
                    let attributes = html_attributes(tag, src);
                    let classes = attributes
                        .get("class")
                        .map(|value| {
                            value
                                .split_ascii_whitespace()
                                .map(str::to_owned)
                                .collect::<BTreeSet<_>>()
                                .into_iter()
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    let index = out.len();
                    out.push(ParsedElement {
                        fact: m::DocumentElementFacts {
                            tag: src[name_node.byte_range()].to_ascii_lowercase(),
                            closed: true,
                            classes,
                            attributes,
                            location: fonts::html_location(
                                path,
                                src,
                                node.start_byte(),
                                node.end_byte(),
                            ),
                        },
                        parent,
                    });
                    current_parent = Some(index);
                }
            }
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            visit(child, current_parent, path, src, out);
        }
    }
    visit(tree.root_node(), None, path, src, &mut out);
    out
}

fn chain_to(elements: &[ParsedElement], target: Option<usize>) -> Vec<m::DocumentElementFacts> {
    let Some(target) = target else {
        return Vec::new();
    };
    let mut chain = Vec::new();
    let mut at = Some(target);
    while let Some(index) = at {
        chain.push(index);
        at = elements[index].parent;
    }
    chain.reverse();
    let facts: Vec<_> = chain
        .into_iter()
        .map(|index| elements[index].fact.clone())
        .collect();
    // The proof is only meaningful when it includes the two document elements in order.
    if facts.first().is_some_and(|fact| fact.tag == "html")
        && facts.get(1).is_some_and(|fact| fact.tag == "body")
    {
        facts
    } else {
        Vec::new()
    }
}

/// Prove the static mount ancestor chain for one TSX entry and its entry HTML document.
pub(crate) fn mount_ancestors(
    html_path: &str,
    html_src: &str,
    entry: &File,
) -> Vec<m::DocumentElementFacts> {
    let Some(target) = mount_target(&entry.src) else {
        return Vec::new();
    };
    let elements = parse_html_elements(html_path, html_src);
    let target_index = match target {
        MountTarget::Body => elements
            .iter()
            .position(|element| element.fact.tag == "body"),
        MountTarget::Id(id) => elements.iter().position(|element| {
            element
                .fact
                .attributes
                .get("id")
                .is_some_and(|value| value == &id)
        }),
    };
    chain_to(&elements, target_index)
}

#[cfg(test)]
mod tests {
    use super::{MountTarget, mount_ancestors, mount_argument_target};

    #[test]
    fn direct_mount_arguments_are_recognized() {
        assert_eq!(
            mount_argument_target("document.body"),
            Some(MountTarget::Body)
        );
        assert_eq!(
            mount_argument_target("document.getElementById(\"root\")!"),
            Some(MountTarget::Id("root".into()))
        );
        assert_eq!(
            mount_argument_target("document.querySelector('#root')"),
            Some(MountTarget::Id("root".into()))
        );
        assert_eq!(
            mount_argument_target("document.querySelector('.root')"),
            None
        );
    }

    #[test]
    fn entry_html_mount_chain_preserves_static_classes_and_attributes() {
        let entry = crate::syntax::parse_file(
            "src/main.tsx",
            "import { createRoot } from 'react-dom/client'; createRoot(document.getElementById('root')!).render(null);".into(),
            &mut tree_sitter::Parser::new(),
        )
        .expect("tsx parse");
        let chain = mount_ancestors(
            "index.html",
            "<html lang=\"en\" class=\"boot\"><body data-layout=\"app\"><div id=\"root\" class=\"mount\"></div></body></html>",
            &entry,
        );
        assert_eq!(chain.len(), 3);
        assert_eq!(chain[0].tag, "html");
        assert_eq!(chain[0].classes, vec!["boot"]);
        assert_eq!(
            chain[0].attributes.get("lang").map(String::as_str),
            Some("en")
        );
        assert_eq!(chain[1].tag, "body");
        assert_eq!(
            chain[1].attributes.get("data-layout").map(String::as_str),
            Some("app")
        );
        assert_eq!(chain[2].tag, "div");
        assert_eq!(chain[2].classes, vec!["mount"]);
        assert_eq!(
            chain[2].attributes.get("id").map(String::as_str),
            Some("root")
        );
    }
}
