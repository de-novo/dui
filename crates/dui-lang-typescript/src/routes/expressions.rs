//! Finds the expression a name or an object path stands for.

use crate::{
    symbols::Files,
    syntax::{File, children, field, first},
};
use tree_sitter::Node as Ast;

pub(super) const MAX_STATIC_DEPTH: usize = 24;

pub(super) fn unwrap_static(mut n: Ast<'_>) -> Ast<'_> {
    loop {
        let next = match n.kind() {
            "parenthesized_expression"
            | "jsx_expression"
            | "as_expression"
            | "satisfies_expression"
            | "non_null_expression"
            | "await_expression" => first(n),
            _ => None,
        };
        let Some(child) = next else {
            return n;
        };
        n = child;
    }
}

pub(super) fn descendants<'a>(root: Ast<'a>) -> Vec<Ast<'a>> {
    let mut out = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        out.push(node);
        let mut nested = children(node);
        nested.reverse();
        pending.extend(nested);
    }
    out
}

fn declaration_expression<'a>(file: &'a File, declaration: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    if file.name(declaration, "name") != Some(name) {
        return None;
    }
    match declaration.kind() {
        "variable_declarator" => field(declaration, "value"),
        "function_declaration" => Some(declaration),
        _ => None,
    }
}

fn statement_declarations(statement: Ast<'_>) -> Vec<Ast<'_>> {
    let declaration = if statement.kind() == "export_statement" {
        field(statement, "declaration")
    } else {
        Some(statement)
    };
    declaration
        .map(|declaration| {
            if matches!(
                declaration.kind(),
                "lexical_declaration" | "ambient_declaration"
            ) {
                children(declaration)
            } else {
                vec![declaration]
            }
        })
        .unwrap_or_default()
}

fn scoped_expression<'a>(file: &'a File, at: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    let mut scope = at.parent();
    while let Some(node) = scope {
        if matches!(node.kind(), "statement_block" | "program") {
            for statement in children(node) {
                for declaration in statement_declarations(statement) {
                    let temporal_dead_zone = declaration.kind() == "variable_declarator"
                        && declaration.start_byte() > at.start_byte();
                    if temporal_dead_zone {
                        continue;
                    }
                    if let Some(expression) = declaration_expression(file, declaration, name) {
                        return Some(expression);
                    }
                }
            }
        }
        scope = node.parent();
    }
    None
}

fn top_level_expression<'a>(file: &'a File, name: &str) -> Option<Ast<'a>> {
    file.declarations()
        .into_iter()
        .find_map(|declaration| declaration_expression(file, declaration, name))
}

pub(super) fn identifier_expression_located<'a>(
    files: &'a Files,
    file: &'a File,
    at: Ast<'a>,
    name: &str,
    depth: usize,
) -> Option<(&'a File, Ast<'a>)> {
    if depth > MAX_STATIC_DEPTH {
        return None;
    }
    if let Some(expression) = scoped_expression(file, at, name) {
        return Some((file, expression));
    }
    let (module, exported) = file.bindings.get(name)?;
    let target = files.get(module)?;
    let local = target.exported(exported)?;
    top_level_expression(target, local).map(|expression| (target.as_ref(), expression))
}

pub(super) fn object_value<'a>(file: &File, object: Ast<'a>, key: &str) -> Option<Ast<'a>> {
    children(object).into_iter().find_map(|child| {
        if child.kind() != "pair" {
            return None;
        }
        let name = field(child, "key").map(|key_node| {
            let text = file.text(key_node);
            text.strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .or_else(|| text.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
                .unwrap_or(text)
                .to_owned()
        })?;
        (name == key)
            .then_some(child)
            .and_then(|pair| field(pair, "value"))
    })
}

pub(super) fn member_parts(file: &File, node: Ast<'_>) -> Option<(String, Vec<String>)> {
    let mut object = node;
    let mut parts = Vec::new();
    while object.kind() == "member_expression" {
        if file.text(object).contains("?.") {
            return None;
        }
        parts.push(file.name(object, "property")?.to_owned());
        object = field(object, "object")?;
    }
    if object.kind() != "identifier" {
        return None;
    }
    parts.reverse();
    Some((file.text(object).to_owned(), parts))
}

pub(super) fn resolve_object_path<'a>(
    files: &'a Files,
    file: &'a File,
    at: Ast<'a>,
    base: &str,
    parts: &[String],
    depth: usize,
) -> Option<(&'a File, Ast<'a>)> {
    if depth > MAX_STATIC_DEPTH {
        return None;
    }
    let (mut owner, mut expression) =
        identifier_expression_located(files, file, at, base, depth + 1)?;
    for part in parts {
        let mut target = unwrap_static(expression);
        if target.kind() == "identifier" {
            let (next_owner, next_expression) =
                identifier_expression_located(files, owner, target, owner.text(target), depth + 1)?;
            owner = next_owner;
            target = unwrap_static(next_expression);
        }
        if target.kind() != "object" {
            return None;
        }
        expression = object_value(owner, target, part)?;
    }
    Some((owner, expression))
}

pub(super) fn pair_key(file: &File, pair: Ast<'_>) -> Option<String> {
    if pair.kind() != "pair" {
        return None;
    }
    let key_node = field(pair, "key")?;
    let text = file.text(key_node);
    Some(
        text.strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| text.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
            .unwrap_or(text)
            .to_owned(),
    )
}
