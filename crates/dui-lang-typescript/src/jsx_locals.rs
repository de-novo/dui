//! Function-local immutable JSX and fragment constants.
//!
//! A `const` initializer that is a JSX element, a fragment, or a chain of such
//! consts is source structure. A use in a JSX expression or a conditional render
//! arm lowers that initializer through the ordinary element path, so outlets,
//! locations, and per-use node ids stay the same as inline JSX. Functions are
//! not called. A mutable binding, a use before the declaration, a shadow, a
//! cycle, or an assignment stays unresolved.

use super::syntax::{File, children, field, unwrap_expr};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

const MAX_DEPTH: usize = 8;

/// JSX value visible at `reference`, when `reference` is an identifier.
pub(crate) fn proven_jsx_at_use<'a>(file: &File, reference: Ast<'a>) -> Option<Ast<'a>> {
    let reference = unwrap_expr(reference);
    if reference.kind() != "identifier" {
        return None;
    }
    let declarator = visible_const(file, reference, file.text(reference))?;
    let function = enclosing_function(declarator)?;
    let name = file.text(field(declarator, "name")?);
    if !proof_holds(file, function, declarator, name) {
        return None;
    }
    let mut stack = vec![declarator.id()];
    resolve_jsx(file, field(declarator, "value")?, &mut stack, 0)
}

/// The declarator is a proven JSX const, so it is not an external slot.
pub(crate) fn declaration_is_proven_jsx(file: &File, declarator: Ast<'_>) -> bool {
    let Some(name_node) = field(declarator, "name").filter(|name| name.kind() == "identifier")
    else {
        return false;
    };
    if !is_const_declarator(declarator) {
        return false;
    }
    let Some(function) = enclosing_function(declarator) else {
        return false;
    };
    let name = file.text(name_node);
    proof_holds(file, function, declarator, name)
        && field(declarator, "value").is_some_and(|value| {
            let mut stack = vec![declarator.id()];
            resolve_jsx(file, value, &mut stack, 0).is_some()
        })
}

fn proof_holds(file: &File, function: Ast<'_>, declarator: Ast<'_>, name: &str) -> bool {
    !function_has_var(file, function, name)
        && !name_is_ambiguous(file, function, name)
        && !name_is_cyclic(file, function, name)
        && immutable(file, function, declarator, name)
}

fn resolve_jsx<'a>(
    file: &File,
    node: Ast<'a>,
    stack: &mut Vec<usize>,
    depth: usize,
) -> Option<Ast<'a>> {
    if depth >= MAX_DEPTH || stack.len() > MAX_DEPTH {
        return None;
    }
    let node = unwrap_expr(node);
    if is_jsx(node) {
        return Some(node);
    }
    if node.kind() != "identifier" {
        return None;
    }
    let declarator = visible_const(file, node, file.text(node))?;
    if stack.contains(&declarator.id()) || !is_const_declarator(declarator) {
        return None;
    }
    let function = enclosing_function(declarator)?;
    let name = file.text(field(declarator, "name")?);
    if !proof_holds(file, function, declarator, name) {
        return None;
    }
    stack.push(declarator.id());
    let resolved =
        field(declarator, "value").and_then(|value| resolve_jsx(file, value, stack, depth + 1));
    stack.pop();
    resolved
}

fn is_jsx(node: Ast<'_>) -> bool {
    matches!(node.kind(), "jsx_element" | "jsx_self_closing_element")
}

fn is_function_kind(kind: &str) -> bool {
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

fn enclosing_function(node: Ast<'_>) -> Option<Ast<'_>> {
    let mut cursor = node;
    while let Some(parent) = cursor.parent() {
        if is_function_kind(parent.kind()) {
            return Some(parent);
        }
        cursor = parent;
    }
    None
}

enum Hit<'a> {
    Found(Ast<'a>),
    Stop,
    Miss,
}

fn visible_const<'a>(file: &File, reference: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    let mut blocks = Vec::new();
    let mut cursor = reference;
    let function = loop {
        let parent = cursor.parent()?;
        match parent.kind() {
            "statement_block" => blocks.push(parent),
            "for_in_statement" if for_in_binds(file, parent, name) => return None,
            "catch_clause" if catch_binds(file, parent, name) => return None,
            kind if is_function_kind(kind) => {
                if function_param_binds(file, parent, name) {
                    return None;
                }
                break parent;
            }
            _ => {}
        }
        cursor = parent;
    };
    if function_has_var(file, function, name) {
        return None;
    }
    for block in blocks {
        match binding_in_block(file, block, reference, name) {
            Hit::Found(declarator) => return Some(declarator),
            Hit::Stop => return None,
            Hit::Miss => {}
        }
    }
    None
}

fn binding_in_block<'a>(file: &File, block: Ast<'a>, reference: Ast<'_>, name: &str) -> Hit<'a> {
    let mut found = None;
    for statement in children(block) {
        if statement.start_byte() >= reference.start_byte() {
            break;
        }
        let inside = reference.start_byte() >= statement.start_byte()
            && reference.end_byte() <= statement.end_byte();
        if inside {
            if statement_introduces(file, statement, name)
                || const_declarator(file, statement, name).is_some()
            {
                return Hit::Stop;
            }
            continue;
        }
        if let Some(declarator) = const_declarator(file, statement, name) {
            if found.is_some() {
                return Hit::Stop;
            }
            found = Some(declarator);
        } else if statement_introduces(file, statement, name) {
            return Hit::Stop;
        }
    }
    found.map(Hit::Found).unwrap_or(Hit::Miss)
}

fn is_const_declarator(declarator: Ast<'_>) -> bool {
    declarator
        .parent()
        .is_some_and(|parent| parent.kind() == "lexical_declaration" && const_token(parent))
}

fn const_token(declaration: Ast<'_>) -> bool {
    declaration
        .child(0)
        .is_some_and(|token| token.kind() == "const")
}

fn const_declarator<'a>(file: &File, statement: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    if statement.kind() != "lexical_declaration" || !const_token(statement) {
        return None;
    }
    let mut found = None;
    for declarator in children(statement) {
        if declarator.kind() == "variable_declarator"
            && field(declarator, "name")
                .is_some_and(|node| node.kind() == "identifier" && file.text(node) == name)
        {
            if found.is_some() {
                return None;
            }
            found = Some(declarator);
        }
    }
    found
}

fn statement_introduces(file: &File, statement: Ast<'_>, name: &str) -> bool {
    match statement.kind() {
        "lexical_declaration" if !const_token(statement) => declares_name(file, statement, name),
        "variable_declaration" | "function_declaration" | "class_declaration" => {
            declares_name(file, statement, name) || file.name(statement, "name") == Some(name)
        }
        _ => false,
    }
}

fn declares_name(file: &File, statement: Ast<'_>, name: &str) -> bool {
    children(statement).iter().any(|declarator| {
        field(*declarator, "name").is_some_and(|node| pattern_mentions(file, node, name))
            || pattern_mentions(file, *declarator, name)
    })
}

fn pattern_mentions(file: &File, node: Ast<'_>, name: &str) -> bool {
    match node.kind() {
        "identifier" | "shorthand_property_identifier_pattern" => file.text(node) == name,
        "member_expression" | "subscript_expression" | "property_identifier" => false,
        "required_parameter" | "optional_parameter" => {
            field(node, "pattern").is_some_and(|pattern| pattern_mentions(file, pattern, name))
        }
        "object_pattern"
        | "array_pattern"
        | "pair_pattern"
        | "object_assignment_pattern"
        | "rest_pattern"
        | "assignment_pattern"
        | "parenthesized_expression"
        | "spread_element" => children(node)
            .iter()
            .any(|child| pattern_mentions(file, *child, name)),
        _ => false,
    }
}

fn function_param_binds(file: &File, function: Ast<'_>, name: &str) -> bool {
    if let Some(parameter) = field(function, "parameter")
        && pattern_mentions(file, parameter, name)
    {
        return true;
    }
    field(function, "parameters").is_some_and(|parameters| {
        children(parameters)
            .iter()
            .any(|parameter| pattern_mentions(file, *parameter, name))
    })
}

fn for_in_binds(file: &File, statement: Ast<'_>, name: &str) -> bool {
    statement.child_by_field_name("kind").is_some()
        && field(statement, "left").is_some_and(|left| pattern_mentions(file, left, name))
}

fn catch_binds(file: &File, clause: Ast<'_>, name: &str) -> bool {
    field(clause, "parameter").is_some_and(|parameter| pattern_mentions(file, parameter, name))
}

fn function_has_var(file: &File, function: Ast<'_>, name: &str) -> bool {
    field(function, "body").is_some_and(|body| var_in(file, body, name))
}

fn var_in(file: &File, node: Ast<'_>, name: &str) -> bool {
    if is_function_kind(node.kind()) {
        return false;
    }
    if node.kind() == "variable_declaration" && declares_name(file, node, name) {
        return true;
    }
    children(node)
        .iter()
        .any(|child| var_in(file, *child, name))
}

fn consts_in_function<'a>(file: &File, function: Ast<'a>) -> BTreeMap<String, Vec<Ast<'a>>> {
    let mut out = BTreeMap::new();
    if let Some(body) = field(function, "body") {
        collect_consts(file, body, &mut out);
    }
    out
}

fn collect_consts<'a>(file: &File, node: Ast<'a>, out: &mut BTreeMap<String, Vec<Ast<'a>>>) {
    if is_function_kind(node.kind()) {
        return;
    }
    if node.kind() == "lexical_declaration" && const_token(node) {
        for declarator in children(node) {
            if declarator.kind() == "variable_declarator"
                && let Some(name) =
                    field(declarator, "name").filter(|name| name.kind() == "identifier")
            {
                out.entry(file.text(name).to_owned())
                    .or_default()
                    .push(declarator);
            }
        }
    }
    for child in children(node) {
        collect_consts(file, child, out);
    }
}

fn name_is_ambiguous(file: &File, function: Ast<'_>, name: &str) -> bool {
    consts_in_function(file, function)
        .get(name)
        .is_some_and(|declarators| declarators.len() > 1)
}

fn name_is_cyclic(file: &File, function: Ast<'_>, start: &str) -> bool {
    let consts = consts_in_function(file, function);
    if consts
        .get(start)
        .is_none_or(|declarators| declarators.len() != 1)
    {
        return false;
    }
    let mut visiting = BTreeSet::new();
    let mut visited = BTreeSet::new();
    fn walk(
        file: &File,
        consts: &BTreeMap<String, Vec<Ast<'_>>>,
        name: &str,
        visiting: &mut BTreeSet<String>,
        visited: &mut BTreeSet<String>,
    ) -> bool {
        if visited.contains(name) {
            return false;
        }
        if !visiting.insert(name.to_owned()) {
            return true;
        }
        let Some(declarator) = consts.get(name).and_then(|items| items.first()).copied() else {
            visiting.remove(name);
            visited.insert(name.to_owned());
            return false;
        };
        if let Some(value) = field(declarator, "value") {
            for next in referenced_consts(file, value, consts) {
                if walk(file, consts, &next, visiting, visited) {
                    return true;
                }
            }
        }
        visiting.remove(name);
        visited.insert(name.to_owned());
        false
    }
    walk(file, &consts, start, &mut visiting, &mut visited)
}

fn referenced_consts(
    file: &File,
    node: Ast<'_>,
    consts: &BTreeMap<String, Vec<Ast<'_>>>,
) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    referenced_consts_into(file, node, consts, &mut out, 0);
    out
}

fn referenced_consts_into(
    file: &File,
    node: Ast<'_>,
    consts: &BTreeMap<String, Vec<Ast<'_>>>,
    out: &mut BTreeSet<String>,
    depth: usize,
) {
    if depth > 64 || is_function_kind(node.kind()) {
        return;
    }
    let node = unwrap_expr(node);
    if node.kind() == "identifier" {
        let name = file.text(node);
        if consts.contains_key(name) {
            out.insert(name.to_owned());
        }
        return;
    }
    for child in children(node) {
        referenced_consts_into(file, child, consts, out, depth + 1);
    }
}

fn immutable(file: &File, function: Ast<'_>, declarator: Ast<'_>, name: &str) -> bool {
    !subtree_assigns(file, function, function.id(), declarator.id(), name)
}

fn subtree_assigns(
    file: &File,
    node: Ast<'_>,
    owner_id: usize,
    declarator_id: usize,
    name: &str,
) -> bool {
    if node.id() != owner_id && is_function_kind(node.kind()) && function_declares(file, node, name)
    {
        return false;
    }
    if node.kind() == "for_in_statement" && for_in_binds(file, node, name) {
        return false;
    }
    if node.kind() == "statement_block" {
        let mut rebound = false;
        for child in children(node) {
            if rebound {
                continue;
            }
            if contains_node(child, declarator_id) {
                if subtree_assigns(file, child, owner_id, declarator_id, name) {
                    return true;
                }
                continue;
            }
            if statement_introduces(file, child, name) {
                rebound = true;
                continue;
            }
            if subtree_assigns(file, child, owner_id, declarator_id, name) {
                return true;
            }
        }
        return false;
    }
    if assigns_name(file, node, name) {
        return true;
    }
    children(node)
        .iter()
        .any(|child| subtree_assigns(file, *child, owner_id, declarator_id, name))
}

fn contains_node(node: Ast<'_>, id: usize) -> bool {
    node.id() == id || children(node).iter().any(|child| contains_node(*child, id))
}

fn function_declares(file: &File, function: Ast<'_>, name: &str) -> bool {
    function_param_binds(file, function, name)
        || field(function, "body").is_some_and(|body| block_declares(file, body, name))
}

fn block_declares(file: &File, node: Ast<'_>, name: &str) -> bool {
    if is_function_kind(node.kind()) {
        return false;
    }
    if matches!(
        node.kind(),
        "lexical_declaration"
            | "variable_declaration"
            | "function_declaration"
            | "class_declaration"
    ) && (statement_introduces(file, node, name) || const_declarator(file, node, name).is_some())
    {
        return true;
    }
    children(node)
        .iter()
        .any(|child| block_declares(file, *child, name))
}

fn assigns_name(file: &File, node: Ast<'_>, name: &str) -> bool {
    match node.kind() {
        "assignment_expression" => {
            field(node, "left").is_some_and(|left| pattern_mentions(file, left, name))
        }
        "update_expression" => {
            field(node, "argument").is_some_and(|argument| pattern_mentions(file, argument, name))
        }
        "for_in_statement" => {
            node.child_by_field_name("kind").is_none()
                && field(node, "left").is_some_and(|left| pattern_mentions(file, left, name))
        }
        _ => false,
    }
}
