//! Syntax-level standard storage and cookie read facts. This module inspects the parsed
//! tree only; it never executes project code or scans raw text with patterns.

use dui_core::source_model::{Location, Origin, SessionRead, SessionReadMechanism, TypeRef};
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

use crate::syntax::{File, children, field};

fn text<'a>(file: &'a File, node: Ast<'_>) -> &'a str {
    file.text(node)
}

fn string_literal(file: &File, node: Ast<'_>) -> Option<String> {
    if node.kind() != "string" {
        return None;
    }
    let raw = text(file, node);
    if raw.len() >= 2 {
        let inner = &raw[1..raw.len() - 1];
        if !inner.contains('\\') {
            return Some(inner.to_owned());
        }
    }
    None
}

fn member_parts<'a>(file: &File, node: Ast<'a>) -> Option<(Ast<'a>, String)> {
    if node.kind() != "member_expression" {
        return None;
    }
    let object = field(node, "object")?;
    let property = field(node, "property")?;
    Some((object, text(file, property).to_owned()))
}

fn global_storage_object(file: &File, node: Ast<'_>) -> Option<SessionReadMechanism> {
    if node.kind() == "identifier" {
        return match text(file, node) {
            "localStorage" => Some(SessionReadMechanism::LocalStorage),
            "sessionStorage" => Some(SessionReadMechanism::SessionStorage),
            "cookieStore" => Some(SessionReadMechanism::CookieStore),
            _ => None,
        };
    }
    let (object, property) = member_parts(file, node)?;
    if object.kind() == "identifier" && text(file, object) == "window" {
        return match property.as_str() {
            "localStorage" => Some(SessionReadMechanism::LocalStorage),
            "sessionStorage" => Some(SessionReadMechanism::SessionStorage),
            "cookieStore" => Some(SessionReadMechanism::CookieStore),
            _ => None,
        };
    }
    None
}

fn collect_constant_strings(file: &File, node: Ast<'_>, out: &mut BTreeMap<String, String>) {
    if node.kind() == "variable_declarator"
        && let (Some(name), Some(value)) = (field(node, "name"), field(node, "value"))
        && name.kind() == "identifier"
        && node.parent().is_some_and(|parent| {
            parent.kind() == "lexical_declaration"
                && children(parent)
                    .first()
                    .is_some_and(|kind| kind.kind() == "const")
        })
        && let Some(value) = string_literal(file, value)
    {
        out.insert(text(file, name).to_owned(), value);
    }
    for child in children(node) {
        collect_constant_strings(file, child, out);
    }
}

fn location(file: &File, node: Ast<'_>) -> Location {
    let start = node.start_position();
    Location {
        file: file.path.clone(),
        line: start.row as u32 + 1,
        column: start.column as u32 + 1,
        start: node.start_byte() as u32,
        end: node.end_byte() as u32,
    }
}

fn read_id(file: &File, node: Ast<'_>, suffix: usize) -> String {
    format!("{}#session-read.{}", file.path, node.start_byte() + suffix)
}

/// Extract syntax facts for standard storage APIs. Dynamic keys remain explicit unresolved
/// facts. Compiler inspection may replace these with checked facts for the same ranges.
pub(crate) fn extract(file: &File) -> Vec<SessionRead> {
    let mut constants = BTreeMap::new();
    collect_constant_strings(file, file.tree.root_node(), &mut constants);
    let mut out = Vec::new();
    fn walk(
        file: &File,
        node: Ast<'_>,
        constants: &BTreeMap<String, String>,
        out: &mut Vec<SessionRead>,
    ) {
        if node.kind() == "call_expression"
            && let Some(function) = field(node, "function")
            && let Some((receiver, method)) = member_parts(file, function)
            && let Some(mechanism) = global_storage_object(file, receiver)
        {
            let valid_method = match mechanism {
                SessionReadMechanism::LocalStorage | SessionReadMechanism::SessionStorage => {
                    method == "getItem"
                }
                SessionReadMechanism::CookieStore => method == "get" || method == "getAll",
                SessionReadMechanism::DocumentCookie => false,
            };
            if valid_method {
                let argument = field(node, "arguments").and_then(|arguments| {
                    arguments
                        .named_children(&mut arguments.walk())
                        .find(|child| child.kind() != "comment")
                });
                let (key, unresolved) = argument
                    .and_then(|argument| string_literal(file, argument).or(None))
                    .map(|key| (Some(key), None))
                    .unwrap_or((
                        None,
                        Some("storage key is dynamic or not a string literal".into()),
                    ));
                out.push(SessionRead {
                    id: read_id(file, node, 0),
                    mechanism,
                    key,
                    consumer_type: TypeRef::Unknown { text: None },
                    consumer_shape: None,
                    origin: Origin::Syntax,
                    location: location(file, node),
                    unresolved,
                });
            }
        }
        if node.kind() == "member_expression"
            && let Some((object, property)) = member_parts(file, node)
            && object.kind() == "identifier"
            && text(file, object) == "document"
            && property == "cookie"
        {
            let is_write = node.parent().is_some_and(|parent| {
                parent.kind() == "assignment_expression"
                    && field(parent, "left").is_some_and(|left| left == node)
            });
            if !is_write {
                out.push(SessionRead {
                    id: read_id(file, node, 0),
                    mechanism: SessionReadMechanism::DocumentCookie,
                    key: None,
                    consumer_type: TypeRef::String,
                    consumer_shape: None,
                    origin: Origin::Syntax,
                    location: location(file, node),
                    unresolved: Some(
                        "document.cookie exposes an aggregate string; no key is statically proven"
                            .into(),
                    ),
                });
            }
        }
        for child in children(node) {
            walk(file, child, constants, out);
        }
    }
    walk(file, file.tree.root_node(), &constants, &mut out);
    out.sort_by(|left, right| left.id.cmp(&right.id));
    out.dedup_by(|right, left| left.id == right.id && left.mechanism == right.mechanism);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::parse_file;

    #[test]
    fn syntax_extracts_literal_constant_and_dynamic_reads_without_text_patterns() {
        let source = r#"
            localStorage.getItem("session");
            sessionStorage.getItem("mode");
            localStorage.getItem(dynamicKey);
            document.cookie;
        "#;
        let mut parser = tree_sitter::Parser::new();
        let file = parse_file("src/reads.ts", source.into(), &mut parser).expect("parse");
        let reads = extract(&file);
        let resolved = reads
            .iter()
            .filter_map(|read| read.key.as_deref())
            .collect::<Vec<_>>();
        assert!(resolved.contains(&"session"));
        assert!(resolved.contains(&"mode"));
        assert!(
            reads
                .iter()
                .any(|read| read.key.is_none() && read.unresolved.is_some())
        );
        assert!(
            reads
                .iter()
                .any(|read| read.mechanism == SessionReadMechanism::DocumentCookie)
        );
    }
}
