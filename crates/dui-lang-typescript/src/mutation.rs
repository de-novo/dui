//! Owns which locals of a component are written after their declaration.

use super::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use tree_sitter::Node as Ast;

fn is_function_ast_kind(kind: &str) -> bool {
    matches!(
        kind,
        "arrow_function"
            | "function_expression"
            | "function_declaration"
            | "generator_function"
            | "generator_function_declaration"
            | "method_definition"
    )
}

fn collect_ast_pattern_names(file: &File, node: Ast<'_>, out: &mut BTreeSet<String>) {
    match node.kind() {
        "identifier" | "shorthand_property_identifier_pattern" => {
            out.insert(file.text(node).to_owned());
        }
        "member_expression" | "subscript_expression" | "property_identifier" => {}
        "required_parameter" | "optional_parameter" => {
            if let Some(pattern) = field(node, "pattern") {
                collect_ast_pattern_names(file, pattern, out);
            }
        }
        "object_pattern"
        | "array_pattern"
        | "pair_pattern"
        | "object_assignment_pattern"
        | "rest_pattern"
        | "assignment_pattern"
        | "parenthesized_expression"
        | "spread_element" => {
            for child in children(node) {
                collect_ast_pattern_names(file, child, out);
            }
        }
        _ => {}
    }
}

fn collect_function_shadowed_names(file: &File, function: Ast<'_>, out: &mut BTreeSet<String>) {
    if let Some(parameter) = field(function, "parameter") {
        collect_ast_pattern_names(file, parameter, out);
    }
    if let Some(parameters) = field(function, "parameters") {
        for parameter in children(parameters) {
            collect_ast_pattern_names(file, parameter, out);
        }
    }
    if let Some(body) = field(function, "body")
        && body.kind() == "statement_block"
    {
        for statement in children(body) {
            match statement.kind() {
                "lexical_declaration" | "variable_declaration" => {
                    for declarator in children(statement) {
                        if let Some(name) = field(declarator, "name") {
                            collect_ast_pattern_names(file, name, out);
                        }
                    }
                }
                "function_declaration" | "class_declaration" => {
                    if let Some(name) = file.name(statement, "name") {
                        out.insert(name.to_owned());
                    }
                }
                _ => {}
            }
        }
    }
}

fn mutation_root_name<'a>(file: &'a File, mut node: Ast<'_>) -> Option<&'a str> {
    let mut depth = 0usize;
    while depth < 24 {
        depth += 1;
        node = unwrap_expr(node);
        match node.kind() {
            "identifier" => return Some(file.text(node)),
            "member_expression" | "subscript_expression" => {
                node = field(node, "object")?;
            }
            "non_null_expression" => {
                node = first(node)?;
            }
            "call_expression" => {
                let function = field(node, "function")?;
                if function.kind() == "member_expression"
                    && file.name(function, "property") == Some("get")
                {
                    node = field(function, "object")?;
                } else {
                    return None;
                }
            }
            _ => return None,
        }
    }
    None
}

fn is_effect_hook_call(file: &File, node: Ast<'_>) -> bool {
    if node.kind() != "call_expression" {
        return false;
    }
    let Some(function) = field(node, "function").map(unwrap_expr) else {
        return false;
    };
    let name = match function.kind() {
        "identifier" => Some(file.text(function)),
        "member_expression" => file.name(function, "property"),
        _ => None,
    };
    matches!(name, Some("useEffect" | "useLayoutEffect"))
}

fn is_jsx_event_handler(file: &File, node: Ast<'_>) -> bool {
    if node.kind() != "jsx_attribute" {
        return false;
    }
    let Some(name_node) = children(node).into_iter().next() else {
        return false;
    };
    let name = file.text(name_node);
    name.strip_prefix("on")
        .and_then(|rest| rest.chars().next())
        .is_some_and(|ch| ch.is_ascii_uppercase())
}

pub(crate) type MutationSites = BTreeMap<String, m::Location>;

fn collect_mutated_locals(
    file: &File,
    node: Ast<'_>,
    scope_id: usize,
    shadowed: &BTreeSet<String>,
    out: &mut MutationSites,
) {
    if node.id() != scope_id {
        if is_jsx_event_handler(file, node) || is_effect_hook_call(file, node) {
            return;
        }
        if is_function_ast_kind(node.kind()) {
            let mut inner = shadowed.clone();
            collect_function_shadowed_names(file, node, &mut inner);
            for child in children(node) {
                collect_mutated_locals(file, child, scope_id, &inner, out);
            }
            return;
        }
    }
    match node.kind() {
        "assignment_expression" | "augmented_assignment_expression" => {
            if let Some(left) = field(node, "left")
                && let Some(name) = mutation_root_name(file, left)
                && !shadowed.contains(name)
            {
                out.entry(name.to_owned()).or_insert_with(|| file.loc(node));
            }
        }
        "update_expression" => {
            if let Some(target) = field(node, "argument").or_else(|| first(node))
                && let Some(name) = mutation_root_name(file, target)
                && !shadowed.contains(name)
            {
                out.entry(name.to_owned()).or_insert_with(|| file.loc(node));
            }
        }
        "call_expression" => {
            if let Some(function) = field(node, "function").map(unwrap_expr)
                && function.kind() == "member_expression"
                && let Some(property) = file.name(function, "property")
            {
                if matches!(
                    property,
                    "push"
                        | "pop"
                        | "shift"
                        | "unshift"
                        | "splice"
                        | "sort"
                        | "reverse"
                        | "fill"
                        | "copyWithin"
                        | "set"
                        | "add"
                        | "delete"
                        | "clear"
                ) {
                    if let Some(object) = field(function, "object")
                        && let Some(name) = mutation_root_name(file, object)
                        && !shadowed.contains(name)
                    {
                        out.entry(name.to_owned()).or_insert_with(|| file.loc(node));
                    }
                } else if property == "assign"
                    && field(function, "object")
                        .map(unwrap_expr)
                        .is_some_and(|object| {
                            object.kind() == "identifier" && file.text(object) == "Object"
                        })
                    && let Some(first_arg) = field(node, "arguments").and_then(first)
                    && let Some(name) = mutation_root_name(file, first_arg)
                    && !shadowed.contains(name)
                {
                    out.entry(name.to_owned()).or_insert_with(|| file.loc(node));
                }
            }
        }
        _ => {}
    }
    for child in children(node) {
        collect_mutated_locals(file, child, scope_id, shadowed, out);
    }
}

// Each scope has its own shadowing boundary. Retain only owned evidence for
// the first write to each name, never tree-sitter nodes or a borrow across
// recursive binding reads. Empty maps are useful negative evidence too.
pub(crate) fn mutated_locals(file: &File, scope: Ast<'_>) -> Arc<MutationSites> {
    let mut scopes = file.mutation_cache.lock();
    Arc::clone(scopes.entry(scope.id()).or_insert_with(|| {
        let mut out = BTreeMap::new();
        collect_mutated_locals(file, scope, scope.id(), &BTreeSet::new(), &mut out);
        Arc::new(out)
    }))
}

pub(crate) fn local_is_mutated(file: &File, scope: Ast<'_>, name: &str) -> bool {
    mutated_locals(file, scope).contains_key(name)
}

pub(crate) fn declaration_is_immutable(file: &File, declarator: Ast<'_>, name: &str) -> bool {
    let Some(declaration) = declarator.parent() else {
        return false;
    };
    if declaration.kind() != "lexical_declaration"
        || !declaration
            .child(0)
            .is_some_and(|token| token.kind() == "const")
    {
        return false;
    }
    let mut cursor = declaration;
    let mut scope = file.tree.root_node();
    while let Some(parent) = cursor.parent() {
        if matches!(parent.kind(), "statement_block" | "program") {
            scope = parent;
            break;
        }
        cursor = parent;
    }
    !local_is_mutated(file, scope, name)
}
