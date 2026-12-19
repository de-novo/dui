//! Syntax-level standard storage and cookie read facts. This module inspects the parsed
//! tree only; it never executes project code or scans raw text with patterns.

use dui_core::source_model::{Location, Origin, SessionRead, SessionReadMechanism, TypeRef};
use std::collections::BTreeSet;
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

/// Names a file binds itself (declarations, parameters, imports). A global API name that the
/// file rebinds is not the platform global, so the syntax fallback never reports it.
fn collect_bound_names(file: &File, node: Ast<'_>, out: &mut BTreeSet<String>) {
    fn pattern(file: &File, node: Ast<'_>, out: &mut BTreeSet<String>) {
        match node.kind() {
            "identifier" | "shorthand_property_identifier_pattern" => {
                out.insert(text(file, node).to_owned());
            }
            "assignment_pattern" | "object_assignment_pattern" => {
                if let Some(left) = field(node, "left") {
                    pattern(file, left, out);
                }
            }
            "pair_pattern" => {
                if let Some(value) = field(node, "value") {
                    pattern(file, value, out);
                }
            }
            "object_pattern" | "array_pattern" | "rest_pattern" => {
                for child in node.named_children(&mut node.walk()) {
                    pattern(file, child, out);
                }
            }
            _ => {}
        }
    }
    let binding = match node.kind() {
        "variable_declarator" => field(node, "name"),
        "required_parameter" | "optional_parameter" => field(node, "pattern"),
        "arrow_function" => field(node, "parameter"),
        "catch_clause" => field(node, "parameter"),
        "function_declaration"
        | "generator_function_declaration"
        | "class_declaration"
        | "abstract_class_declaration" => field(node, "name"),
        "import_specifier" => field(node, "alias").or_else(|| field(node, "name")),
        _ => None,
    };
    if let Some(binding) = binding {
        pattern(file, binding, out);
    }
    if matches!(node.kind(), "import_clause" | "namespace_import") {
        for child in node.named_children(&mut node.walk()) {
            if child.kind() == "identifier" {
                out.insert(text(file, child).to_owned());
            }
        }
    }
    for child in children(node) {
        collect_bound_names(file, child, out);
    }
}

/// An identifier that names a platform global only when the file does not bind it.
fn global_identifier<'a>(
    file: &'a File,
    node: Ast<'_>,
    bound: &BTreeSet<String>,
) -> Option<&'a str> {
    if node.kind() != "identifier" {
        return None;
    }
    let name = text(file, node);
    (!bound.contains(name)).then_some(name)
}

fn global_storage_object(
    file: &File,
    node: Ast<'_>,
    bound: &BTreeSet<String>,
) -> Option<SessionReadMechanism> {
    if node.kind() == "identifier" {
        return match global_identifier(file, node, bound)? {
            "localStorage" => Some(SessionReadMechanism::LocalStorage),
            "sessionStorage" => Some(SessionReadMechanism::SessionStorage),
            "cookieStore" => Some(SessionReadMechanism::CookieStore),
            _ => None,
        };
    }
    let (object, property) = member_parts(file, node)?;
    if global_identifier(file, object, bound) == Some("window") {
        return match property.as_str() {
            "localStorage" => Some(SessionReadMechanism::LocalStorage),
            "sessionStorage" => Some(SessionReadMechanism::SessionStorage),
            "cookieStore" => Some(SessionReadMechanism::CookieStore),
            _ => None,
        };
    }
    None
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
    let mut bound = BTreeSet::new();
    collect_bound_names(file, file.tree.root_node(), &mut bound);
    let mut out = Vec::new();
    fn walk(file: &File, node: Ast<'_>, bound: &BTreeSet<String>, out: &mut Vec<SessionRead>) {
        if node.kind() == "call_expression"
            && let Some(function) = field(node, "function")
            && let Some((receiver, method)) = member_parts(file, function)
            && let Some(mechanism) = global_storage_object(file, receiver, bound)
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
                    consumer_shape_proof: None,
                    origin: Origin::Syntax,
                    location: location(file, node),
                    unresolved,
                });
            }
        }
        if node.kind() == "member_expression"
            && let Some((object, property)) = member_parts(file, node)
            && global_identifier(file, object, bound) == Some("document")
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
                    consumer_shape_proof: None,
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
            walk(file, child, bound, out);
        }
    }
    walk(file, file.tree.root_node(), &bound, &mut out);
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

    #[test]
    fn syntax_skips_names_the_file_binds_itself() {
        let source = r#"
            import { localStorage as imported } from "./store";
            import * as sessionStorage from "./session";
            const window = { localStorage: imported };
            function read(document: { cookie: string }, cookieStore: Map<string, string>) {
                return [document.cookie, cookieStore.get("token")];
            }
            const { localStorage } = createStores();
            sessionStorage.getItem("namespace-import");
            window.localStorage.getItem("local-window");
            localStorage.getItem("destructured");
        "#;
        let mut parser = tree_sitter::Parser::new();
        let file = parse_file("src/bound.ts", source.into(), &mut parser).expect("parse");
        assert!(
            extract(&file).is_empty(),
            "locally bound names are not platform globals: {:?}",
            extract(&file)
        );

        let unbound = r#"
            function read(store: Storage) {
                return [localStorage.getItem("global"), store.getItem("param")];
            }
        "#;
        let file = parse_file("src/unbound.ts", unbound.into(), &mut parser).expect("parse");
        let keys = extract(&file)
            .into_iter()
            .filter_map(|read| read.key)
            .collect::<Vec<_>>();
        assert_eq!(keys, ["global"]);
    }
}
