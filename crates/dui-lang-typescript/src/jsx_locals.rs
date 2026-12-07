//! Function-local immutable JSX and fragment constants.
//!
//! A `const` initializer that is a JSX element, a fragment, a conditional whose
//! arms are JSX, or a chain of such consts is source structure. A use in a JSX expression or a conditional render
//! arm lowers that initializer through the ordinary element path, so outlets,
//! locations, and per-use node ids stay the same as inline JSX. Functions are
//! not called. A mutable binding, a use before the declaration, a same-block
//! shadow (a later `let`, a const destructure, or another binding), a cycle, or
//! an assignment stays unresolved. Scalar and call initializers are rejected
//! before any walk of the enclosing function.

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
    // Block walk only. An ordinary identifier never scans the function body.
    let declarator = visible_const(file, reference, file.text(reference))?;
    proven_chain(file, declarator)
}

/// The declarator is a proven JSX const, so it is not an external slot.
pub(crate) fn declaration_is_proven_jsx(file: &File, declarator: Ast<'_>) -> bool {
    if field(declarator, "name").is_none_or(|name| name.kind() != "identifier")
        || !is_const_declarator(declarator)
    {
        return false;
    }
    let Some(value) = field(declarator, "value") else {
        return false;
    };
    let value = unwrap_expr(value);
    if !is_jsx(value) && !matches!(value.kind(), "identifier" | "ternary_expression") {
        return false;
    }
    proven_chain(file, declarator).is_some() || {
        let mut chain = Vec::new();
        conditional_chain(file, declarator, &mut chain).is_some()
            && validate_chain(file, &chain).is_some()
    }
}

/// One function index, built only after a bounded walk already reached JSX.
fn proven_chain<'a>(file: &File, declarator: Ast<'a>) -> Option<Ast<'a>> {
    let mut chain = Vec::new();
    let jsx = jsx_chain(file, declarator, &mut chain)?;
    validate_chain(file, &chain)?;
    Some(jsx)
}

/// Follow plain const aliases until JSX. No function index and no proof.
fn jsx_chain<'a>(file: &File, declarator: Ast<'a>, chain: &mut Vec<Ast<'a>>) -> Option<Ast<'a>> {
    if chain.len() >= MAX_DEPTH || chain.iter().any(|item| item.id() == declarator.id()) {
        return None;
    }
    if !is_const_declarator(declarator) {
        return None;
    }
    let name = field(declarator, "name")?;
    if name.kind() != "identifier" {
        return None;
    }
    let value = unwrap_expr(field(declarator, "value")?);
    let mark = chain.len();
    chain.push(declarator);
    if is_jsx(value) {
        return Some(value);
    }
    if value.kind() != "identifier" {
        chain.truncate(mark);
        return None;
    }
    match visible_const(file, value, file.text(value)) {
        Some(next) => jsx_chain(file, next, chain),
        None => {
            chain.truncate(mark);
            None
        }
    }
}

fn validate_chain<'a>(file: &File, chain: &[Ast<'a>]) -> Option<()> {
    let function = enclosing_function(*chain.first()?)?;
    let index = local_index(file, function);
    for item in chain {
        let owner = enclosing_function(*item)?;
        let item_name = file.text(field(*item, "name")?);
        let holds = if owner.id() == function.id() {
            proof_holds(file, &index, owner, *item, item_name)
        } else {
            let nested = local_index(file, owner);
            proof_holds(file, &nested, owner, *item, item_name)
        };
        if !holds {
            return None;
        }
    }
    Some(())
}

/// JSX selected by a local conditional const, when `reference` is an identifier.
/// `None` arms represent source-proven nullish/no-render arms.
pub(crate) fn proven_conditional_jsx_at_use<'a>(
    file: &File,
    reference: Ast<'a>,
) -> Option<(Ast<'a>, Option<Ast<'a>>, Option<Ast<'a>>)> {
    let reference = unwrap_expr(reference);
    if reference.kind() != "identifier" {
        return None;
    }
    let declarator = visible_const(file, reference, file.text(reference))?;
    let mut chain = Vec::new();
    let conditional = conditional_chain(file, declarator, &mut chain)?;
    validate_chain(file, &chain)?;
    Some(conditional)
}

fn conditional_chain<'a>(
    file: &File,
    declarator: Ast<'a>,
    chain: &mut Vec<Ast<'a>>,
) -> Option<(Ast<'a>, Option<Ast<'a>>, Option<Ast<'a>>)> {
    if chain.len() >= MAX_DEPTH || chain.iter().any(|item| item.id() == declarator.id()) {
        return None;
    }
    if !is_const_declarator(declarator) {
        return None;
    }
    let name = field(declarator, "name")?;
    if name.kind() != "identifier" {
        return None;
    }
    let value = unwrap_expr(field(declarator, "value")?);
    let mark = chain.len();
    chain.push(declarator);
    if value.kind() == "ternary_expression" {
        let arm = |node: Option<Ast<'a>>| {
            let node = unwrap_expr(node?);
            if is_jsx(node) {
                Some(Some(node))
            } else if matches!(node.kind(), "null" | "undefined") {
                Some(None)
            } else {
                None
            }
        };
        let conditional = (
            field(value, "condition")?,
            arm(field(value, "consequence"))?,
            arm(field(value, "alternative"))?,
        );
        return Some(conditional);
    }
    if value.kind() != "identifier" {
        chain.truncate(mark);
        return None;
    }
    match visible_const(file, value, file.text(value)) {
        Some(next) => conditional_chain(file, next, chain),
        None => {
            chain.truncate(mark);
            None
        }
    }
}

struct LocalIndex<'a> {
    consts: BTreeMap<String, Vec<Ast<'a>>>,
    vars: BTreeSet<String>,
}

fn local_index<'a>(file: &File, function: Ast<'a>) -> LocalIndex<'a> {
    let mut index = LocalIndex {
        consts: BTreeMap::new(),
        vars: BTreeSet::new(),
    };
    if let Some(body) = field(function, "body") {
        collect_locals(file, body, &mut index);
    }
    index
}

fn proof_holds(
    file: &File,
    index: &LocalIndex<'_>,
    function: Ast<'_>,
    declarator: Ast<'_>,
    name: &str,
) -> bool {
    !index.vars.contains(name)
        && index.consts.get(name).is_some_and(|items| items.len() == 1)
        && !name_is_cyclic(file, &index.consts, name)
        && immutable(file, function, declarator, name)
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

enum Bind<'a> {
    Plain(Ast<'a>),
    Shadow,
}

pub(crate) fn visible_const<'a>(file: &File, reference: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    let mut blocks = Vec::new();
    let mut cursor = reference;
    loop {
        let parent = cursor.parent()?;
        match parent.kind() {
            "statement_block" => blocks.push(parent),
            "for_in_statement" if for_in_binds(file, parent, name) => return None,
            "catch_clause" if catch_binds(file, parent, name) => return None,
            kind if is_function_kind(kind) => {
                if function_param_binds(file, parent, name) {
                    return None;
                }
                break;
            }
            _ => {}
        }
        cursor = parent;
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

/// Every direct binding in the block counts, including one that appears after the use.
/// A `let`, `var`, function, class, second plain const, or const destructure hides an
/// outer const for the whole block. A `for` binding stays on the `for` and is not a
/// sibling shadow.
fn binding_in_block<'a>(file: &File, block: Ast<'a>, reference: Ast<'_>, name: &str) -> Hit<'a> {
    let mut plain = None;
    for statement in children(block) {
        match direct_binding(file, statement, name) {
            Some(Bind::Shadow) => return Hit::Stop,
            Some(Bind::Plain(declarator)) => {
                if plain.is_some() {
                    return Hit::Stop;
                }
                plain = Some(declarator);
            }
            None => {}
        }
    }
    let Some(declarator) = plain else {
        return Hit::Miss;
    };
    let Some(statement) = declarator.parent() else {
        return Hit::Stop;
    };
    if reference.start_byte() < statement.end_byte() {
        return Hit::Stop;
    }
    Hit::Found(declarator)
}

fn direct_binding<'a>(file: &File, statement: Ast<'a>, name: &str) -> Option<Bind<'a>> {
    match statement.kind() {
        "lexical_declaration" if const_token(statement) => const_binding(file, statement, name),
        "lexical_declaration"
        | "variable_declaration"
        | "function_declaration"
        | "class_declaration" => {
            if statement_introduces(file, statement, name)
                || file.name(statement, "name") == Some(name)
            {
                Some(Bind::Shadow)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn const_binding<'a>(file: &File, statement: Ast<'a>, name: &str) -> Option<Bind<'a>> {
    let mut plain = None;
    let mut shadow = false;
    for declarator in children(statement) {
        if declarator.kind() != "variable_declarator" {
            continue;
        }
        let Some(pattern) = field(declarator, "name") else {
            continue;
        };
        if pattern.kind() == "identifier" && file.text(pattern) == name {
            if plain.is_some() {
                shadow = true;
            }
            plain = Some(declarator);
        } else if pattern_mentions(file, pattern, name) {
            shadow = true;
        }
    }
    if shadow {
        Some(Bind::Shadow)
    } else {
        plain.map(Bind::Plain)
    }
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

fn statement_introduces(file: &File, statement: Ast<'_>, name: &str) -> bool {
    match statement.kind() {
        "lexical_declaration" if !const_token(statement) => declares_name(file, statement, name),
        "variable_declaration" | "function_declaration" | "class_declaration" => {
            declares_name(file, statement, name) || file.name(statement, "name") == Some(name)
        }
        _ => false,
    }
}

fn statement_binds(file: &File, statement: Ast<'_>, name: &str) -> bool {
    direct_binding(file, statement, name).is_some()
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

fn collect_locals<'a>(file: &File, node: Ast<'a>, index: &mut LocalIndex<'a>) {
    if is_function_kind(node.kind()) {
        return;
    }
    if node.kind() == "variable_declaration" {
        collect_bound_names(file, node, &mut index.vars);
    } else if node.kind() == "for_in_statement"
        && node
            .child_by_field_name("kind")
            .is_some_and(|kind| file.text(kind) == "var")
        && let Some(left) = field(node, "left")
    {
        collect_pattern_names(file, left, &mut index.vars);
    }
    if node.kind() == "lexical_declaration" && const_token(node) {
        for declarator in children(node) {
            if declarator.kind() == "variable_declarator"
                && let Some(name) =
                    field(declarator, "name").filter(|name| name.kind() == "identifier")
            {
                index
                    .consts
                    .entry(file.text(name).to_owned())
                    .or_default()
                    .push(declarator);
            }
        }
    }
    for child in children(node) {
        collect_locals(file, child, index);
    }
}

fn collect_bound_names(file: &File, statement: Ast<'_>, out: &mut BTreeSet<String>) {
    if let Some(name) = file.name(statement, "name") {
        out.insert(name.to_owned());
    }
    for child in children(statement) {
        if let Some(pattern) = field(child, "name") {
            collect_pattern_names(file, pattern, out);
        }
    }
}

fn collect_pattern_names(file: &File, node: Ast<'_>, out: &mut BTreeSet<String>) {
    match node.kind() {
        "identifier" | "shorthand_property_identifier_pattern" => {
            out.insert(file.text(node).to_owned());
        }
        "member_expression" | "subscript_expression" | "property_identifier" => {}
        "required_parameter" | "optional_parameter" => {
            if let Some(pattern) = field(node, "pattern") {
                collect_pattern_names(file, pattern, out);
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
                collect_pattern_names(file, child, out);
            }
        }
        _ => {}
    }
}

fn name_is_cyclic(file: &File, consts: &BTreeMap<String, Vec<Ast<'_>>>, start: &str) -> bool {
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
    walk(file, consts, start, &mut visiting, &mut visited)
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
            // A later binding, including a const destructure, hides the outer name.
            if statement_binds(file, child, name) {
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
    ) && statement_binds(file, node, name)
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
