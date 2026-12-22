//! Extract schema-v1 models from a TSX entry and its reachable imports.
pub mod bootstrap;
mod built_css;
mod canvas_camera;
mod catalog;
mod catalog_preview;
mod class_initial_state;
mod class_view;
mod compiled_display;
mod css_source;
mod measurement;
mod message_namespace;
pub use message_namespace::trace_message_source;
mod module_exports;
mod module_state;
pub use compiled_display::attach as attach_next_display_styles;
mod document_mount;
mod external_store;
mod fonts;
mod hash_routes;
mod hook_record;
mod hook_scalar;
mod image;
mod initial_media_query;
mod jsx_locals;
mod provider;
mod pure;
mod query_samples;
mod query_views;
mod registry_package;
mod render;
mod root_classes;
pub mod route_outlets;
mod routes;
pub mod semantic_oracle;
pub mod semantic_overlay;
mod session_reads;
mod source_edit;
mod static_selection;
mod style;
pub use source_edit::jsx_text_range;
mod syntax;
mod workspace_package;
mod workspace_scope;
use dui_core::source_model as m;
pub use fonts::cached_font_bytes;
pub use module_exports::{ModuleDefaultExport, ModuleDefaultExports, ModuleDefaultRedirect};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use syntax::{File, children, field, first, unwrap_expr};
pub use syntax::{LoadStats, ParseCache};
use tree_sitter::Node as Ast;
pub use workspace_scope::source_workspace;

type Files = BTreeMap<String, Arc<File>>;
fn export_text(text: &str) -> &str {
    text.strip_prefix('"')
        .and_then(|text| text.strip_suffix('"'))
        .or_else(|| {
            text.strip_prefix('\'')
                .and_then(|text| text.strip_suffix('\''))
        })
        .unwrap_or(text)
}
fn symbol<'a>(files: &'a Files, file: &'a File, name: &'a str) -> Option<(&'a File, &'a str)> {
    if let Some((module, export)) = file.bindings.get(name) {
        let (module, export) = if files.contains_key(module) {
            (module, export)
        } else {
            file.binding_resolutions
                .get(name)
                .map(|(module, export)| (module, export))
                .unwrap_or((module, export))
        };
        let target = files.get(module)?;
        module_exports::resolve_export(files, target, export.as_str()).ok()
    } else {
        Some((file, name))
    }
}
fn literal(file: &File, node: Ast<'_>) -> Option<Value> {
    let n = unwrap_expr(node);
    let text = file.text(n);
    match n.kind() {
        "string" if text.starts_with('\'') && text.ends_with('\'') && !text.contains('\\') => {
            Some(text[1..text.len() - 1].into())
        }
        "number" => serde_json::from_str(text)
            .ok()
            .or_else(|| serde_json::Number::from_f64(text.parse().ok()?).map(Value::Number)),
        "string" | "true" | "false" | "null" => serde_json::from_str(text).ok(),
        _ => None,
    }
}
fn unknown() -> m::TypeRef {
    m::TypeRef::Unknown { text: None }
}
fn type_ref(files: &Files, file: &File, node: Option<Ast<'_>>) -> m::TypeRef {
    let Some(n) = node.map(unwrap_expr) else {
        return unknown();
    };
    let text = file.text(n);
    match (n.kind(), text) {
        ("predefined_type", "boolean") => m::TypeRef::Boolean,
        ("predefined_type", "string") => m::TypeRef::String,
        ("predefined_type", "number") => m::TypeRef::Number,
        ("function_type", _) => m::TypeRef::Function,
        ("array_type", _) => m::TypeRef::Array {
            item: Box::new(type_ref(files, file, first(n))),
        },
        ("union_type", _) => {
            let vals: Option<Vec<_>> = children(n).into_iter().map(|c| literal(file, c)).collect();
            if let Some(values) = vals {
                return m::TypeRef::Enum { values };
            }
            m::TypeRef::Unknown {
                text: Some(text.into()),
            }
        }
        (_, "ReactNode" | "React.ReactNode" | "JSX.Element") => m::TypeRef::Node,
        ("type_identifier", _) => {
            if let Some((f, name)) = symbol(files, file, text)
                && f.declarations().iter().any(|d| {
                    (d.kind() == "interface_declaration"
                        || (d.kind() == "type_alias_declaration"
                            && field(*d, "value")
                                .is_some_and(|value| unwrap_expr(value).kind() == "object_type")))
                        && f.name(*d, "name") == Some(name)
                })
            {
                return m::TypeRef::Object {
                    schema: format!("{}#{name}", f.path),
                };
            }
            m::TypeRef::Unknown {
                text: Some(text.into()),
            }
        }
        _ => m::TypeRef::Unknown {
            text: Some(text.into()),
        },
    }
}
fn fields(files: &Files, file: &File, body: Ast<'_>) -> Vec<m::Field> {
    children(body)
        .into_iter()
        .filter(|c| matches!(c.kind(), "property_signature" | "method_signature"))
        .filter_map(|c| {
            Some(m::Field {
                name: file.name(c, "name")?.into(),
                ty: if c.kind() == "method_signature" {
                    m::TypeRef::Function
                } else {
                    type_ref(files, file, field(c, "type"))
                },
                optional: c.children(&mut c.walk()).any(|n| n.kind() == "?"),
            })
        })
        .collect()
}
fn returned(f: Ast<'_>) -> Option<Ast<'_>> {
    if f.kind() == "method_definition" {
        return class_view::tail(f);
    }
    let body = field(f, "body")?;
    if body.kind() != "statement_block" {
        return Some(unwrap_expr(body));
    }
    let stmts = children(body);
    // A conditional early return changes the root. Keep such functions as placeholders.
    if stmts.iter().any(|n| {
        !matches!(
            n.kind(),
            "return_statement"
                | "lexical_declaration"
                | "variable_declaration"
                | "expression_statement"
                | "function_declaration"
        )
    }) || stmts
        .iter()
        .filter(|n| n.kind() == "return_statement")
        .count()
        != 1
    {
        return None;
    }
    stmts
        .into_iter()
        .find(|n| n.kind() == "return_statement")
        .and_then(first)
        .map(unwrap_expr)
}
fn object_type_fields(files: &Files, file: &File, node: Ast<'_>) -> Vec<m::Field> {
    let n = unwrap_expr(node);
    if matches!(n.kind(), "object_type" | "interface_body") {
        return fields(files, file, n);
    }
    if matches!(
        n.kind(),
        "intersection_type" | "union_type" | "parenthesized_type"
    ) {
        return children(n)
            .into_iter()
            .flat_map(|part| object_type_fields(files, file, part))
            .collect();
    }
    // A Readonly wrapper around an inline prop record preserves its declared keys.
    // Do not apply the built-in meaning to an imported or locally redeclared name.
    if n.kind() == "generic_type"
        && file.name(n, "name") == Some("Readonly")
        && !file.bindings.contains_key("Readonly")
        && !file
            .declarations()
            .into_iter()
            .any(|declaration| file.name(declaration, "name") == Some("Readonly"))
        && let Some(args) = field(n, "type_arguments")
        && let [record] = children(args).as_slice()
        && record.kind() == "object_type"
    {
        return fields(files, file, *record);
    }
    if n.kind() == "type_identifier"
        && let Some((target, name)) = symbol(files, file, file.text(n))
    {
        for declaration in target.declarations() {
            if declaration.kind() == "interface_declaration"
                && target.name(declaration, "name") == Some(name)
                && let Some(body) = field(declaration, "body")
            {
                return fields(files, target, body);
            }
            if declaration.kind() == "type_alias_declaration"
                && target.name(declaration, "name") == Some(name)
                && let Some(value) = field(declaration, "value")
            {
                return object_type_fields(files, target, value);
            }
        }
    }
    Vec::new()
}

/// Lower a deterministic component-body derivation that uses only modeled slots. This is
/// intentionally narrower than JavaScript evaluation: no calls, mutation, arithmetic or effects.
fn derived_append_key(expr: m::Expr, key: String) -> m::Expr {
    match expr {
        m::Expr::Slot { slot, mut path } => {
            path.push(key);
            m::Expr::Slot { slot, path }
        }
        object => m::Expr::Index {
            object: Box::new(object),
            key: Box::new(m::Expr::Literal { value: key.into() }),
        },
    }
}

fn derived_chain(
    file: &File,
    slots: &[m::Slot],
    props_object: Option<&str>,
    mut n: Ast<'_>,
    depth: usize,
) -> Option<m::Expr> {
    if depth >= 24 {
        return None;
    }
    enum Segment<'a> {
        Static(String, bool),
        Key(Ast<'a>, bool),
    }
    let mut segments = Vec::new();
    while matches!(n.kind(), "member_expression" | "subscript_expression") {
        if segments.len() >= 24 {
            return None;
        }
        let optional = field(n, "optional_chain").is_some();
        if n.kind() == "member_expression" {
            segments.push(Segment::Static(file.name(n, "property")?.into(), optional));
        } else {
            let index = field(n, "index")?;
            let static_key = literal(file, index).and_then(|value| match value {
                Value::String(value) => Some(value),
                Value::Number(value) => Some(value.to_string()),
                _ => None,
            });
            if let Some(key) = static_key.filter(|key| !key.is_empty()) {
                segments.push(Segment::Static(key, optional));
            } else {
                segments.push(Segment::Key(index, optional));
            }
        }
        n = field(n, "object")?;
    }
    if !matches!(n.kind(), "identifier" | "shorthand_property_identifier") {
        return None;
    }
    segments.reverse();
    let name = file.text(n);
    let slot_name = if Some(name) == props_object {
        let Some(Segment::Static(first, _)) = segments.first() else {
            return None;
        };
        let first = first.clone();
        segments.drain(..1);
        first
    } else {
        name.into()
    };
    let slot = slots.iter().find(|slot| slot.name == slot_name)?;
    let mut expr = m::Expr::Slot {
        slot: slot.id.clone(),
        path: vec![],
    };
    for segment in segments {
        match segment {
            Segment::Static(key, true) => {
                expr = m::Expr::OptionalIndex {
                    object: Box::new(expr),
                    key: Box::new(m::Expr::Literal { value: key.into() }),
                }
            }
            Segment::Static(key, false) => expr = derived_append_key(expr, key),
            Segment::Key(node, optional) => {
                let key = derived_expr(file, slots, props_object, node, depth + 1)?;
                expr = if optional {
                    m::Expr::OptionalIndex {
                        object: Box::new(expr),
                        key: Box::new(key),
                    }
                } else {
                    m::Expr::Index {
                        object: Box::new(expr),
                        key: Box::new(key),
                    }
                };
            }
        }
    }
    Some(expr)
}

fn literal_object_empty(expr: Option<&m::Expr>) -> bool {
    match expr {
        Some(m::Expr::Literal { value }) => {
            value.as_object().is_some_and(|object| object.is_empty())
        }
        Some(m::Expr::Object { properties }) => properties.is_empty(),
        _ => false,
    }
}

/// `Object.values({}).slice(...)` is the empty array for every slice argument list.
/// Only a source-proven empty object is used here: key order is observable for larger objects,
/// and JSON object storage is not evidence for JavaScript insertion order.
fn empty_object_values_slice(file: &File, slots: &[m::Slot], node: Ast<'_>) -> Option<m::Expr> {
    let n = unwrap_expr(node);
    if n.kind() != "call_expression" {
        return None;
    }
    let function = field(n, "function")?;
    if file.name(function, "property") != Some("slice") {
        return None;
    }
    let receiver = unwrap_expr(field(function, "object")?);
    if receiver.kind() != "call_expression" {
        return None;
    }
    let values = field(receiver, "function")?;
    if file.name(values, "property") != Some("values")
        || field(values, "object").is_none_or(|object| file.text(object) != "Object")
    {
        return None;
    }
    let argument = unwrap_expr(first(field(receiver, "arguments")?)?);
    let direct = match argument.kind() {
        "object" => children(argument).is_empty(),
        _ => false,
    };
    let through_slot = if matches!(
        argument.kind(),
        "identifier" | "shorthand_property_identifier"
    ) {
        slots
            .iter()
            .find(|slot| slot.name == file.text(argument))
            .is_some_and(|slot| literal_object_empty(slot.initial.as_ref()))
    } else {
        false
    };
    (direct || through_slot).then_some(m::Expr::Literal {
        value: serde_json::json!([]),
    })
}

fn push_unique_diagnostics(target: &mut Vec<m::Diagnostic>, incoming: Vec<m::Diagnostic>) {
    for diagnostic in incoming {
        let duplicate = target.iter().any(|existing| {
            existing == &diagnostic
                || (existing.code == diagnostic.code
                    && existing.code == "unrepresentable-mutation"
                    && existing.location.is_some()
                    && existing.location == diagnostic.location)
        });
        if !duplicate {
            target.push(diagnostic);
        }
    }
}

fn pure_slot_expr(
    files: &Files,
    file: &File,
    slots: &[m::Slot],
    node: Ast<'_>,
    diagnostics: &mut Vec<m::Diagnostic>,
) -> Option<m::Expr> {
    let mut names = BTreeMap::new();
    for slot in slots {
        names.insert(
            slot.name.clone(),
            m::Expr::Slot {
                slot: slot.id.clone(),
                path: vec![],
            },
        );
    }
    let mut compiler = pure::Compiler::new(
        files,
        Some(pure::HostScope {
            path: file.path.clone(),
            names,
        }),
    );
    let expr = if node.kind() == "call_expression" {
        compiler.compile_render_call(file, node)
    } else {
        compiler.compile_expression(file, node)
    };
    push_unique_diagnostics(diagnostics, compiler.take_diagnostics());
    expr
}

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

type MutationSites = BTreeMap<String, m::Location>;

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
fn mutated_locals(file: &File, scope: Ast<'_>) -> Arc<MutationSites> {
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

fn derived_expr(
    file: &File,
    slots: &[m::Slot],
    props_object: Option<&str>,
    node: Ast<'_>,
    depth: usize,
) -> Option<m::Expr> {
    if depth >= 24 {
        return None;
    }
    let n = unwrap_expr(node);
    if let Some(value) = render::static_literal(file, n) {
        return Some(m::Expr::Literal { value });
    }
    if let Some(value) = empty_object_values_slice(file, slots, n) {
        return Some(value);
    }
    for (suffix, path) in [
        (".getPageCount()", &["pageCount"][..]),
        (
            ".getState().pagination.pageIndex",
            &["state", "pagination", "pageIndex"][..],
        ),
    ] {
        if let Some(name) = file.text(n).strip_suffix(suffix)
            && let Some(slot) = slots.iter().find(|slot| slot.name == name)
        {
            return Some(m::Expr::Slot {
                slot: slot.id.clone(),
                path: path.iter().map(|key| (*key).into()).collect(),
            });
        }
    }
    // Tree-sitter records the `undefined` keyword as its own node, not an identifier.
    if n.kind() == "undefined"
        || (matches!(n.kind(), "identifier" | "shorthand_property_identifier")
            && file.text(n) == "undefined"
            && !slots.iter().any(|slot| slot.name == "undefined"))
    {
        return Some(m::Expr::Undefined);
    }
    if let Some(read) = derived_chain(file, slots, props_object, n, depth) {
        return Some(read);
    }
    if n.kind() == "ternary_expression" {
        return Some(m::Expr::Conditional {
            condition: Box::new(derived_expr(
                file,
                slots,
                props_object,
                field(n, "condition")?,
                depth + 1,
            )?),
            consequent: Box::new(derived_expr(
                file,
                slots,
                props_object,
                field(n, "consequence")?,
                depth + 1,
            )?),
            alternate: Box::new(derived_expr(
                file,
                slots,
                props_object,
                field(n, "alternative")?,
                depth + 1,
            )?),
        });
    }
    if n.kind() == "unary_expression" && file.name(n, "operator") == Some("!") {
        let argument = field(n, "argument")?;
        return Some(m::Expr::Unary {
            operator: "!".into(),
            value: Box::new(derived_or_unresolved(
                file,
                slots,
                props_object,
                argument,
                depth + 1,
            )),
        });
    }
    if n.kind() == "binary_expression" {
        let operator = file.name(n, "operator")?;
        // Short-circuit operators stay ordered expressions when one operand is outside
        // the bounded derivation. Equality and arithmetic still require both operands.
        if matches!(operator, "&&" | "||" | "??") {
            let left = field(n, "left")?;
            let right = field(n, "right")?;
            return Some(m::Expr::Binary {
                operator: operator.into(),
                left: Box::new(derived_or_unresolved(
                    file,
                    slots,
                    props_object,
                    left,
                    depth + 1,
                )),
                right: Box::new(derived_or_unresolved(
                    file,
                    slots,
                    props_object,
                    right,
                    depth + 1,
                )),
            });
        }
        if matches!(
            operator,
            "+" | "===" | "!==" | "==" | "!=" | ">" | ">=" | "<" | "<="
        ) {
            return Some(m::Expr::Binary {
                operator: operator.into(),
                left: Box::new(derived_or_unresolved(
                    file,
                    slots,
                    props_object,
                    field(n, "left")?,
                    depth + 1,
                )),
                right: Box::new(derived_or_unresolved(
                    file,
                    slots,
                    props_object,
                    field(n, "right")?,
                    depth + 1,
                )),
            });
        }
    }
    None
}

/// Keep a versioned operand. A child past the depth bound, or one this pass cannot
/// represent, stays an unresolved opaque operand. Callers do not execute it.
fn derived_or_unresolved(
    file: &File,
    slots: &[m::Slot],
    props_object: Option<&str>,
    node: Ast<'_>,
    depth: usize,
) -> m::Expr {
    derived_expr(file, slots, props_object, node, depth)
        .unwrap_or_else(|| unresolved_operand(file, slots, props_object, node, depth))
}

fn unresolved_operand(
    file: &File,
    slots: &[m::Slot],
    props_object: Option<&str>,
    node: Ast<'_>,
    depth: usize,
) -> m::Expr {
    let node = unwrap_expr(node);
    let mut reads = Vec::new();
    // Continue from the caller's remaining budget. Restarting at 0 lets a child
    // already cut off at 24 re-enter derived_expr through this walk.
    collect_unresolved_reads(file, slots, props_object, node, &mut reads, depth);
    m::Expr::Opaque {
        text: file.text(node).into(),
        reads,
    }
}

fn collect_unresolved_reads(
    file: &File,
    slots: &[m::Slot],
    props_object: Option<&str>,
    node: Ast<'_>,
    reads: &mut Vec<m::Expr>,
    depth: usize,
) {
    if depth >= 24 {
        return;
    }
    let n = unwrap_expr(node);
    if matches!(
        n.kind(),
        "arrow_function" | "function_expression" | "function_declaration"
    ) {
        return;
    }
    // A derived operand already names its slot, item, and binding reads, including
    // optional indexes. Reuse that walk instead of matching expression kinds here.
    if let Some(expr) = derived_expr(file, slots, props_object, n, depth) {
        render::push_direct_reads(&expr, reads);
        return;
    }
    for child in children(n) {
        // `arguments` only groups a call's operand expressions. It is not an
        // expression, so charging it dropped an in-budget slot read.
        let next = if child.kind() == "arguments" {
            depth
        } else {
            depth + 1
        };
        collect_unresolved_reads(file, slots, props_object, child, reads, next);
    }
}

fn default_expr(
    file: &File,
    slots: &[m::Slot],
    props_object: Option<&str>,
    node: Ast<'_>,
) -> m::Expr {
    if let Some(value) = render::static_literal(file, node) {
        return m::Expr::Literal { value };
    }
    if let Some(expr) = derived_expr(file, slots, props_object, node, 0) {
        return expr;
    }
    m::Expr::Opaque {
        text: file.text(node).into(),
        reads: vec![],
    }
}

fn destructured_props<'a>(
    file: &'a File,
    pattern: Ast<'a>,
) -> Vec<(String, String, Option<Ast<'a>>, Ast<'a>)> {
    children(pattern)
        .into_iter()
        .filter_map(|bind| match bind.kind() {
            "shorthand_property_identifier_pattern" => {
                let name = file.text(bind).to_owned();
                Some((name.clone(), name, None, bind))
            }
            "object_assignment_pattern" => {
                let left = field(bind, "left")?;
                if left.kind() != "shorthand_property_identifier_pattern" {
                    return None;
                }
                let name = file.text(left).to_owned();
                Some((name.clone(), name, field(bind, "right"), bind))
            }
            "pair_pattern" => {
                let prop = field(bind, "key").and_then(|key| render::object_key(file, key))?;
                let value = field(bind, "value")?;
                if value.kind() == "assignment_pattern" {
                    let left = field(value, "left")?;
                    if left.kind() != "identifier" {
                        return None;
                    }
                    Some((prop, file.text(left).into(), field(value, "right"), bind))
                } else if matches!(
                    value.kind(),
                    "identifier" | "shorthand_property_identifier_pattern"
                ) {
                    Some((prop, file.text(value).into(), None, bind))
                } else {
                    None
                }
            }
            _ => None,
        })
        .collect()
}

// A project hook can expose a query result directly. Preserve its result as one
// injectable query slot without attempting to execute the adapter or its queryFn.
fn returns_query_result(files: &Files, file: &File, callee: &str) -> bool {
    if !callee.starts_with("use") {
        return false;
    }
    let Some((target, name)) = symbol(files, file, callee) else {
        return false;
    };
    let Some(result) = target
        .declarations()
        .into_iter()
        .find(|n| n.kind() == "function_declaration" && target.name(*n, "name") == Some(name))
        .and_then(returned)
    else {
        return false;
    };
    result.kind() == "call_expression"
        && target
            .name(result, "function")
            .and_then(|hook| target.bindings.get(hook))
            .is_some_and(|(module, export)| {
                module == "@tanstack/react-query"
                    && matches!(export.as_str(), "useQuery" | "useInfiniteQuery")
            })
}

/// Lower a closed syntax object as a model expression. Functions and open/computed parts stay
/// opaque expressions inside the object; no application code is executed.
fn closed_syntax_expr(files: &Files, file: &File, node: Ast<'_>, depth: usize) -> Option<m::Expr> {
    if depth > 64 {
        return None;
    }
    let n = unwrap_expr(node);
    if let Some(value) = literal(file, n) {
        return Some(m::Expr::Literal { value });
    }
    match n.kind() {
        "template_string" if !file.text(n).contains("${") => {
            let text = file.text(n);
            Some(m::Expr::Literal {
                value: text.trim_start_matches('`').trim_end_matches('`').into(),
            })
        }
        "object" => {
            let mut properties = BTreeMap::new();
            for child in children(n) {
                match child.kind() {
                    "pair" => {
                        let key =
                            field(child, "key").and_then(|key| render::object_key(file, key))?;
                        let value = field(child, "value")?;
                        properties.insert(
                            key,
                            closed_syntax_expr(files, file, value, depth + 1).unwrap_or_else(
                                || m::Expr::Opaque {
                                    text: file.text(value).into(),
                                    reads: vec![],
                                },
                            ),
                        );
                    }
                    "shorthand_property_identifier" => {
                        let name = file.text(child);
                        properties.insert(
                            name.into(),
                            m::Expr::Opaque {
                                text: name.into(),
                                reads: vec![],
                            },
                        );
                    }
                    "method_definition" | "arrow_function" | "function_expression" => {
                        if let Some(key) = child
                            .child_by_field_name("name")
                            .and_then(|key| render::object_key(file, key))
                        {
                            properties.insert(
                                key,
                                m::Expr::Opaque {
                                    text: file.text(child).into(),
                                    reads: vec![],
                                },
                            );
                        }
                    }
                    _ => return None,
                }
            }
            Some(m::Expr::Object { properties })
        }
        "array" => render::static_literal(file, n).map(|value| m::Expr::Literal { value }),
        "arrow_function" | "function_expression" => {
            let mut compiler = pure::Compiler::new(files, None);
            compiler.compile_render_expression(file, n).or_else(|| {
                Some(m::Expr::Opaque {
                    text: file.text(n).into(),
                    reads: vec![],
                })
            })
        }
        _ => None,
    }
}

fn const_object_expr(files: &Files, file: &File, name: &str) -> Option<m::Expr> {
    let (target, export) = symbol(files, file, name)?;
    let declaration = target
        .declarations()
        .into_iter()
        .find(|node| target.name(*node, "name") == Some(export))?;
    if declaration.kind() != "variable_declarator"
        || !declaration
            .parent()
            .is_some_and(|parent| target.text(parent).starts_with("const "))
    {
        return None;
    }
    closed_syntax_expr(files, target, field(declaration, "value")?, 0)
}

// Project the object passed to a React context provider when a custom hook is exactly
// `useContext(thatContext)`. This is deliberately small syntax evidence: it reads the provider's
// object literal and constant catalogs, but never evaluates the hook or provider.

/// Literal string properties in the sole `createContext` default object in a hook module.
/// The provider value remains authoritative; this is only the source-declared fallback
/// used when the provider's runtime initializer cannot be proven.
fn create_context_default_string(file: &File, wanted: &str) -> Option<String> {
    let mut found = Vec::new();
    let mut pending = vec![file.tree.root_node()];
    while let Some(node) = pending.pop() {
        if node.kind() == "call_expression"
            && let Some(function) = field(node, "function").map(unwrap_expr)
        {
            let is_create = if function.kind() == "identifier" {
                file.text(function) == "createContext"
            } else {
                function.kind() == "member_expression"
                    && file.name(function, "property") == Some("createContext")
            };
            if is_create
                && let Some(arguments) = field(node, "arguments")
                && let Some(first) = children(arguments).first()
                && unwrap_expr(*first).kind() == "object"
            {
                found.push(unwrap_expr(*first));
            }
        }
        pending.extend(children(node));
    }
    let [object] = found.as_slice() else {
        return None;
    };
    for pair in children(*object) {
        if pair.kind() != "pair" {
            continue;
        }
        if field(pair, "key").and_then(|key| render::object_key(file, key)) != Some(wanted.into()) {
            continue;
        }
        let value = field(pair, "value").map(unwrap_expr)?;
        return literal(file, value)?.as_str().map(str::to_owned);
    }
    None
}

fn provider_state_initial(
    files: &Files,
    file: &File,
    object: Ast<'_>,
    name: &str,
) -> Option<m::Expr> {
    let mut cursor = object.parent();
    let owner = loop {
        let node = cursor?;
        if matches!(
            node.kind(),
            "function_declaration" | "function_expression" | "arrow_function"
        ) {
            break node;
        }
        cursor = node.parent();
    };
    let body = field(owner, "body")?;
    for statement in children(body) {
        if statement.start_byte() >= object.start_byte() {
            break;
        }
        if !matches!(
            statement.kind(),
            "lexical_declaration" | "variable_declaration"
        ) {
            continue;
        }
        for declarator in children(statement) {
            if declarator.kind() != "variable_declarator" {
                continue;
            }
            let Some(pattern) = field(declarator, "name") else {
                continue;
            };
            if pattern.kind() != "array_pattern" {
                continue;
            }
            let Some(state) = children(pattern)
                .into_iter()
                .find(|child| child.kind() == "identifier")
            else {
                continue;
            };
            if file.text(state) != name {
                continue;
            }
            let value = field(declarator, "value").map(unwrap_expr)?;
            if !pure::react_hook_call(file, value, &["useState"]) {
                return None;
            }
            let initial = field(value, "arguments").and_then(first)?;
            let mut ignored = Vec::new();
            if let Some(expr) = pure_zero_arg_initializer(files, file, &[], initial, &mut ignored) {
                return Some(expr);
            }
            if let Some(value) = render::static_literal(file, initial) {
                return Some(m::Expr::Literal { value });
            }
            return closed_syntax_expr(files, file, initial, 0);
        }
    }
    None
}

fn context_object_initial(
    files: &Files,
    file: &File,
    call: Ast<'_>,
    component_id: &str,
    destructured: &[String],
) -> BTreeMap<String, m::Expr> {
    let mut out = BTreeMap::new();
    let Some(callee) = field(call, "function").filter(|node| node.kind() == "identifier") else {
        return out;
    };
    let Some((hook_file, hook_name)) = symbol(files, file, file.text(callee)) else {
        return out;
    };
    let Some(hook) = hook_file
        .declarations()
        .into_iter()
        .find(|node| hook_file.name(*node, "name") == Some(hook_name))
    else {
        return out;
    };
    let Some(body) = crate::returned(hook).filter(|node| node.kind() == "call_expression") else {
        return out;
    };
    let use_context = field(body, "function").is_some_and(|function| {
        hook_file
            .bindings
            .get(hook_file.text(function))
            .is_some_and(|(module, export)| module == "react" && export == "useContext")
            || (function.kind() == "member_expression"
                && hook_file.name(function, "property") == Some("useContext"))
    });
    if !use_context {
        return out;
    }
    let Some(context_node) = field(body, "arguments").and_then(first) else {
        return out;
    };
    let context_name = hook_file.text(context_node);
    if provider::identity(files, hook_file, context_name).is_none() {
        return out;
    }
    let provider_tag = format!("{context_name}.Provider");
    let mut pending = vec![hook_file.tree.root_node()];
    let mut provider_object = None;
    while let Some(node) = pending.pop() {
        if matches!(node.kind(), "jsx_element" | "jsx_self_closing_element") {
            let open = if node.kind() == "jsx_element" {
                field(node, "open_tag").unwrap_or(node)
            } else {
                node
            };
            if hook_file.name(open, "name") == Some(provider_tag.as_str()) {
                for attribute in open.children_by_field_name("attribute", &mut open.walk()) {
                    let parts = children(attribute);
                    if parts
                        .first()
                        .is_some_and(|key| hook_file.text(*key) == "value")
                        && let Some(value) = parts.get(1).map(|node| unwrap_expr(*node))
                    {
                        if provider_object.is_some() {
                            return out;
                        }
                        provider_object = Some(value);
                    }
                }
            }
        }
        pending.extend(children(node));
    }
    let Some(object) = provider_object.filter(|node| unwrap_expr(*node).kind() == "object") else {
        return out;
    };
    let default_locale = create_context_default_string(hook_file, "locale");
    for pair in children(unwrap_expr(object)) {
        let shorthand = pair.kind() == "shorthand_property_identifier";
        if pair.kind() != "pair" && !shorthand {
            continue;
        }
        let Some(key) = (if shorthand {
            Some(hook_file.text(pair).to_owned())
        } else {
            field(pair, "key").and_then(|node| render::object_key(hook_file, node))
        }) else {
            continue;
        };
        if !destructured.iter().any(|name| name == &key) {
            continue;
        }
        let value = if shorthand {
            Some(pair)
        } else {
            field(pair, "value").map(unwrap_expr)
        };
        let initial = value
            .and_then(|value| {
                if (value.kind() == "identifier" || value.kind() == "shorthand_property_identifier")
                    && let Some(initial) =
                        provider_state_initial(files, hook_file, object, hook_file.text(value))
                {
                    return Some(initial);
                }
                if value.kind() == "subscript_expression" {
                    let object_name =
                        field(value, "object").filter(|node| node.kind() == "identifier")?;
                    let index = field(value, "index").filter(|node| node.kind() == "identifier")?;
                    let catalog = const_object_expr(files, hook_file, hook_file.text(object_name))?;
                    let index_name = hook_file.text(index);
                    let key = if destructured.iter().any(|name| name == index_name) {
                        m::Expr::Slot {
                            slot: format!("{component_id}.{index_name}"),
                            path: Vec::new(),
                        }
                    } else if let Some(initial) =
                        provider_state_initial(files, hook_file, object, index_name)
                    {
                        initial
                    } else if index_name == "locale"
                        && let Some(locale) = &default_locale
                    {
                        m::Expr::Literal {
                            value: json!(locale),
                        }
                    } else {
                        m::Expr::Opaque {
                            text: index_name.into(),
                            reads: vec![],
                        }
                    };
                    Some(m::Expr::Index {
                        object: Box::new(catalog),
                        key: Box::new(key),
                    })
                } else {
                    closed_syntax_expr(files, hook_file, value, 0)
                }
            })
            .or_else(|| {
                if key == "locale"
                    && let Some(locale) = &default_locale
                {
                    return Some(m::Expr::Literal {
                        value: json!(locale),
                    });
                }
                value.map(|value| m::Expr::Opaque {
                    text: hook_file.text(value).into(),
                    reads: vec![],
                })
            });
        if let Some(initial) = initial {
            out.insert(key, initial);
        }
    }
    out
}

fn url_search_params_names(file: &File, body: Ast<'_>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for var in children(body)
        .into_iter()
        .filter(|d| matches!(d.kind(), "lexical_declaration" | "variable_declaration"))
        .flat_map(children)
    {
        let (Some(name), Some(value)) = (file.name(var, "name"), field(var, "value")) else {
            continue;
        };
        let value = unwrap_expr(value);
        if value.kind() == "new_expression"
            && field(value, "constructor")
                .is_some_and(|constructor| file.text(constructor) == "URLSearchParams")
        {
            out.insert(name.to_owned());
        }
    }
    out
}

fn url_query_get(file: &File, node: Ast<'_>, params: &BTreeSet<String>) -> Option<String> {
    let node = unwrap_expr(node);
    if node.kind() != "call_expression" {
        return None;
    }
    let function = field(node, "function")?;
    if function.kind() != "member_expression" || file.name(function, "property") != Some("get") {
        return None;
    }
    let object = unwrap_expr(field(function, "object")?);
    if object.kind() != "identifier" || !params.contains(file.text(object)) {
        return None;
    }
    literal(file, field(node, "arguments").and_then(first)?)?
        .as_str()
        .map(str::to_owned)
}

/// Initial URL query reads are inputs, not static answers. A `.get(key)` equality becomes a
/// boolean derivation over an explicit nullable query slot; interactions may later replace the
/// state, which is outside this initial model.
fn apply_url_query_comparisons(file: &File, body: Ast<'_>, id: &str, slots: &mut Vec<m::Slot>) {
    let params = url_search_params_names(file, body);
    if params.is_empty() {
        return;
    }
    let mut needed = BTreeSet::new();
    for var in children(body)
        .into_iter()
        .filter(|d| matches!(d.kind(), "lexical_declaration" | "variable_declaration"))
        .flat_map(children)
    {
        let (Some(name), Some(value)) = (file.name(var, "name"), field(var, "value")) else {
            continue;
        };
        let value = unwrap_expr(value);
        if value.kind() != "binary_expression"
            || !matches!(file.name(value, "operator"), Some("===" | "=="))
        {
            continue;
        }
        let left = field(value, "left").map(unwrap_expr);
        let right = field(value, "right").map(unwrap_expr);
        let mut pair = None;
        for (query_side, literal_side, flipped) in [(left, right, false), (right, left, true)] {
            let Some(query_side) = query_side else {
                continue;
            };
            let Some(param) = url_query_get(file, query_side, &params) else {
                continue;
            };
            let Some(expected) = literal_side.and_then(|node| literal(file, node)) else {
                continue;
            };
            pair = Some((param, expected, flipped));
            break;
        }
        let Some((param, expected, flipped)) = pair else {
            continue;
        };
        let query_name = format!("search.{param}");
        let query_id = format!("{id}.{query_name}");
        needed.insert((query_name, param));
        let query = m::Expr::Slot {
            slot: query_id,
            path: vec![],
        };
        let expected = m::Expr::Literal { value: expected };
        let (left, right) = if flipped {
            (expected, query)
        } else {
            (query, expected)
        };
        if let Some(slot) = slots.iter_mut().find(|slot| slot.name == name) {
            slot.initial = Some(m::Expr::Binary {
                operator: file.name(value, "operator").unwrap_or("===").into(),
                left: Box::new(left),
                right: Box::new(right),
            });
        }
    }
    for (query_name, param) in needed {
        if slots.iter().any(|slot| slot.name == query_name) {
            continue;
        }
        slots.insert(
            0,
            m::Slot {
                id: format!("{id}.{query_name}"),
                name: query_name,
                kind: m::SlotKind::Query,
                ty: m::TypeRef::String,
                optional: true,
                initial: Some(m::Expr::Literal { value: Value::Null }),
                first_visit: None,
                measurement: None,
                source: Some(param),
                origin: m::Origin::Syntax,
                location: file.loc(body),
            },
        );
    }
}

fn slots(
    files: &Files,
    file: &File,
    f: Ast<'_>,
    id: &str,
    sample_diagnostics: &mut Vec<m::Diagnostic>,
    public_names: &mut BTreeMap<String, String>,
) -> Vec<m::Slot> {
    if f.kind() == "method_definition" {
        let mut slots = class_view::props(file, f, id);
        if let Some(slot) = class_initial_state::initial_slot(file, f, id, &slots) {
            slots.push(slot);
        }
        return slots;
    }
    let mut out = Vec::new();
    let props_object = props_object_name(file, f);
    if let Some(param) = field(f, "parameters").and_then(first)
        && let Some(pat) = field(param, "pattern").filter(|p| p.kind() == "object_pattern")
    {
        let props = field(param, "type")
            .map(unwrap_expr)
            .map(|n| object_type_fields(files, file, n))
            .unwrap_or_default();
        for bind in children(pat) {
            if bind.kind() == "rest_pattern"
                && let Some(rest) = children(bind)
                    .into_iter()
                    .find(|n| n.kind() == "identifier")
            {
                let rest_name = file.text(rest);
                out.push(m::Slot {
                    id: format!("{id}...{rest_name}"),
                    name: format!("...{rest_name}"),
                    kind: m::SlotKind::Prop,
                    ty: m::TypeRef::Unknown {
                        text: Some("rest props".into()),
                    },
                    optional: true,
                    initial: None,
                    first_visit: None,
                    measurement: None,
                    source: None,
                    origin: m::Origin::Syntax,
                    location: file.loc(rest),
                });
                if !out.iter().any(|slot| slot.name == "children") {
                    out.push(m::Slot {
                        id: format!("{id}.children"),
                        name: "children".into(),
                        kind: m::SlotKind::Prop,
                        ty: m::TypeRef::Node,
                        optional: true,
                        initial: None,
                        first_visit: None,
                        measurement: None,
                        source: None,
                        origin: m::Origin::Syntax,
                        location: file.loc(rest),
                    });
                }
                continue;
            }
            let (name_node, default) = match bind.kind() {
                "shorthand_property_identifier_pattern" => (Some(bind), None),
                "object_assignment_pattern" => (field(bind, "left"), field(bind, "right")),
                "pair_pattern" => {
                    let value = field(bind, "value");
                    if let Some(assignment) = value.filter(|v| v.kind() == "assignment_pattern") {
                        (field(assignment, "left"), field(assignment, "right"))
                    } else {
                        (value, None)
                    }
                }
                _ => (None, None),
            };
            let Some(name_node) = name_node.filter(|n| {
                matches!(
                    n.kind(),
                    "identifier" | "shorthand_property_identifier_pattern"
                )
            }) else {
                continue;
            };
            let name = file.text(name_node);
            let public_name = if bind.kind() == "pair_pattern" {
                let Some(key) = field(bind, "key").and_then(|key| render::object_key(file, key))
                else {
                    continue;
                };
                if key != name {
                    public_names.insert(name.to_owned(), key.clone());
                }
                key
            } else {
                name.to_owned()
            };
            let prop = props.iter().find(|p| p.name == public_name);
            let mut ty = prop.map(|p| p.ty.clone()).unwrap_or_else(unknown);
            if public_name == "children"
                && matches!(ty, m::TypeRef::Unknown { ref text, .. } if !text.as_deref().is_some_and(|text| text.contains("=>")))
            {
                ty = m::TypeRef::Node;
            }
            out.push(m::Slot {
                id: format!("{id}.{name}"),
                name: name.into(),
                kind: m::SlotKind::Prop,
                ty,
                optional: prop.is_some_and(|p| p.optional) || default.is_some(),
                initial: default.map(|n| default_expr(file, &out, props_object, n)),
                first_visit: None,
                measurement: None,
                source: None,
                origin: m::Origin::Syntax,
                location: file.loc(name_node),
            });
        }
    }
    if let Some(param) = field(f, "parameters").and_then(first)
        && let Some(pattern) = field(param, "pattern").filter(|p| p.kind() == "identifier")
        && let Some(ty) = field(param, "type").map(unwrap_expr)
    {
        for prop in object_type_fields(files, file, ty) {
            let ty = if prop.name == "children"
                && matches!(prop.ty, m::TypeRef::Unknown { ref text, .. } if !text.as_deref().is_some_and(|text| text.contains("=>")))
            {
                m::TypeRef::Node
            } else {
                prop.ty
            };
            out.push(m::Slot {
                id: format!("{id}.{}", prop.name),
                name: prop.name.clone(),
                kind: m::SlotKind::Prop,
                ty,
                optional: prop.optional,
                initial: None,
                first_visit: None,
                measurement: None,
                source: None,
                origin: m::Origin::Syntax,
                location: file.loc(pattern),
            });
        }
    }
    let Some(body) = field(f, "body") else {
        return out;
    };
    let mutated = mutated_locals(file, body);
    for var in children(body)
        .into_iter()
        .filter(|d| matches!(d.kind(), "lexical_declaration" | "variable_declaration"))
        .flat_map(children)
    {
        let (Some(pat), Some(value)) = (field(var, "name"), field(var, "value")) else {
            continue;
        };
        if value.kind() != "call_expression" {
            if pat.kind() == "object_pattern"
                && value.kind() == "identifier"
                && Some(file.text(value)) == props_object
            {
                for (prop, local, default, bind) in destructured_props(file, pat) {
                    let initial = default.map(|n| default_expr(file, &out, props_object, n));
                    let prop_id = format!("{id}.{prop}");
                    if let Some(slot) = out
                        .iter_mut()
                        .find(|slot| slot.kind == m::SlotKind::Prop && slot.name == prop)
                    {
                        if initial.is_some() {
                            slot.initial = initial.clone();
                            slot.optional = true;
                        }
                    } else {
                        out.push(m::Slot {
                            id: prop_id.clone(),
                            name: prop.clone(),
                            kind: m::SlotKind::Prop,
                            ty: unknown(),
                            optional: initial.is_some(),
                            initial: initial.clone(),
                            first_visit: None,
                            measurement: None,
                            source: None,
                            origin: m::Origin::Syntax,
                            location: file.loc(bind),
                        });
                    }
                    if local != prop && !out.iter().any(|slot| slot.name == local) {
                        out.push(m::Slot {
                            id: format!("{id}.{local}"),
                            name: local,
                            kind: m::SlotKind::External,
                            ty: unknown(),
                            optional: true,
                            initial: Some(m::Expr::Slot {
                                slot: prop_id,
                                path: vec![],
                            }),
                            first_visit: None,
                            measurement: None,
                            source: Some(file.text(bind).into()),
                            origin: m::Origin::Syntax,
                            location: file.loc(bind),
                        });
                    }
                }
                continue;
            }
            if pat.kind() == "object_pattern" && value.kind() == "identifier" {
                let source_name = file.text(value);
                if let Some(source_slot) = out.iter().find(|slot| slot.name == source_name).cloned()
                {
                    for (prop, local, default, bind) in destructured_props(file, pat) {
                        let base = m::Expr::Slot {
                            slot: source_slot.id.clone(),
                            path: vec![prop],
                        };
                        let initial = if let Some(default) = default {
                            m::Expr::Conditional {
                                condition: Box::new(m::Expr::Binary {
                                    operator: "===".into(),
                                    left: Box::new(base.clone()),
                                    right: Box::new(m::Expr::Undefined),
                                }),
                                consequent: Box::new(default_expr(
                                    file,
                                    &out,
                                    props_object,
                                    default,
                                )),
                                alternate: Box::new(base),
                            }
                        } else {
                            base
                        };
                        if !out.iter().any(|slot| slot.name == local) {
                            out.push(m::Slot {
                                id: format!("{id}.{local}"),
                                name: local.clone(),
                                kind: m::SlotKind::External,
                                ty: unknown(),
                                optional: true,
                                initial: Some(initial),
                                first_visit: None,
                                measurement: None,
                                source: Some(file.text(bind).into()),
                                origin: m::Origin::Syntax,
                                location: file.loc(bind),
                            });
                        }
                    }
                }
                continue;
            }
            if pat.kind() == "identifier" && jsx_locals::declaration_is_proven_jsx(file, var) {
                continue;
            }
            if pat.kind() == "object_pattern"
                && value.kind() != "identifier"
                && let Some(base) = derived_expr(file, &out, props_object, value, 0)
                    .or_else(|| pure_slot_expr(files, file, &out, value, sample_diagnostics))
            {
                for (prop, local, default, bind) in destructured_props(file, pat) {
                    if out.iter().any(|slot| slot.name == local) {
                        continue;
                    }
                    let indexed = m::Expr::Index {
                        object: Box::new(base.clone()),
                        key: Box::new(m::Expr::Literal { value: prop.into() }),
                    };
                    let initial = if let Some(default) = default {
                        m::Expr::Conditional {
                            condition: Box::new(m::Expr::Binary {
                                operator: "===".into(),
                                left: Box::new(indexed.clone()),
                                right: Box::new(m::Expr::Undefined),
                            }),
                            consequent: Box::new(default_expr(file, &out, props_object, default)),
                            alternate: Box::new(indexed),
                        }
                    } else {
                        indexed
                    };
                    out.push(m::Slot {
                        id: format!("{id}.{local}"),
                        name: local.clone(),
                        kind: m::SlotKind::External,
                        ty: unknown(),
                        optional: true,
                        initial: Some(initial),
                        first_visit: None,
                        measurement: None,
                        source: Some(file.text(bind).into()),
                        origin: m::Origin::Syntax,
                        location: file.loc(bind),
                    });
                }
                continue;
            }
            if pat.kind() == "identifier" {
                let name = file.text(pat);
                if let Some(mutation) = mutated.get(name) {
                    push_unique_diagnostics(
                        sample_diagnostics,
                        vec![m::Diagnostic {
                            code: "unrepresentable-mutation".into(),
                            message: format!(
                                "Local `{name}` is mutated during render and cannot be represented in the source model; affected values remain unresolved."
                            ),
                            location: Some(mutation.clone()),
                        }],
                    );
                    out.push(m::Slot {
                        id: format!("{id}.{name}"),
                        name: name.into(),
                        kind: m::SlotKind::External,
                        ty: unknown(),
                        optional: true,
                        initial: None,
                        first_visit: None,
                        measurement: None,
                        source: Some(file.text(value).into()),
                        origin: m::Origin::Syntax,
                        location: file.loc(var),
                    });
                } else if !matches!(
                    value.kind(),
                    "arrow_function"
                        | "function_expression"
                        | "object"
                        | "array"
                        | "template_string"
                ) {
                    out.push(m::Slot {
                        id: format!("{id}.{name}"),
                        name: name.into(),
                        kind: m::SlotKind::External,
                        ty: unknown(),
                        optional: true,
                        initial: derived_expr(file, &out, props_object, value, 0).or_else(|| {
                            pure_slot_expr(files, file, &out, value, sample_diagnostics)
                        }),
                        first_visit: None,
                        measurement: measurement::evidence(files, file, &out, props_object, value),
                        source: Some(file.text(value).into()),
                        origin: m::Origin::Syntax,
                        location: file.loc(var),
                    });
                }
            }
            continue;
        }
        let call = value;
        let Some(callee) = file.name(call, "function") else {
            continue;
        };
        let function_node = field(call, "function");
        let local = file
            .bindings
            .get(callee)
            .is_some_and(|(module, name)| module == "react" && name == "useState")
            || function_node.is_some_and(|function| {
                function.kind() == "member_expression"
                    && file.name(function, "property") == Some("useState")
                    && field(function, "object").is_some_and(|object| {
                        file.bindings
                            .get(file.text(object))
                            .is_some_and(|(module, _)| module == "react")
                    })
            });
        let query = !local
            && field(call, "function").is_some_and(|function| {
                let text = file.text(function);
                text.ends_with("useQuery")
                    || text.ends_with("useInfiniteQuery")
                    || text.ends_with("useSWR")
                    || returns_query_result(files, file, text)
            });
        if !local && pat.kind() == "object_pattern" {
            let destructured = children(pat)
                .into_iter()
                .filter_map(|bind| match bind.kind() {
                    "shorthand_property_identifier_pattern" => Some(file.text(bind).to_owned()),
                    "pair_pattern" => {
                        field(bind, "key").and_then(|key| render::object_key(file, key))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            let context_initials = context_object_initial(files, file, call, id, &destructured);
            let record_initial = hook_record::initial(files, file, f, call, id, &out);
            let pure_initial = pure_slot_expr(files, file, &out, call, sample_diagnostics);
            for bind in children(pat) {
                let name_node = match bind.kind() {
                    "shorthand_property_identifier_pattern" => Some(bind),
                    "pair_pattern" => field(bind, "value").filter(|value| {
                        matches!(
                            value.kind(),
                            "identifier" | "shorthand_property_identifier_pattern"
                        )
                    }),
                    "object_assignment_pattern" => field(bind, "left").filter(|value| {
                        matches!(
                            value.kind(),
                            "identifier" | "shorthand_property_identifier_pattern"
                        )
                    }),
                    _ => None,
                };
                let Some(name_node) = name_node else { continue };
                let name = file.text(name_node);
                let key = match bind.kind() {
                    "shorthand_property_identifier_pattern" => Some(file.text(bind).to_owned()),
                    "pair_pattern" | "object_assignment_pattern" => field(bind, "key")
                        .and_then(|key| render::object_key(file, key))
                        .or_else(|| Some(name.into())),
                    _ => Some(name.into()),
                };
                let record_field = key.as_deref().and_then(|key| {
                    if let Some(m::Expr::Record { fields, .. }) = &record_initial {
                        fields.get(key).cloned()
                    } else {
                        None
                    }
                });
                out.push(m::Slot {
                    id: format!("{id}.{name}"),
                    name: name.into(),
                    kind: if query {
                        m::SlotKind::Query
                    } else {
                        m::SlotKind::External
                    },
                    ty: unknown(),
                    optional: false,
                    initial: context_initials
                        .get(name)
                        .cloned()
                        .or(record_field)
                        .or_else(|| {
                            key.as_deref().and_then(|key| {
                                pure_initial.as_ref().map(|base| m::Expr::Index {
                                    object: Box::new(base.clone()),
                                    key: Box::new(m::Expr::Literal { value: key.into() }),
                                })
                            })
                        }),
                    first_visit: None,
                    measurement: None,
                    source: Some(file.text(call).into()),
                    origin: m::Origin::Syntax,
                    location: file.loc(name_node),
                });
            }
            continue;
        }
        let binding = if local && pat.kind() == "array_pattern" {
            pat.child(1).filter(|c| c.kind() == "identifier")
        } else if !local && pat.kind() == "identifier" {
            Some(pat)
        } else {
            None
        };
        let Some(bind) = binding else { continue };
        let name = file.text(bind);
        let arg = field(call, "arguments").and_then(first);
        let first_visit = (!local)
            .then(|| external_store::first_visit_expr(files, file, call))
            .flatten();
        let initial = if local {
            Some(
                arg.map(|n| {
                    if let Some(callee_node) = function_node
                        && let Some(value) =
                            initial_media_query::lazy_initializer(file, f, callee_node, n)
                    {
                        return value;
                    }
                    if n.kind() == "arrow_function"
                        && field(n, "parameters").is_some_and(|p| children(p).is_empty())
                        && let Some(value) = field(n, "body")
                            .and_then(|body| provider::initial(files, file, body, &out))
                    {
                        return value;
                    }
                    if matches!(n.kind(), "arrow_function" | "function_expression")
                        && let Some(callee_node) = function_node
                        && let Some(value) = initial_media_query::initializer_expression(
                            file,
                            f,
                            &out,
                            props_object,
                            callee_node,
                            n,
                        )
                    {
                        return value;
                    }
                    if let Some(value) =
                        pure_zero_arg_initializer(files, file, &out, n, sample_diagnostics)
                    {
                        return value;
                    }
                    render::static_literal(file, n)
                        .map(|value| m::Expr::Literal { value })
                        .or_else(|| derived_expr(file, &out, props_object, n, 0))
                        .unwrap_or_else(|| m::Expr::Opaque {
                            text: file.text(n).into(),
                            reads: vec![],
                        })
                })
                .unwrap_or(m::Expr::Undefined),
            )
        } else if let Some(mutation) = mutated.get(name) {
            push_unique_diagnostics(
                sample_diagnostics,
                vec![m::Diagnostic {
                    code: "unrepresentable-mutation".into(),
                    message: format!(
                        "Local `{name}` is mutated during render and cannot be represented in the source model; affected values remain unresolved."
                    ),
                    location: Some(mutation.clone()),
                }],
            );
            None
        } else if file
            .bindings
            .get(callee)
            .is_some_and(|(module, name)| module == "react" && name == "useMemo")
        {
            // A parameterless useMemo callback runs once before the first render completes.
            // Expression bodies keep the historical direct projection; block bodies are
            // admitted only when the bounded pure compiler can account for every statement.
            arg.filter(|callback| {
                callback.kind() == "arrow_function"
                    && field(*callback, "parameters").is_some_and(|p| children(p).is_empty())
            })
            .and_then(|callback| {
                let body = field(callback, "body")?;
                if body.kind() == "statement_block" {
                    pure_zero_arg_initializer(files, file, &out, callback, sample_diagnostics)
                } else {
                    derived_expr(file, &out, props_object, body, 0)
                        .or_else(|| pure_slot_expr(files, file, &out, body, sample_diagnostics))
                }
            })
        } else {
            hook_record::initial(files, file, f, call, id, &out)
                .or_else(|| first_visit_hook_expression(files, file, &out, call))
                .or_else(|| empty_object_values_slice(file, &out, call))
                .or_else(|| pure_slot_expr(files, file, &out, call, sample_diagnostics))
                .or_else(|| compiled_display::hook(files, file, call))
                .or_else(|| {
                    measurement::measurement_call_expr(files, file, call, &out, props_object)
                })
                .or_else(|| hook_scalar::initial(files, file, call, 0))
                .or_else(|| derived_expr(file, &out, props_object, call, 0))
                .or_else(|| provider::consumer(files, file, call, &out))
        };
        let sample = query
            .then(|| query_samples::for_call(files, file, f, call))
            .flatten();
        let (initial, origin) = if let Some(sample) = sample {
            sample_diagnostics.push(m::Diagnostic {
                code: "static-query-sample".into(),
                message: sample.evidence,
                location: Some(file.loc(call)),
            });
            (
                Some(m::Expr::Literal {
                    value: sample.value,
                }),
                m::Origin::Inferred,
            )
        } else {
            (initial, m::Origin::Syntax)
        };
        let mut ty = type_ref(files, file, field(var, "type"));
        if local {
            ty = if let Some(t) = field(call, "type_arguments").and_then(first) {
                type_ref(files, file, Some(t))
            } else if matches!(
                initial,
                Some(m::Expr::ViewportMatches { .. } | m::Expr::ViewportMedia { .. })
            ) {
                m::TypeRef::Boolean
            } else if matches!(
                initial,
                Some(m::Expr::ViewportWidth | m::Expr::ViewportHeight)
            ) {
                m::TypeRef::Number
            } else {
                match arg.and_then(|n| literal(file, n)) {
                    Some(Value::Bool(_)) => m::TypeRef::Boolean,
                    Some(Value::String(_)) => m::TypeRef::String,
                    Some(Value::Number(_)) => m::TypeRef::Number,
                    _ => unknown(),
                }
            };
        } else if field(var, "type").is_none()
            && let Some((target, name)) = symbol(files, file, callee)
            && let Some(decl) = target.declarations().into_iter().find(|n| {
                matches!(n.kind(), "function_signature" | "function_declaration")
                    && target.name(*n, "name") == Some(name)
            })
        {
            ty = type_ref(files, target, field(decl, "return_type"));
        }
        out.push(m::Slot {
            id: format!("{id}.{name}"),
            name: name.into(),
            kind: if local {
                m::SlotKind::Local
            } else if query {
                m::SlotKind::Query
            } else {
                m::SlotKind::External
            },
            ty,
            optional: false,
            initial,
            first_visit,
            measurement: measurement::evidence(files, file, &out, props_object, call),
            source: (!local).then(|| file.text(call).into()),
            origin,
            location: file.loc(var),
        });
    }
    out.extend(module_state::render_call_slots(files, file, f, id));
    apply_url_query_comparisons(file, body, id, &mut out);
    let mut seen = std::collections::BTreeSet::new();
    out.retain(|slot| seen.insert((slot.id.clone(), slot.name.clone())));
    out
}

fn first_visit_hook_expression(
    files: &Files,
    file: &File,
    slots: &[m::Slot],
    node: Ast<'_>,
) -> Option<m::Expr> {
    if node.kind() != "call_expression" {
        return None;
    }
    let function = field(node, "function")?;
    if function.kind() != "identifier" {
        return None;
    }
    let name = file.text(function);
    let mut chars = name.chars();
    if chars.next() != Some('u')
        || chars.next() != Some('s')
        || chars.next() != Some('e')
        || !chars.next().is_some_and(|next| next.is_ascii_uppercase())
    {
        return None;
    }
    let names = slots
        .iter()
        .map(|slot| {
            (
                slot.name.clone(),
                m::Expr::Slot {
                    slot: slot.id.clone(),
                    path: vec![],
                },
            )
        })
        .collect();
    let mut compiler = pure::Compiler::new_first_visit_hook(
        files,
        Some(pure::HostScope {
            path: file.path.clone(),
            names,
        }),
    );
    compiler.compile_render_call(file, node)
}

fn pure_zero_arg_initializer(
    files: &Files,
    file: &File,
    slots: &[m::Slot],
    node: Ast<'_>,
    diagnostics: &mut Vec<m::Diagnostic>,
) -> Option<m::Expr> {
    if !matches!(
        node.kind(),
        "arrow_function" | "function_expression" | "identifier"
    ) || (!matches!(node.kind(), "identifier")
        && field(node, "parameters").is_none_or(|parameters| !children(parameters).is_empty()))
    {
        return None;
    }
    let names = slots
        .iter()
        .map(|slot| {
            (
                slot.name.clone(),
                m::Expr::Slot {
                    slot: slot.id.clone(),
                    path: vec![],
                },
            )
        })
        .collect();
    let mut compiler = pure::Compiler::new(
        files,
        Some(pure::HostScope {
            path: file.path.clone(),
            names,
        }),
    );
    let function = compiler.compile_state_initializer_reference(file, node);
    push_unique_diagnostics(diagnostics, compiler.take_diagnostics());
    let function = function?;
    Some(m::Expr::Call {
        callee: Box::new(function),
        arguments: vec![],
    })
}

fn props_object_name<'a>(file: &'a File, f: Ast<'_>) -> Option<&'a str> {
    let param = field(f, "parameters").and_then(first)?;
    field(param, "pattern")
        .filter(|pattern| pattern.kind() == "identifier")
        .map(|pattern| file.text(pattern))
}

fn return_expression(statement: Ast<'_>) -> Option<Ast<'_>> {
    if statement.kind() != "return_statement" {
        return None;
    }
    first(statement).map(unwrap_expr)
}

fn conditional_return(statement: Ast<'_>) -> Option<(Ast<'_>, Ast<'_>)> {
    if statement.kind() != "if_statement" || field(statement, "alternative").is_some() {
        return None;
    }
    let condition = field(statement, "condition")?;
    let consequence = field(statement, "consequence")?;
    if consequence.kind() == "return_statement"
        || consequence.kind() == "statement_block" && contains_return(consequence)
    {
        return Some((condition, consequence));
    }
    None
}

fn condition_shape<'a>(
    file: &'a File,
    condition: Ast<'a>,
) -> (
    Ast<'a>,
    m::Match,
    Option<Ast<'a>>,
    Option<Ast<'a>>,
    Option<&'a str>,
) {
    let condition = unwrap_expr(condition);
    if condition.kind() == "binary_expression" {
        let operator = file.name(condition, "operator");
        if matches!(operator, Some("&&" | "||")) {
            return (
                condition,
                m::Match::Truthy(true),
                field(condition, "left"),
                field(condition, "right"),
                operator,
            );
        }
        if operator == Some("===")
            && let (Some(left), Some(value)) = (
                field(condition, "left"),
                field(condition, "right").and_then(|right| literal(file, right)),
            )
        {
            return (left, m::Match::Equals(value), None, None, None);
        }
    }
    if condition.kind() == "unary_expression"
        && file.name(condition, "operator") == Some("!")
        && let Some(argument) = field(condition, "argument")
    {
        return (argument, m::Match::Truthy(false), None, None, None);
    }
    (condition, m::Match::Truthy(true), None, None, None)
}

fn conditional_node(
    cx: &mut render::Context<'_>,
    condition: Ast<'_>,
    yes: m::Node,
    otherwise: m::Node,
    id: String,
) -> m::Node {
    let location = cx.file.loc(condition);
    let (on, when, _left, _right, _operator) = condition_shape(cx.file, condition);
    let (truthy, fallback) = (yes, otherwise);
    m::Node::Branch(m::Branch {
        id,
        on: cx.expr(on),
        arms: vec![
            m::Arm {
                when,
                children: vec![truthy],
            },
            m::Arm {
                when: m::Match::Otherwise,
                children: vec![fallback],
            },
        ],
        location,
    })
}

fn consequence_node(
    cx: &mut render::Context<'_>,
    consequence: Ast<'_>,
    id: String,
) -> Option<m::Node> {
    if consequence.kind() == "return_statement" {
        return return_expression(consequence).map(|content| cx.node(content, id));
    }
    if consequence.kind() == "statement_block" {
        return statements_root(cx, children(consequence), id);
    }
    None
}

fn contains_return(node: Ast<'_>) -> bool {
    node.kind() == "return_statement"
        || !matches!(
            node.kind(),
            "arrow_function" | "function_expression" | "function_declaration" | "method_definition"
        ) && children(node).into_iter().any(contains_return)
}

fn statements_root(
    cx: &mut render::Context<'_>,
    statements: Vec<Ast<'_>>,
    id: String,
) -> Option<m::Node> {
    let mut conditional = Vec::new();
    let mut final_return = None;
    for statement in &statements {
        match statement.kind() {
            "lexical_declaration"
            | "variable_declaration"
            | "expression_statement"
            | "function_declaration" => {}
            "return_statement" => {
                if final_return.is_some() {
                    return None;
                }
                final_return = return_expression(*statement);
            }
            "if_statement" if final_return.is_none() => {
                if let Some(early) = conditional_return(*statement) {
                    conditional.push(early);
                } else if contains_return(*statement) {
                    return None;
                }
            }
            "switch_statement" if final_return.is_none() && conditional.is_empty() => {
                return switch_root(cx, *statement, id);
            }
            _ => return None,
        }
    }
    let final_return = final_return?;
    // Only collapse multiple returns when every arm returns the same lexical JSX
    // constant. A nested block with other statements could shadow the identifier.
    if final_return.kind() == "identifier"
        && let Some(value) =
            render::enclosing_const(cx.file, final_return, cx.file.text(final_return))
        && matches!(value.kind(), "jsx_element" | "jsx_self_closing_element")
        && conditional.iter().all(|(_, consequence)| {
            let statement = if consequence.kind() == "statement_block" {
                let body = children(*consequence);
                if body.len() != 1 {
                    return false;
                }
                body[0]
            } else {
                *consequence
            };
            return_expression(statement).is_some_and(|expr| {
                expr.kind() == "identifier"
                    && cx.file.text(expr) == cx.file.text(final_return)
                    && value.end_byte() < expr.start_byte()
            })
        })
    {
        return Some(cx.node(value, id));
    }

    let final_id = if conditional.is_empty() {
        id.clone()
    } else {
        format!("{id}.final")
    };
    let mut root = cx.node(final_return, final_id);
    for (index, (condition, consequence)) in conditional.iter().rev().enumerate() {
        let branch_id = format!("{id}.return{index}");
        let yes = consequence_node(cx, *consequence, format!("{branch_id}.content"))?;
        root = conditional_node(cx, *condition, yes, root, branch_id);
    }
    Some(root)
}

fn switch_root(cx: &mut render::Context<'_>, statement: Ast<'_>, id: String) -> Option<m::Node> {
    let value = crate::syntax::field(statement, "value")?;
    let body = crate::syntax::field(statement, "body")?;
    let discriminant = cx.expr(value);
    let mut cases = Vec::new();
    let mut fallback = Vec::new();
    for case in children(body) {
        if case.kind() == "switch_default" {
            fallback = vec![statements_root(
                cx,
                children(case),
                format!("{id}.default"),
            )?];
        } else if case.kind() == "switch_case" {
            let case_value = crate::syntax::field(case, "value")?;
            let statements = children(case)
                .into_iter()
                .filter(|child| *child != case_value)
                .collect();
            let content = statements_root(cx, statements, format!("{id}.case{}", cases.len()))?;
            cases.push((case_value, content));
        }
    }
    let mut otherwise = m::Node::Fragment(m::Fragment {
        provides: None,
        children: fallback,
        id: format!("{id}.otherwise"),
        location: cx.file.loc(statement),
    });
    let count = cases.len();
    for (index, (case_value, content)) in cases.into_iter().rev().enumerate() {
        otherwise = m::Node::Branch(m::Branch {
            id: format!("{id}.switch{}", count - index - 1),
            on: m::Expr::Binary {
                operator: "===".into(),
                left: Box::new(discriminant.clone()),
                right: Box::new(cx.expr(case_value)),
            },
            arms: vec![
                m::Arm {
                    when: m::Match::Truthy(true),
                    children: vec![content],
                },
                m::Arm {
                    when: m::Match::Otherwise,
                    children: vec![otherwise],
                },
            ],
            location: cx.file.loc(case_value),
        });
    }
    Some(otherwise)
}

fn component_root(cx: &mut render::Context<'_>, f: Ast<'_>, id: String) -> m::Node {
    if f.kind() == "method_definition" {
        let body = field(f, "body").filter(|body| body.kind() == "statement_block");
        return body
            .and_then(|body| statements_root(cx, children(body), id.clone()))
            .or_else(|| crate::returned(f).map(|n| cx.node(n, id.clone())))
            .unwrap_or_else(|| {
                m::Node::Placeholder(m::Placeholder {
                    id,
                    reason: "Unsupported component body".into(),
                    subject: None,
                    location: cx.file.loc(f),
                })
            });
    }
    let Some(body) = field(f, "body") else {
        return m::Node::Placeholder(m::Placeholder {
            id,
            reason: "Unsupported component body".into(),
            subject: None,
            location: cx.file.loc(f),
        });
    };
    if body.kind() != "statement_block" {
        return cx.node(unwrap_expr(body), id);
    }
    statements_root(cx, children(body), id.clone()).unwrap_or_else(|| {
        crate::returned(f)
            .map(|n| cx.node(n, id.clone()))
            .unwrap_or_else(|| {
                m::Node::Placeholder(m::Placeholder {
                    id,
                    reason: "Unsupported component body".into(),
                    subject: None,
                    location: cx.file.loc(f),
                })
            })
    })
}

fn stylesheet_order(files: &Files, entry: &str) -> Vec<String> {
    fn visit(
        files: &Files,
        path: &str,
        active: &mut std::collections::BTreeSet<String>,
        seen: &mut std::collections::BTreeSet<String>,
        out: &mut Vec<String>,
    ) {
        if !active.insert(path.to_owned()) {
            return;
        }
        if seen.insert(path.to_owned())
            && let Some(file) = files.get(path)
        {
            for import in &file.ordered_imports {
                visit(files, import, active, seen, out);
            }
            if path.ends_with(".css") && !out.iter().any(|item| item == path) {
                out.push(path.to_owned());
            }
        }
        active.remove(path);
    }
    let mut out = Vec::new();
    visit(
        files,
        entry,
        &mut std::collections::BTreeSet::new(),
        &mut std::collections::BTreeSet::new(),
        &mut out,
    );
    out
}

/// Immutable literal bindings visible to a straightforward component body. This is deliberately
/// narrower than JavaScript scope: only module constants and constants directly preceding the
/// component return participate, so nested shadowing cannot make an unrelated value look proven.
fn env_literal(file: &File, node: Ast<'_>, slots: &[m::Slot]) -> Option<Value> {
    let node = crate::syntax::unwrap_expr(node);
    if let Some(value) = render::static_literal(file, node) {
        return Some(value);
    }
    if node.kind() == "identifier" {
        return slots
            .iter()
            .find(|slot| slot.name == file.text(node))
            .and_then(|slot| slot.initial.as_ref())
            .and_then(|expr| match expr {
                m::Expr::Literal { value } => Some(value.clone()),
                _ => None,
            });
    }
    if node.kind() == "ternary_expression" {
        let condition = env_literal(file, crate::syntax::field(node, "condition")?, slots)?;
        let truthy = match condition {
            Value::Null => false,
            Value::Bool(value) => value,
            Value::Number(value) => value.as_f64().is_some_and(|v| v != 0.),
            Value::String(value) => !value.is_empty(),
            Value::Array(_) | Value::Object(_) => true,
        };
        return env_literal(
            file,
            crate::syntax::field(node, if truthy { "consequence" } else { "alternative" })?,
            slots,
        );
    }
    None
}

fn constant_env(file: &File, function: Ast<'_>, slots: &[m::Slot]) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    for node in children(file.tree.root_node()) {
        let declarators: Vec<_> = if node.kind() == "export_statement" {
            field(node, "declaration").into_iter().collect()
        } else {
            vec![node]
        };
        for declaration in declarators {
            if matches!(
                declaration.kind(),
                "lexical_declaration" | "variable_declaration"
            ) {
                for declarator in children(declaration) {
                    if file.text(declaration).trim_start().starts_with("const")
                        && let Some(name_node) =
                            field(declarator, "name").filter(|n| n.kind() == "identifier")
                        && let Some(value) = field(declarator, "value")
                            .and_then(|value| env_literal(file, value, slots))
                    {
                        out.insert(file.text(name_node).into(), value);
                    }
                }
            }
        }
    }
    if let Some(body) = field(function, "body").filter(|body| body.kind() == "statement_block") {
        let mutated = mutated_locals(file, body);
        for statement in children(body) {
            if statement.kind() == "return_statement" {
                break;
            }
            if matches!(
                statement.kind(),
                "lexical_declaration" | "variable_declaration"
            ) {
                for declarator in children(statement) {
                    if file.text(statement).trim_start().starts_with("const")
                        && let Some(name_node) =
                            field(declarator, "name").filter(|n| n.kind() == "identifier")
                        && !mutated.contains_key(file.text(name_node))
                        && let Some(value) = field(declarator, "value")
                            .and_then(|value| env_literal(file, value, slots))
                    {
                        out.insert(file.text(name_node).into(), value);
                    }
                }
            }
        }
    }
    out
}

fn object_property_nodes<'a>(file: &File, object: Ast<'a>) -> Vec<(String, Ast<'a>)> {
    if unwrap_expr(object).kind() != "object" {
        return Vec::new();
    }
    children(unwrap_expr(object))
        .into_iter()
        .filter_map(|child| {
            if child.kind() == "shorthand_property_identifier" {
                return Some((file.text(child).into(), child));
            }
            if child.kind() != "pair" {
                return None;
            }
            let key = field(child, "key").and_then(|key| render::object_key(file, key))?;
            Some((key, field(child, "value")?))
        })
        .collect()
}

fn find_value_declarator<'a>(file: &File, root: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if node.kind() == "variable_declarator"
            && field(node, "name").is_some_and(|n| n.kind() == "identifier" && file.text(n) == name)
        {
            return Some(node);
        }
        pending.extend(children(node));
    }
    None
}

fn static_value_node<'a>(
    files: &'a Files,
    file: &'a File,
    node: Ast<'a>,
    depth: usize,
) -> Option<(&'a File, Ast<'a>)> {
    if depth > 8 {
        return None;
    }
    let node = unwrap_expr(node);
    if !matches!(node.kind(), "identifier" | "shorthand_property_identifier") {
        return Some((file, node));
    }
    let name = file.text(node);
    if let Some(declarator) = find_value_declarator(file, file.tree.root_node(), name)
        && let Some(value) = field(declarator, "value")
    {
        return static_value_node(files, file, value, depth + 1);
    }
    let (target, export) = symbol(files, file, name)?;
    let declarator = find_value_declarator(target, target.tree.root_node(), export)?;
    static_value_node(files, target, field(declarator, "value")?, depth + 1)
}

fn binding_names(file: &File, pattern: Option<Ast<'_>>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut pending = pattern.into_iter().collect::<Vec<_>>();
    while let Some(node) = pending.pop() {
        match node.kind() {
            "identifier" | "shorthand_property_identifier_pattern" => {
                out.insert(file.text(node).to_owned());
            }
            "pair_pattern" => {
                if let Some(value) = field(node, "value") {
                    pending.push(value);
                }
            }
            _ => pending.extend(children(node)),
        }
    }
    out
}

#[derive(Clone, Copy)]
struct TableStyleInputs<'a> {
    modules: &'a style::modules::Modules,
    stylesheet_needs_build: bool,
    built: Option<&'a style::built::Sheet<'a>>,
    sources: &'a [style::built::Sheet<'a>],
}

fn lower_table_template(
    files: &Files,
    file: &File,
    function: Ast<'_>,
    id: String,
    signatures: &BTreeMap<String, Vec<m::Slot>>,
    styles: TableStyleInputs<'_>,
    model: &mut m::SourceModel,
) -> Option<Value> {
    let parameter = field(function, "parameter").or_else(|| field(function, "parameters"));
    let mut cx = render::Context {
        catalog_preview: None,
        message_catalog: None,
        file,
        component: Some(function),
        files,
        slots: &[],
        props_object: None,
        class_render: false,
        stylesheet_needs_build: styles.stylesheet_needs_build,
        built: styles.built,
        sources: styles.sources,
        modules: styles.modules.bindings(file, function),
        signatures,
        items: vec![],
        item_types: BTreeMap::new(),
        table_template: true,
        bindings: vec![binding_names(file, parameter)],
        constants: BTreeMap::new(),
        jsx_const_uses: Vec::new(),
        model,
        pending_diagnostics: std::cell::RefCell::new(Vec::new()),
        registry: None,
        use_render_rule: None,
    };
    let rendered = serde_json::to_value(cx.render_function(function, id)).ok();
    let pending = cx.pending_diagnostics.into_inner();
    push_unique_diagnostics(&mut model.diagnostics, pending);
    rendered
}

fn table_diagnostic(model: &mut m::SourceModel, code: &str, message: &str, location: m::Location) {
    let diagnostic = m::Diagnostic {
        code: code.into(),
        message: message.into(),
        location: Some(location),
    };
    if !model.diagnostics.contains(&diagnostic) {
        model.diagnostics.push(diagnostic);
    }
}

fn materialize_tanstack_tables(
    files: &Files,
    model: &mut m::SourceModel,
    signatures: &BTreeMap<String, Vec<m::Slot>>,
    binding_signatures: &BTreeMap<String, Vec<m::Slot>>,
    styles: TableStyleInputs<'_>,
) {
    let TableStyleInputs {
        modules,
        stylesheet_needs_build,
        built,
        sources,
    } = styles;
    for component_index in 0..model.components.len() {
        let component = model.components[component_index].clone();
        for slot_index in 0..component.slots.len() {
            let slot = component.slots[slot_index].clone();
            if !matches!(slot.kind, m::SlotKind::Local | m::SlotKind::External)
                || !slot.source.as_deref().is_some_and(|source| {
                    source.contains("useTable") || source.contains("useReactTable")
                })
            {
                continue;
            }
            let Some(file) = files.get(&slot.location.file) else {
                continue;
            };
            let Some(declarator) = find_value_declarator(file, file.tree.root_node(), &slot.name)
            else {
                table_diagnostic(
                    model,
                    "unsupported-table-factory",
                    "table factory binding could not be reread; table data remains unknown",
                    slot.location.clone(),
                );
                continue;
            };
            let Some(call) = field(declarator, "value").map(unwrap_expr) else {
                table_diagnostic(
                    model,
                    "unsupported-table-factory",
                    "table factory binding has no readable call; table data remains unknown",
                    slot.location.clone(),
                );
                continue;
            };
            if call.kind() != "call_expression" {
                table_diagnostic(
                    model,
                    "unsupported-table-factory",
                    "table factory binding is not a call; table data remains unknown",
                    slot.location.clone(),
                );
                continue;
            }
            let Some(options) = field(call, "arguments").and_then(first).map(unwrap_expr) else {
                table_diagnostic(
                    model,
                    "missing-table-input",
                    "table factory call is missing its options object; table data remains unknown",
                    slot.location.clone(),
                );
                continue;
            };
            if options.kind() != "object" {
                table_diagnostic(
                    model,
                    "missing-table-input",
                    "table factory options are not a static object; table data remains unknown",
                    slot.location.clone(),
                );
                continue;
            }
            let properties = object_property_nodes(file, options)
                .into_iter()
                .collect::<BTreeMap<_, _>>();
            let Some(data_node) = properties.get("data").copied() else {
                table_diagnostic(
                    model,
                    "missing-table-input",
                    "table factory options are missing data; rows stay unknown",
                    slot.location.clone(),
                );
                continue;
            };
            let Some(columns_node) = properties.get("columns").copied() else {
                table_diagnostic(
                    model,
                    "missing-table-input",
                    "table factory options are missing columns; headers and cells stay unknown",
                    slot.location.clone(),
                );
                continue;
            };
            let component_function = file
                .functions()
                .into_iter()
                .find(|(name, _)| *name == component.name)
                .map(|(_, function)| function);
            let Some(component_function) = component_function else {
                continue;
            };
            let local_slots = binding_signatures
                .get(&component.id)
                .unwrap_or(&component.slots);
            let owner = render::Context {
                catalog_preview: None,
                message_catalog: None,
                file,
                component: Some(component_function),
                files,
                slots: local_slots,
                props_object: props_object_name(file, component_function),
                class_render: component_function.kind() == "method_definition",
                stylesheet_needs_build,
                built,
                sources,
                modules: modules.bindings(file, component_function),
                signatures,
                items: vec![],
                item_types: BTreeMap::new(),
                table_template: false,
                bindings: vec![],
                constants: constant_env(file, component_function, local_slots),
                jsx_const_uses: Vec::new(),
                model,
                pending_diagnostics: std::cell::RefCell::new(Vec::new()),
                registry: None,
                use_render_rule: None,
            };
            let data = owner.expr(data_node);
            let unknown_data = matches!(data, m::Expr::Opaque { .. });
            let mut state = BTreeMap::new();
            for key in [
                "sorting",
                "columnFilters",
                "columnVisibility",
                "rowSelection",
                "pagination",
            ] {
                if let Some(node) = properties
                    .get("state")
                    .and_then(|v| {
                        object_property_nodes(file, *v)
                            .into_iter()
                            .find(|(name, _)| name == key)
                    })
                    .map(|(_, node)| node)
                    .or_else(|| {
                        properties
                            .get("initialState")
                            .and_then(|v| {
                                object_property_nodes(file, *v)
                                    .into_iter()
                                    .find(|(name, _)| name == key)
                            })
                            .map(|(_, node)| node)
                    })
                {
                    state.insert(key.into(), owner.expr(node));
                }
            }
            let row_id_path = properties.get("getRowId").and_then(|node| {
                let text = file.text(*node);
                let body = text
                    .rsplit("=>")
                    .next()?
                    .trim()
                    .trim_start_matches("row.")
                    .trim();
                (!body.is_empty()
                    && body
                        .chars()
                        .all(|c| c.is_alphanumeric() || c == '_' || c == '.'))
                .then(|| body.split('.').map(str::to_owned).collect::<Vec<_>>())
            });
            // A projected column array stays bound to its input slot rather than
            // being replaced with synthetic static columns.
            if columns_node.kind() == "identifier"
                && let Some(columns) = component
                    .slots
                    .iter()
                    .find(|s| s.name == file.text(columns_node))
                && matches!(columns.initial, Some(m::Expr::Project { .. }))
            {
                let table = BTreeMap::from([
                    ("$duiTable".into(), m::Expr::Literal { value: 1.into() }),
                    ("data".into(), data),
                    ("columns".into(), owner.expr(columns_node)),
                    ("state".into(), m::Expr::Object { properties: state }),
                ]);
                model.components[component_index].slots[slot_index].initial =
                    Some(m::Expr::Object { properties: table });
                continue;
            }
            let Some((columns_file, columns_array)) =
                static_value_node(files, file, columns_node, 0)
            else {
                table_diagnostic(
                    model,
                    "unknown-table-columns",
                    "table columns are not statically readable; headers and cells stay unknown",
                    slot.location.clone(),
                );
                continue;
            };
            if unwrap_expr(columns_array).kind() != "array" {
                table_diagnostic(
                    model,
                    "unknown-table-columns",
                    "table columns are not an array; headers and cells stay unknown",
                    slot.location.clone(),
                );
                continue;
            }
            let mut columns = Vec::new();
            for (column_index, column_node) in
                children(unwrap_expr(columns_array)).into_iter().enumerate()
            {
                if unwrap_expr(column_node).kind() != "object" {
                    continue;
                }
                let column_properties =
                    object_property_nodes(columns_file, unwrap_expr(column_node))
                        .into_iter()
                        .collect::<BTreeMap<_, _>>();
                let literal_string = |node: Option<&Ast<'_>>| {
                    node.and_then(|node| literal(columns_file, unwrap_expr(*node)))
                        .and_then(|value| value.as_str().map(str::to_owned))
                };
                let accessor_key = literal_string(column_properties.get("accessorKey"));
                let id = literal_string(column_properties.get("id"))
                    .or_else(|| accessor_key.clone())
                    .unwrap_or_else(|| column_index.to_string());
                let mut column = serde_json::Map::new();
                column.insert("id".into(), id.clone().into());
                if let Some(accessor) = accessor_key.clone() {
                    column.insert("accessorKey".into(), accessor.into());
                }
                if let Some(node) = column_properties.get("enableSorting")
                    && let Some(value) = literal(columns_file, *node)
                {
                    column.insert("enableSorting".into(), value);
                }
                for (property, target) in [("header", "headerNode"), ("cell", "cellNode")] {
                    let Some(node) = column_properties.get(property).copied() else {
                        continue;
                    };
                    let node = unwrap_expr(node);
                    if let Some(value) = literal(columns_file, node)
                        .and_then(|value| value.as_str().map(str::to_owned))
                    {
                        column.insert(property.into(), value.clone().into());
                        let location = columns_file.loc(node);
                        let template = m::Node::RenderFunction(m::RenderFunction {
                            id: format!("{}.{}.{}", slot.id, id, property),
                            parameters: vec![],
                            children: vec![m::Node::Text(m::Text {
                                id: format!("{}.{}.{}.0", slot.id, id, property),
                                parts: vec![m::Expr::Literal {
                                    value: value.into(),
                                }],
                                location: location.clone(),
                            })],
                            location,
                        });
                        if let Ok(template) = serde_json::to_value(template) {
                            column.insert(target.into(), template);
                        }
                    } else if matches!(node.kind(), "arrow_function" | "function_expression")
                        && let Some(template) = lower_table_template(
                            files,
                            columns_file,
                            node,
                            format!("{}.{}.{}", slot.id, id, property),
                            signatures,
                            styles,
                            owner.model,
                        )
                    {
                        column.insert(target.into(), template);
                    }
                }
                if !column.contains_key("cellNode")
                    && let Some(accessor) = accessor_key
                {
                    let location = columns_file.loc(unwrap_expr(column_node));
                    let mut row_path = vec!["original".into()];
                    row_path.extend(accessor.split('.').map(str::to_owned));
                    let template = m::Node::RenderFunction(m::RenderFunction {
                        id: format!("{}.{}.cell", slot.id, id),
                        parameters: vec![m::BindingPattern::Object {
                            properties: BTreeMap::from([("row".into(), "row".into())]),
                            rest: None,
                            defaults: BTreeMap::new(),
                            unsupported_defaults: Default::default(),
                        }],
                        children: vec![m::Node::Text(m::Text {
                            id: format!("{}.{}.cell.0", slot.id, id),
                            parts: vec![m::Expr::Binding {
                                name: "row".into(),
                                path: row_path,
                            }],
                            location: location.clone(),
                        })],
                        location,
                    });
                    if let Ok(template) = serde_json::to_value(template) {
                        column.insert("cellNode".into(), template);
                    }
                }
                columns.push(Value::Object(column));
            }
            if columns.is_empty() {
                table_diagnostic(
                    model,
                    "missing-table-columns",
                    "table columns are empty; headers and cells stay unknown",
                    slot.location.clone(),
                );
                continue;
            }
            let mut table = BTreeMap::new();
            table.insert("$duiTable".into(), m::Expr::Literal { value: 1.into() });
            table.insert("data".into(), data);
            table.insert(
                "columns".into(),
                m::Expr::Literal {
                    value: columns.into(),
                },
            );
            table.insert("state".into(), m::Expr::Object { properties: state });
            if let Some(path) = row_id_path {
                table.insert("rowIdPath".into(), m::Expr::Literal { value: path.into() });
            }
            if unknown_data {
                table_diagnostic(
                    model,
                    "unknown-table-data",
                    "table rows use an opaque data expression; rows stay unknown unless explicit source input supplies them",
                    slot.location.clone(),
                );
            }
            model.components[component_index].slots[slot_index].initial =
                Some(m::Expr::Object { properties: table });
        }
    }
}

fn discover_built_css(project: &Path) -> Option<built_css::BuiltCssInput> {
    built_css::discover(project)
}

fn discover_built_css_for_cache(
    project: &Path,
    cache: &ParseCache,
) -> Option<built_css::BuiltCssInput> {
    if let Some(member) = cache.member() {
        let member = member.strip_prefix(project).ok()?;
        let mut discovered = discover_built_css(&project.join(member))?;
        for file in &mut discovered.files {
            file.path = member.join(&file.path);
        }
        for proof in &mut discovered.stylesheet_containers {
            proof.stylesheet = member.join(&proof.stylesheet);
            proof.artifact = member.join(&proof.artifact);
        }
        return Some(discovered);
    }
    discover_built_css(project)
}

pub fn extract(project: &Path, entry: &Path) -> Result<m::SourceModel, String> {
    let built = discover_built_css(project);
    extract_with_css_input(project, entry, built.as_ref())
}

pub fn extract_with_oracle<'a>(
    project: &Path,
    entry: &Path,
    oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
) -> Result<m::SourceModel, String> {
    let built = discover_built_css(project);
    let mut cache = ParseCache::default();
    extract_in_context_impl(
        project,
        entry,
        built.as_ref(),
        None,
        None,
        &mut cache,
        true,
        oracle,
        &[],
        false,
    )
    .map(|(model, _, _)| model)
}

pub fn extract_with_css(
    project: &Path,
    entry: &Path,
    built_css: Option<&Path>,
) -> Result<m::SourceModel, String> {
    extract_at_width(project, entry, built_css, None)
}

fn extract_with_css_input(
    project: &Path,
    entry: &Path,
    built_css: Option<&built_css::BuiltCssInput>,
) -> Result<m::SourceModel, String> {
    extract_at_width_input(project, entry, built_css, None)
}

pub fn extract_at_width(
    project: &Path,
    entry: &Path,
    built_css: Option<&Path>,
    width: Option<u32>,
) -> Result<m::SourceModel, String> {
    extract_in_context(project, entry, built_css, width, None)
}

fn extract_at_width_input(
    project: &Path,
    entry: &Path,
    built_css: Option<&built_css::BuiltCssInput>,
    width: Option<u32>,
) -> Result<m::SourceModel, String> {
    extract_in_context_input(project, entry, built_css, width, None)
}

pub fn extract_in_context(
    project: &Path,
    entry: &Path,
    built_css: Option<&Path>,
    width: Option<u32>,
    root_attribute: Option<(&str, &str)>,
) -> Result<m::SourceModel, String> {
    let input = built_css.map(built_css::BuiltCssInput::single);
    extract_in_context_input(project, entry, input.as_ref(), width, root_attribute)
}

pub fn extract_in_context_with_oracle<'a>(
    project: &Path,
    entry: &Path,
    built_css: Option<&Path>,
    width: Option<u32>,
    root_attribute: Option<(&str, &str)>,
    oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
) -> Result<m::SourceModel, String> {
    let input = built_css.map(built_css::BuiltCssInput::single);
    let mut cache = ParseCache::default();
    extract_in_context_impl(
        project,
        entry,
        input.as_ref(),
        width,
        root_attribute,
        &mut cache,
        true,
        oracle,
        &[],
        false,
    )
    .map(|(model, _, _)| model)
}

fn extract_in_context_input(
    project: &Path,
    entry: &Path,
    built_css: Option<&built_css::BuiltCssInput>,
    width: Option<u32>,
    root_attribute: Option<(&str, &str)>,
) -> Result<m::SourceModel, String> {
    let mut cache = ParseCache::default();
    extract_in_context_impl(
        project,
        entry,
        built_css,
        width,
        root_attribute,
        &mut cache,
        true,
        None,
        &[],
        false,
    )
    .map(|(model, _, _)| model)
}

/// Extract with a caller-owned parse cache. Unchanged files reuse their trees; changed files are
/// the only files parsed again. Import declarations are re-read against the filesystem without
/// re-parsing so added and deleted imports stay correct.
pub fn extract_incremental(
    project: &Path,
    entry: &Path,
    cache: &mut ParseCache,
) -> Result<(m::SourceModel, LoadStats), String> {
    let built = discover_built_css_for_cache(project, cache);
    extract_in_context_impl(
        project,
        entry,
        built.as_ref(),
        None,
        None,
        cache,
        true,
        None,
        &[],
        false,
    )
    .map(|(model, stats, _)| (model, stats))
}

/// Extract through a watcher that can prove whether module-resolution structure changed.
///
/// Pass `dependency_structure_changed` when any source file was added or removed, or when a
/// module-resolution configuration file changed. When it is false, unchanged parse trees keep
/// their previously scanned imports; files whose bytes changed are still parsed and scanned again.
pub fn extract_incremental_watched(
    project: &Path,
    entry: &Path,
    cache: &mut ParseCache,
    dependency_structure_changed: bool,
) -> Result<(m::SourceModel, LoadStats), String> {
    extract_incremental_watched_with_oracle(
        project,
        entry,
        cache,
        dependency_structure_changed,
        None,
        &[],
        false,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn extract_incremental_watched_with_oracle<'a>(
    project: &Path,
    entry: &Path,
    cache: &mut ParseCache,
    dependency_structure_changed: bool,
    oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
    changed_files: &[PathBuf],
    invalidate_all: bool,
) -> Result<(m::SourceModel, LoadStats), String> {
    let built = discover_built_css_for_cache(project, cache);
    extract_in_context_impl(
        project,
        entry,
        built.as_ref(),
        None,
        None,
        cache,
        dependency_structure_changed,
        oracle,
        changed_files,
        invalidate_all,
    )
    .map(|(model, stats, _)| (model, stats))
}

#[allow(clippy::too_many_arguments)]
pub fn extract_incremental_watched_with_oracle_and_defaults<'a>(
    project: &Path,
    entry: &Path,
    cache: &mut ParseCache,
    dependency_structure_changed: bool,
    oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
    changed_files: &[PathBuf],
    invalidate_all: bool,
) -> Result<(m::SourceModel, LoadStats, ModuleDefaultExports), String> {
    let built = discover_built_css_for_cache(project, cache);
    extract_in_context_impl(
        project,
        entry,
        built.as_ref(),
        None,
        None,
        cache,
        dependency_structure_changed,
        oracle,
        changed_files,
        invalidate_all,
    )
}

fn timing_enabled() -> bool {
    std::env::var_os("DUI_HOT_TIMING").is_some()
}

fn timing_wall_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis())
}

thread_local! {
    static PHASE_LOG: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// Append extract phase lines to `path` for one measurement. `None` stops recording.
#[doc(hidden)]
pub fn set_extract_phase_log(path: Option<PathBuf>) {
    PHASE_LOG.with(|slot| *slot.borrow_mut() = path);
}

fn log_extract_phase(phase: &str, start: Instant) {
    record_phase(phase, start, true);
}

fn record_phase(phase: &str, start: Instant, emit: bool) {
    let line = format!(
        "{{\"kind\":\"extract-phase\",\"phase\":\"{}\",\"ms\":{:.3},\"wallMs\":{}}}",
        phase,
        start.elapsed().as_secs_f64() * 1000.0,
        timing_wall_ms()
    );
    if emit && timing_enabled() {
        eprintln!("{line}");
    }
    PHASE_LOG.with(|slot| {
        let Some(path) = slot.borrow().clone() else {
            return;
        };
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "{line}");
        }
    });
}

fn log_render_file(path: &str, cached: bool, start: Instant) {
    if timing_enabled() {
        eprintln!(
            "{{\"kind\":\"render-file\",\"path\":\"{}\",\"cached\":{},\"ms\":{:.3},\"wallMs\":{}}}",
            path,
            cached,
            start.elapsed().as_secs_f64() * 1000.0,
            timing_wall_ms()
        );
    }
}

fn hash_part(hasher: &mut Sha256, part: &str) {
    hasher.update(part.len().to_string());
    hasher.update([0]);
    hasher.update(part.as_bytes());
    hasher.update([0]);
}

fn dependency_closures(files: &Files) -> BTreeMap<String, Vec<String>> {
    let paths: Vec<String> = files.keys().cloned().collect();
    let indexes: BTreeMap<&str, usize> = paths
        .iter()
        .enumerate()
        .map(|(index, path)| (path.as_str(), index))
        .collect();
    let words = paths.len().div_ceil(64);
    let mut reachability = vec![vec![0u64; words]; paths.len()];
    for (index, path) in paths.iter().enumerate() {
        reachability[index][index / 64] |= 1u64 << (index % 64);
        let Some(file) = files.get(path) else {
            continue;
        };
        for dependency in &file.imports {
            if let Some(dependency) = indexes.get(dependency.as_str()) {
                reachability[index][dependency / 64] |= 1u64 << (dependency % 64);
            }
        }
    }
    for pivot in 0..paths.len() {
        let pivot_row = reachability[pivot].clone();
        for row in &mut reachability {
            if row[pivot / 64] & (1u64 << (pivot % 64)) == 0 {
                continue;
            }
            for (cell, pivot_cell) in row.iter_mut().zip(&pivot_row) {
                *cell |= pivot_cell;
            }
        }
    }
    paths
        .iter()
        .enumerate()
        .map(|(index, path)| {
            let closure = paths
                .iter()
                .enumerate()
                .filter(|(dependency, _)| {
                    reachability[index][dependency / 64] & (1u64 << (dependency % 64)) != 0
                })
                .map(|(_, dependency)| dependency.clone())
                .collect();
            (path.clone(), closure)
        })
        .collect()
}

fn dependency_content_hash(files: &Files, closure: &[String]) -> String {
    let mut hasher = Sha256::new();
    for dependency in closure {
        hash_part(&mut hasher, dependency);
        if let Some(file) = files.get(dependency) {
            hash_part(&mut hasher, &file.sha256);
            for module in file.json_modules.values() {
                hash_part(&mut hasher, &module.path);
                hash_part(&mut hasher, &module.sha256);
            }
            // A config edit can retarget a re-export within the same transitive file set.
            for (request, target) in &file.reexports {
                hash_part(&mut hasher, request);
                hash_part(&mut hasher, target);
            }
        }
    }
    format!("{:x}", hasher.finalize())
}

fn dependency_content_hash_excluding(
    files: &Files,
    closure: &[String],
    skip: &BTreeSet<String>,
) -> String {
    let mut hasher = Sha256::new();
    for dependency in closure {
        if skip.contains(dependency) {
            continue;
        }
        hash_part(&mut hasher, dependency);
        if let Some(file) = files.get(dependency) {
            hash_part(&mut hasher, &file.sha256);
            for module in file.json_modules.values() {
                if skip.contains(&module.path) {
                    continue;
                }
                hash_part(&mut hasher, &module.path);
                hash_part(&mut hasher, &module.sha256);
            }
            for (request, target) in &file.reexports {
                hash_part(&mut hasher, request);
                hash_part(&mut hasher, target);
            }
        }
    }
    format!("{:x}", hasher.finalize())
}

struct SemanticStyleFingerprint<'a> {
    artifact: &'a [String],
    sheet_order: &'a [String],
    width: Option<u32>,
    root_attribute: Option<(&'a str, &'a str)>,
    theme_classes: style::built::ThemeClasses,
    stylesheet_needs_build: bool,
}

fn semantic_fingerprint(
    files: &Files,
    dependency_hash: &str,
    entry: &str,
    style: SemanticStyleFingerprint<'_>,
) -> String {
    let SemanticStyleFingerprint {
        artifact,
        sheet_order,
        width,
        root_attribute,
        theme_classes,
        stylesheet_needs_build,
    } = style;
    let mut hasher = Sha256::new();
    hash_part(&mut hasher, "semantic-v1");
    // Indexed factory defaults change the extracted model for unchanged source text.
    // A warm cache would otherwise replay the external slot and hide the repair.
    hash_part(&mut hasher, "indexed-factory-defaults");
    // Opaque factory fields and element node values change the extracted model.
    hash_part(&mut hasher, "factory-field-facts");
    // The source keyword `undefined` is a proven value, distinct from opaque text.
    hash_part(&mut hasher, "source-proven-undefined");
    hash_part(&mut hasher, "mutable-local-degrade");
    hash_part(&mut hasher, "built-css-evidence-v2");
    hash_part(&mut hasher, entry);
    hash_part(&mut hasher, &artifact.len().to_string());
    for path in artifact {
        hash_part(&mut hasher, path);
    }
    hash_part(
        &mut hasher,
        &width.map_or(String::new(), |width| width.to_string()),
    );
    if let Some((key, value)) = root_attribute {
        hash_part(&mut hasher, key);
        hash_part(&mut hasher, value);
    }
    hash_part(&mut hasher, if theme_classes.dark { "dark" } else { "" });
    hash_part(&mut hasher, if theme_classes.light { "light" } else { "" });
    hash_part(
        &mut hasher,
        if stylesheet_needs_build {
            "needs-build"
        } else {
            ""
        },
    );
    // Global stylesheet order affects the cascade of every component. Module stylesheets are
    // included conservatively because their extracted theme tokens are currently global.
    for path in files
        .values()
        .filter(|file| file.path.ends_with(".css"))
        .map(|file| &file.path)
    {
        hash_part(&mut hasher, path);
        hash_part(&mut hasher, &files[path].sha256);
    }
    for path in sheet_order {
        hash_part(&mut hasher, path);
    }
    hash_part(&mut hasher, dependency_hash);
    format!("{:x}", hasher.finalize())
}

fn font_intake_key(
    files: &Files,
    artifact: &[String],
    resources: &fonts::DocumentResources,
    containers: &[built_css::BuiltCssStylesheetContainer],
) -> String {
    let mut hasher = Sha256::new();
    hash_part(&mut hasher, "font-intake-v1");
    hash_part(&mut hasher, &artifact.len().to_string());
    for path in artifact {
        hash_part(&mut hasher, path);
    }
    for file in files.values().filter(|file| file.path.ends_with(".css")) {
        hash_part(&mut hasher, &file.path);
        hash_part(&mut hasher, &file.sha256);
    }
    if let Some(html) = &resources.html_file {
        hash_part(&mut hasher, &html.path);
        hash_part(&mut hasher, &html.sha256);
    }
    for url in &resources.external_stylesheets {
        hash_part(&mut hasher, url);
    }
    for (path, location) in &resources.local_stylesheets {
        hash_part(&mut hasher, path);
        hash_part(&mut hasher, &location.start.to_string());
        hash_part(&mut hasher, &location.end.to_string());
    }
    for proof in containers {
        hash_part(&mut hasher, &proof.stylesheet.to_string_lossy());
        hash_part(&mut hasher, &proof.stylesheet_sha256);
        hash_part(&mut hasher, &proof.artifact.to_string_lossy());
        hash_part(&mut hasher, &proof.artifact_sha256);
    }
    format!("{:x}", hasher.finalize())
}

fn cached_font_inputs_current(project: &Path, intake: &fonts::FontIntake) -> bool {
    intake.extra_files.iter().all(|file| {
        fs::read(project.join(&file.path))
            .ok()
            .is_some_and(|bytes| format!("{:x}", Sha256::digest(&bytes)) == file.sha256)
    }) && intake.faces.iter().all(|face| {
        face.sources.iter().all(|source| match source {
            m::FontSource::Asset { path, sha256, .. } => fs::read(project.join(path))
                .ok()
                .is_some_and(|bytes| format!("{:x}", Sha256::digest(&bytes)) == *sha256),
            _ => true,
        })
    })
}

fn document_supplement_key(
    files: &Files,
    order: &[String],
    artifact: &[String],
    stylesheet_needs_build: bool,
    base: Option<&m::DocumentStyle>,
) -> String {
    let mut hasher = Sha256::new();
    hash_part(&mut hasher, "document-supplement-v2");
    hash_part(
        &mut hasher,
        if stylesheet_needs_build {
            "needs-build"
        } else {
            "source"
        },
    );
    hash_part(&mut hasher, &artifact.len().to_string());
    for artifact_path in artifact {
        hash_part(&mut hasher, artifact_path);
    }
    for path in order {
        if artifact.iter().any(|built| built == path)
            || !path.ends_with(".css")
            || path.ends_with(".module.css")
        {
            continue;
        }
        let Some(file) = files.get(path) else {
            continue;
        };
        hash_part(&mut hasher, path);
        hash_part(&mut hasher, &file.sha256);
    }
    hash_part(
        &mut hasher,
        &serde_json::to_string(&base).unwrap_or_default(),
    );
    format!("{:x}", hasher.finalize())
}

fn built_sheet_key(
    files_sha256: &str,
    input: &built_css::BuiltCssInput,
    width: Option<u32>,
    root_attribute: Option<(&str, &str)>,
    theme_classes: style::built::ThemeClasses,
) -> String {
    let mut hasher = Sha256::new();
    hash_part(&mut hasher, "built-sheet-v3");
    hash_part(&mut hasher, files_sha256);
    for ordered in &input.files {
        hash_part(&mut hasher, &ordered.path.to_string_lossy());
        hash_part(&mut hasher, &ordered.order_group.to_string());
        hash_part(
            &mut hasher,
            if ordered.order_tied {
                "tied"
            } else {
                "ordered"
            },
        );
    }
    hash_part(
        &mut hasher,
        &width.map_or(String::new(), |width| width.to_string()),
    );
    if let Some((key, value)) = root_attribute {
        hash_part(&mut hasher, key);
        hash_part(&mut hasher, value);
    }
    hash_part(&mut hasher, if theme_classes.dark { "dark" } else { "" });
    hash_part(&mut hasher, if theme_classes.light { "light" } else { "" });
    format!("{:x}", hasher.finalize())
}

fn collect_program_cascade_set_ids(statements: &[m::ProgramStatement], ids: &mut BTreeSet<String>) {
    for statement in statements {
        match statement {
            m::ProgramStatement::Declare { value, .. } => {
                if let Some(value) = value {
                    collect_expr_cascade_set_ids(value, ids);
                }
            }
            m::ProgramStatement::Assign { value, .. } => collect_expr_cascade_set_ids(value, ids),
            m::ProgramStatement::Evaluate { expression } => {
                collect_expr_cascade_set_ids(expression, ids)
            }
            m::ProgramStatement::If {
                condition,
                consequent,
                alternate,
            } => {
                collect_expr_cascade_set_ids(condition, ids);
                collect_program_cascade_set_ids(consequent, ids);
                collect_program_cascade_set_ids(alternate, ids);
            }
            m::ProgramStatement::ForOf { source, body, .. } => {
                collect_expr_cascade_set_ids(source, ids);
                collect_program_cascade_set_ids(body, ids);
            }
            m::ProgramStatement::For {
                init,
                condition,
                update,
                body,
            } => {
                collect_program_cascade_set_ids(init, ids);
                if let Some(condition) = condition {
                    collect_expr_cascade_set_ids(condition, ids);
                }
                collect_program_cascade_set_ids(update, ids);
                collect_program_cascade_set_ids(body, ids);
            }
            m::ProgramStatement::Continue | m::ProgramStatement::Break => {}
            m::ProgramStatement::Return { value } => {
                if let Some(value) = value {
                    collect_expr_cascade_set_ids(value, ids);
                }
            }
            m::ProgramStatement::Push { target, values } => {
                collect_expr_cascade_set_ids(target, ids);
                for value in values {
                    collect_expr_cascade_set_ids(value, ids);
                }
            }
            m::ProgramStatement::SetAdd { target, value } => {
                collect_expr_cascade_set_ids(target, ids);
                collect_expr_cascade_set_ids(value, ids);
            }
            m::ProgramStatement::MapSet { target, key, value } => {
                collect_expr_cascade_set_ids(target, ids);
                collect_expr_cascade_set_ids(key, ids);
                collect_expr_cascade_set_ids(value, ids);
            }
        }
    }
}

fn collect_expr_cascade_set_ids(expr: &m::Expr, ids: &mut BTreeSet<String>) {
    match expr {
        m::Expr::Record { base, fields } => {
            if let Some(base) = base {
                collect_expr_cascade_set_ids(base, ids);
            }
            for value in fields.values() {
                collect_expr_cascade_set_ids(value, ids);
            }
        }
        m::Expr::Array { items } => {
            for item in items {
                collect_expr_cascade_set_ids(item, ids);
            }
        }
        m::Expr::Project { source, body, .. } => {
            collect_expr_cascade_set_ids(source, ids);
            collect_expr_cascade_set_ids(body, ids);
        }
        m::Expr::SelectRows { source, equals, .. } => {
            collect_expr_cascade_set_ids(source, ids);
            collect_expr_cascade_set_ids(equals, ids);
        }
        m::Expr::MapPairs { source } | m::Expr::Entries { source } => {
            collect_expr_cascade_set_ids(source, ids);
        }
        m::Expr::Function { body, .. } => collect_expr_cascade_set_ids(body, ids),
        m::Expr::Program { statements } => collect_program_cascade_set_ids(statements, ids),
        m::Expr::Call { callee, arguments } => {
            collect_expr_cascade_set_ids(callee, ids);
            for argument in arguments {
                collect_expr_cascade_set_ids(argument, ids);
            }
        }
        m::Expr::Builtin { arguments, .. } => {
            for argument in arguments {
                collect_expr_cascade_set_ids(argument, ids);
            }
        }
        m::Expr::Template { node } | m::Expr::NodeValue { node } => {
            collect_cascade_set_ids(node, ids);
        }
        m::Expr::Object { properties } => {
            for value in properties.values() {
                collect_expr_cascade_set_ids(value, ids);
            }
        }
        m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
            collect_expr_cascade_set_ids(object, ids);
            collect_expr_cascade_set_ids(key, ids);
        }
        m::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            collect_expr_cascade_set_ids(condition, ids);
            collect_expr_cascade_set_ids(consequent, ids);
            collect_expr_cascade_set_ids(alternate, ids);
        }
        m::Expr::Unary { value, .. } => collect_expr_cascade_set_ids(value, ids),
        m::Expr::Binary { left, right, .. } => {
            collect_expr_cascade_set_ids(left, ids);
            collect_expr_cascade_set_ids(right, ids);
        }
        m::Expr::RegistryClass { registry_class } => {
            for argument in &registry_class.arguments {
                collect_expr_cascade_set_ids(argument, ids);
            }
        }
        m::Expr::Opaque { reads, .. } => {
            for read in reads {
                collect_expr_cascade_set_ids(read, ids);
            }
        }
        m::Expr::Context { .. }
        | m::Expr::Environment { .. }
        | m::Expr::Literal { .. }
        | m::Expr::StaticAsset { .. }
        | m::Expr::ViewportMatches { .. }
        | m::Expr::ViewportMedia { .. }
        | m::Expr::ViewportWidth
        | m::Expr::ViewportHeight
        | m::Expr::Slot { .. }
        | m::Expr::Item { .. }
        | m::Expr::Binding { .. }
        | m::Expr::Undefined => {}
    }
}

fn collect_cascade_set_ids(node: &m::Node, ids: &mut BTreeSet<String>) {
    let mut children: &[m::Node] = &[];
    match node {
        m::Node::Fragment(fragment) => {
            if let Some(provides) = &fragment.provides {
                collect_expr_cascade_set_ids(&provides.value, ids);
            }
            children = &fragment.children;
        }
        m::Node::Element(element) => {
            for declaration in &element.style {
                if let Some(cascade) = &declaration.cascade {
                    ids.insert(cascade.candidate_set_id.clone());
                }
            }
            for expr in element.props.values() {
                collect_expr_cascade_set_ids(expr, ids);
            }
            children = &element.children;
        }
        m::Node::Layer(layer) => {
            for declaration in &layer.style {
                if let Some(cascade) = &declaration.cascade {
                    ids.insert(cascade.candidate_set_id.clone());
                }
            }
            children = &layer.children;
        }
        m::Node::Instance(instance) => {
            for expr in instance.prop_sources.iter().chain(instance.props.values()) {
                collect_expr_cascade_set_ids(expr, ids);
            }
            children = &instance.children;
        }
        m::Node::Branch(branch) => {
            collect_expr_cascade_set_ids(&branch.on, ids);
            for arm in &branch.arms {
                for child in &arm.children {
                    collect_cascade_set_ids(child, ids);
                }
            }
        }
        m::Node::List(list) => {
            collect_expr_cascade_set_ids(&list.source, ids);
            if let Some(key) = &list.key {
                collect_expr_cascade_set_ids(key, ids);
            }
            children = &list.children;
        }
        m::Node::RenderFunction(function) => children = &function.children,
        m::Node::CreateElement(create) => {
            collect_expr_cascade_set_ids(&create.tag, ids);
            for expr in create.props.values() {
                collect_expr_cascade_set_ids(expr, ids);
            }
            children = &create.children;
        }
        m::Node::Text(text) => {
            for part in &text.parts {
                collect_expr_cascade_set_ids(part, ids);
            }
        }
        m::Node::Invoke(invoke) => {
            collect_expr_cascade_set_ids(&invoke.callee, ids);
            for argument in &invoke.arguments {
                collect_expr_cascade_set_ids(argument, ids);
            }
        }
        m::Node::Outlet(_) | m::Node::Placeholder(_) => {}
    }
    for child in children {
        collect_cascade_set_ids(child, ids);
    }
}

fn cascade_candidate_sets_for(
    model: &m::SourceModel,
    components: &[m::Component],
) -> Vec<m::BuiltCssCandidateSet> {
    let mut ids = BTreeSet::new();
    for component in components {
        for slot in &component.slots {
            if let Some(initial) = &slot.initial {
                collect_expr_cascade_set_ids(initial, &mut ids);
            }
        }
        collect_cascade_set_ids(&component.root, &mut ids);
    }
    model
        .built_css_cascade
        .as_ref()
        .map(|table| {
            table
                .candidate_sets
                .iter()
                .filter(|set| ids.contains(&set.id))
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

fn for_each_program_cascade_reference_mut(
    statements: &mut [m::ProgramStatement],
    visit: &mut impl FnMut(&mut m::BuiltCssCascadeReference),
) {
    for statement in statements {
        match statement {
            m::ProgramStatement::Declare { value, .. } => {
                if let Some(value) = value {
                    for_each_expr_cascade_reference_mut(value, visit);
                }
            }
            m::ProgramStatement::Assign { value, .. } => {
                for_each_expr_cascade_reference_mut(value, visit)
            }
            m::ProgramStatement::Evaluate { expression } => {
                for_each_expr_cascade_reference_mut(expression, visit)
            }
            m::ProgramStatement::If {
                condition,
                consequent,
                alternate,
            } => {
                for_each_expr_cascade_reference_mut(condition, visit);
                for_each_program_cascade_reference_mut(consequent, visit);
                for_each_program_cascade_reference_mut(alternate, visit);
            }
            m::ProgramStatement::ForOf { source, body, .. } => {
                for_each_expr_cascade_reference_mut(source, visit);
                for_each_program_cascade_reference_mut(body, visit);
            }
            m::ProgramStatement::For {
                init,
                condition,
                update,
                body,
            } => {
                for_each_program_cascade_reference_mut(init, visit);
                if let Some(condition) = condition {
                    for_each_expr_cascade_reference_mut(condition, visit);
                }
                for_each_program_cascade_reference_mut(update, visit);
                for_each_program_cascade_reference_mut(body, visit);
            }
            m::ProgramStatement::Continue | m::ProgramStatement::Break => {}
            m::ProgramStatement::Return { value } => {
                if let Some(value) = value {
                    for_each_expr_cascade_reference_mut(value, visit);
                }
            }
            m::ProgramStatement::Push { target, values } => {
                for_each_expr_cascade_reference_mut(target, visit);
                for value in values {
                    for_each_expr_cascade_reference_mut(value, visit);
                }
            }
            m::ProgramStatement::SetAdd { target, value } => {
                for_each_expr_cascade_reference_mut(target, visit);
                for_each_expr_cascade_reference_mut(value, visit);
            }
            m::ProgramStatement::MapSet { target, key, value } => {
                for_each_expr_cascade_reference_mut(target, visit);
                for_each_expr_cascade_reference_mut(key, visit);
                for_each_expr_cascade_reference_mut(value, visit);
            }
        }
    }
}

fn for_each_expr_cascade_reference_mut(
    expr: &mut m::Expr,
    visit: &mut impl FnMut(&mut m::BuiltCssCascadeReference),
) {
    match expr {
        m::Expr::Record { base, fields } => {
            if let Some(base) = base {
                for_each_expr_cascade_reference_mut(base, visit);
            }
            for value in fields.values_mut() {
                for_each_expr_cascade_reference_mut(value, visit);
            }
        }
        m::Expr::Array { items } => {
            for item in items {
                for_each_expr_cascade_reference_mut(item, visit);
            }
        }
        m::Expr::Project { source, body, .. } => {
            for_each_expr_cascade_reference_mut(source, visit);
            for_each_expr_cascade_reference_mut(body, visit);
        }
        m::Expr::SelectRows { source, equals, .. } => {
            for_each_expr_cascade_reference_mut(source, visit);
            for_each_expr_cascade_reference_mut(equals, visit);
        }
        m::Expr::MapPairs { source } | m::Expr::Entries { source } => {
            for_each_expr_cascade_reference_mut(source, visit);
        }
        m::Expr::Function { body, .. } => for_each_expr_cascade_reference_mut(body, visit),
        m::Expr::Program { statements } => {
            for_each_program_cascade_reference_mut(statements, visit)
        }
        m::Expr::Call { callee, arguments } => {
            for_each_expr_cascade_reference_mut(callee, visit);
            for argument in arguments {
                for_each_expr_cascade_reference_mut(argument, visit);
            }
        }
        m::Expr::Builtin { arguments, .. } => {
            for argument in arguments {
                for_each_expr_cascade_reference_mut(argument, visit);
            }
        }
        m::Expr::Template { node } | m::Expr::NodeValue { node } => {
            for_each_cascade_reference_mut(node, visit);
        }
        m::Expr::Object { properties } => {
            for value in properties.values_mut() {
                for_each_expr_cascade_reference_mut(value, visit);
            }
        }
        m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
            for_each_expr_cascade_reference_mut(object, visit);
            for_each_expr_cascade_reference_mut(key, visit);
        }
        m::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            for_each_expr_cascade_reference_mut(condition, visit);
            for_each_expr_cascade_reference_mut(consequent, visit);
            for_each_expr_cascade_reference_mut(alternate, visit);
        }
        m::Expr::Unary { value, .. } => for_each_expr_cascade_reference_mut(value, visit),
        m::Expr::Binary { left, right, .. } => {
            for_each_expr_cascade_reference_mut(left, visit);
            for_each_expr_cascade_reference_mut(right, visit);
        }
        m::Expr::RegistryClass { registry_class } => {
            for argument in &mut registry_class.arguments {
                for_each_expr_cascade_reference_mut(argument, visit);
            }
        }
        m::Expr::Opaque { reads, .. } => {
            for read in reads {
                for_each_expr_cascade_reference_mut(read, visit);
            }
        }
        m::Expr::Context { .. }
        | m::Expr::Environment { .. }
        | m::Expr::Literal { .. }
        | m::Expr::StaticAsset { .. }
        | m::Expr::ViewportMatches { .. }
        | m::Expr::ViewportMedia { .. }
        | m::Expr::ViewportWidth
        | m::Expr::ViewportHeight
        | m::Expr::Slot { .. }
        | m::Expr::Item { .. }
        | m::Expr::Binding { .. }
        | m::Expr::Undefined => {}
    }
}

fn for_each_cascade_reference_mut(
    node: &mut m::Node,
    visit: &mut impl FnMut(&mut m::BuiltCssCascadeReference),
) {
    let mut children: &mut [m::Node] = &mut [];
    match node {
        m::Node::Fragment(fragment) => {
            if let Some(provides) = &mut fragment.provides {
                for_each_expr_cascade_reference_mut(&mut provides.value, visit);
            }
            children = &mut fragment.children;
        }
        m::Node::Element(element) => {
            for declaration in &mut element.style {
                if let Some(cascade) = &mut declaration.cascade {
                    visit(cascade);
                }
            }
            for expr in element.props.values_mut() {
                for_each_expr_cascade_reference_mut(expr, visit);
            }
            children = &mut element.children;
        }
        m::Node::Layer(layer) => {
            for declaration in &mut layer.style {
                if let Some(cascade) = &mut declaration.cascade {
                    visit(cascade);
                }
            }
            children = &mut layer.children;
        }
        m::Node::Instance(instance) => {
            for expr in instance
                .prop_sources
                .iter_mut()
                .chain(instance.props.values_mut())
            {
                for_each_expr_cascade_reference_mut(expr, visit);
            }
            children = &mut instance.children;
        }
        m::Node::Branch(branch) => {
            for_each_expr_cascade_reference_mut(&mut branch.on, visit);
            for arm in &mut branch.arms {
                for child in &mut arm.children {
                    for_each_cascade_reference_mut(child, visit);
                }
            }
        }
        m::Node::List(list) => {
            for_each_expr_cascade_reference_mut(&mut list.source, visit);
            if let Some(key) = &mut list.key {
                for_each_expr_cascade_reference_mut(key, visit);
            }
            children = &mut list.children;
        }
        m::Node::RenderFunction(function) => children = &mut function.children,
        m::Node::CreateElement(create) => {
            for_each_expr_cascade_reference_mut(&mut create.tag, visit);
            for expr in create.props.values_mut() {
                for_each_expr_cascade_reference_mut(expr, visit);
            }
            children = &mut create.children;
        }
        m::Node::Text(text) => {
            for part in &mut text.parts {
                for_each_expr_cascade_reference_mut(part, visit);
            }
        }
        m::Node::Invoke(invoke) => {
            for_each_expr_cascade_reference_mut(&mut invoke.callee, visit);
            for argument in &mut invoke.arguments {
                for_each_expr_cascade_reference_mut(argument, visit);
            }
        }
        m::Node::Outlet(_) | m::Node::Placeholder(_) => {}
    }
    for child in children {
        for_each_cascade_reference_mut(child, visit);
    }
}

fn canonicalize_cascade_candidate_sets(model: &mut m::SourceModel) {
    let Some(table) = model.built_css_cascade.as_mut() else {
        return;
    };
    let known: BTreeMap<String, Vec<String>> = table
        .candidate_sets
        .iter()
        .map(|set| (set.id.clone(), set.rule_ids.clone()))
        .collect();
    let mut canonical_ids: BTreeMap<Vec<String>, String> = BTreeMap::new();
    let mut canonical_sets: Vec<m::BuiltCssCandidateSet> = Vec::new();
    let mut rewrite = |reference: &mut m::BuiltCssCascadeReference| {
        let Some(rule_ids) = known.get(&reference.candidate_set_id).cloned() else {
            return;
        };
        let id = if let Some(id) = canonical_ids.get(&rule_ids) {
            id.clone()
        } else {
            let id = format!("c{:06}", canonical_sets.len() + 1);
            canonical_ids.insert(rule_ids.clone(), id.clone());
            canonical_sets.push(m::BuiltCssCandidateSet {
                id: id.clone(),
                rule_ids,
            });
            id
        };
        reference.candidate_set_id = id;
    };
    for component in &mut model.components {
        for slot in &mut component.slots {
            if let Some(initial) = &mut slot.initial {
                for_each_expr_cascade_reference_mut(initial, &mut rewrite);
            }
        }
        for_each_cascade_reference_mut(&mut component.root, &mut rewrite);
    }
    if let Some(document) = model.document_style.as_mut() {
        for declarations in document.display_classes.values_mut() {
            for class in declarations {
                if let Some(cascade) = &mut class.declaration.cascade {
                    rewrite(cascade);
                }
            }
        }
        for part in [&mut document.root, &mut document.body]
            .into_iter()
            .filter_map(Option::as_mut)
        {
            for declaration in &mut part.style {
                if let Some(cascade) = &mut declaration.cascade {
                    rewrite(cascade);
                }
            }
        }
    }
    if let Some(table) = model.built_css_cascade.as_mut() {
        table.candidate_sets = canonical_sets;
    }
}

fn merge_unique<T: Clone>(target: &mut Vec<T>, incoming: &[T], key: impl Fn(&T) -> &str) {
    let mut seen: BTreeSet<String> = target.iter().map(|value| key(value).to_owned()).collect();
    target.extend(
        incoming
            .iter()
            .filter(|value| seen.insert(key(value).to_owned()))
            .cloned(),
    );
}

fn merge_models(target: &mut m::SourceModel, incoming: &m::SourceModel) {
    merge_unique(&mut target.files, &incoming.files, |file| &file.path);
    merge_unique(&mut target.screens, &incoming.screens, |screen| &screen.id);
    let mut incoming_components = incoming.components.clone();
    if target.built_css_cascade.is_some() && incoming.built_css_cascade.is_some() {
        let mut remapped = BTreeMap::new();
        if let (Some(target_table), Some(incoming_table)) = (
            target.built_css_cascade.as_mut(),
            incoming.built_css_cascade.as_ref(),
        ) {
            for set in &incoming_table.candidate_sets {
                let scratch =
                    style::built::intern_candidate_set(target_table, set.rule_ids.clone());
                remapped.insert(set.id.clone(), scratch);
            }
        }
        for component in &mut incoming_components {
            for_each_cascade_reference_mut(&mut component.root, &mut |reference| {
                if let Some(id) = remapped.get(&reference.candidate_set_id) {
                    reference.candidate_set_id = id.clone();
                }
            });
        }
    } else if target.built_css_cascade.is_none() {
        target
            .built_css_cascade
            .clone_from(&incoming.built_css_cascade);
    }
    merge_unique(&mut target.components, &incoming_components, |component| {
        &component.id
    });
    merge_unique(&mut target.item_schemas, &incoming.item_schemas, |schema| {
        &schema.id
    });
    merge_unique(&mut target.tokens, &incoming.tokens, |token| &token.id);
    merge_unique(&mut target.edges, &incoming.edges, |edge| &edge.id);
    if target.document_style.is_none() {
        target.document_style.clone_from(&incoming.document_style);
    }
    if target.built_css_cascade.is_none() {
        target
            .built_css_cascade
            .clone_from(&incoming.built_css_cascade);
    }
    for diagnostic in &incoming.diagnostics {
        if !target.diagnostics.contains(diagnostic) {
            target.diagnostics.push(diagnostic.clone());
        }
    }
}

/// Per-root models for a single watched project.
#[derive(Default)]
pub struct WatchedEntries {
    models: BTreeMap<PathBuf, m::SourceModel>,
    default_exports: BTreeMap<PathBuf, ModuleDefaultExports>,
    discard_after_merge: bool,
}

/// Extract several independent TSX roots into one deterministic model. The roots share one parse
/// and render cache, and duplicate shared components are kept once under their stable file#name id.
pub fn extract_entries_incremental(
    project: &Path,
    entries: &[PathBuf],
    cache: &mut ParseCache,
    dependency_structure_changed: bool,
) -> Result<(m::SourceModel, LoadStats), String> {
    extract_entries_watched(
        project,
        entries,
        cache,
        dependency_structure_changed,
        &mut WatchedEntries {
            discard_after_merge: true,
            ..Default::default()
        },
        &[],
    )
}

/// Reuse roots whose reachable files exclude all edited TypeScript files.
pub fn extract_entries_watched(
    project: &Path,
    entries: &[PathBuf],
    cache: &mut ParseCache,
    dependency_structure_changed: bool,
    previous: &mut WatchedEntries,
    changed: &[String],
) -> Result<(m::SourceModel, LoadStats), String> {
    extract_entries_watched_with_oracle(
        project,
        entries,
        cache,
        dependency_structure_changed,
        previous,
        changed,
        None,
        &[],
        false,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn extract_entries_watched_with_oracle_and_defaults<'a>(
    project: &Path,
    entries: &[PathBuf],
    cache: &mut ParseCache,
    dependency_structure_changed: bool,
    previous: &mut WatchedEntries,
    changed: &[String],
    mut oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
    changed_files: &[PathBuf],
    invalidate_all: bool,
) -> Result<(m::SourceModel, LoadStats, ModuleDefaultExports), String> {
    if dependency_structure_changed
        || changed.is_empty()
        || changed.iter().any(|p| {
            !(p.ends_with(".ts")
                || p.ends_with(".tsx")
                || p.ends_with(".js")
                || p.ends_with(".jsx"))
        })
    {
        previous.models.clear();
        previous.default_exports.clear();
    } else {
        previous
            .models
            .retain(|_, model| !model.files.iter().any(|file| changed.contains(&file.path)));
        previous
            .default_exports
            .retain(|entry, _| previous.models.contains_key(entry));
    }
    let built = discover_built_css_for_cache(project, cache);
    let mut merged = None;
    let mut merged_defaults = ModuleDefaultExports::new();
    let mut stats = LoadStats::default();
    let mut synced = false;
    for entry in entries {
        use std::collections::btree_map::Entry;
        let entry_defaults;
        let model = match previous.models.entry(entry.clone()) {
            Entry::Occupied(slot) => {
                stats
                    .reused
                    .extend(slot.get().files.iter().map(|file| file.path.clone()));
                entry_defaults = previous.default_exports.get(entry).cloned();
                slot.into_mut()
            }
            Entry::Vacant(slot) => {
                let (sync_changed, sync_invalidate) = if !synced {
                    synced = true;
                    (changed_files, invalidate_all)
                } else {
                    (&[][..], false)
                };
                let (model, next, defaults) = extract_in_context_impl(
                    project,
                    entry,
                    built.as_ref(),
                    None,
                    None,
                    cache,
                    dependency_structure_changed,
                    oracle
                        .as_mut()
                        .map(|session| &mut **session as &mut dyn dui_ports::TypeOracleSession),
                    sync_changed,
                    sync_invalidate,
                )?;
                stats.parsed.extend(next.parsed);
                stats.reused.extend(next.reused);
                entry_defaults = Some(defaults.clone());
                previous.default_exports.insert(entry.clone(), defaults);
                slot.insert(model)
            }
        };
        if let Some(defaults) = entry_defaults {
            merged_defaults.extend(defaults);
        }
        match &mut merged {
            Some(target) => merge_models(target, model),
            None => merged = Some(model.clone()),
        }
        if previous.discard_after_merge {
            previous.models.remove(entry);
            previous.default_exports.remove(entry);
        }
    }
    let mut merged = merged.ok_or("expected at least one TSX entry")?;
    merged.files.sort_by(|a, b| a.path.cmp(&b.path));
    merged.screens.sort_by(|a, b| a.id.cmp(&b.id));
    merged.components.sort_by(|a, b| a.id.cmp(&b.id));
    merged.item_schemas.sort_by(|a, b| a.id.cmp(&b.id));
    merged.tokens.sort_by(|a, b| a.id.cmp(&b.id));
    merged.edges.sort_by(|a, b| a.id.cmp(&b.id));
    stats.parsed.sort();
    stats.parsed.dedup();
    stats.reused.sort();
    stats.reused.dedup();
    canonicalize_cascade_candidate_sets(&mut merged);
    validate_or_degrade_components(&mut merged, "invalid merged source model")?;
    Ok((merged, stats, merged_defaults))
}

#[allow(clippy::too_many_arguments)]
pub fn extract_entries_watched_with_oracle<'a>(
    project: &Path,
    entries: &[PathBuf],
    cache: &mut ParseCache,
    dependency_structure_changed: bool,
    previous: &mut WatchedEntries,
    changed: &[String],
    oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
    changed_files: &[PathBuf],
    invalidate_all: bool,
) -> Result<(m::SourceModel, LoadStats), String> {
    extract_entries_watched_with_oracle_and_defaults(
        project,
        entries,
        cache,
        dependency_structure_changed,
        previous,
        changed,
        oracle,
        changed_files,
        invalidate_all,
    )
    .map(|(model, stats, _)| (model, stats))
}

pub fn extract_entries_with_oracle_and_defaults<'a>(
    project: &Path,
    entries: &[PathBuf],
    oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
) -> Result<(m::SourceModel, ModuleDefaultExports), String> {
    let mut cache = ParseCache::default();
    extract_entries_watched_with_oracle_and_defaults(
        project,
        entries,
        &mut cache,
        true,
        &mut WatchedEntries {
            discard_after_merge: true,
            ..Default::default()
        },
        &[],
        oracle,
        &[],
        false,
    )
    .map(|(model, _, defaults)| (model, defaults))
}

pub fn extract_entries(project: &Path, entries: &[PathBuf]) -> Result<m::SourceModel, String> {
    extract_entries_with_oracle(project, entries, None)
}

pub fn extract_entries_with_oracle<'a>(
    project: &Path,
    entries: &[PathBuf],
    oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
) -> Result<m::SourceModel, String> {
    let mut cache = ParseCache::default();
    extract_entries_watched_with_oracle(
        project,
        entries,
        &mut cache,
        true,
        &mut WatchedEntries {
            discard_after_merge: true,
            ..Default::default()
        },
        &[],
        oracle,
        &[],
        false,
    )
    .map(|(model, _)| model)
}

fn remove_outer_ancestor_incompleteness(node: &mut m::Node) {
    if let m::Node::Element(element) = node {
        for declaration in &mut element.style {
            if let Some(cascade) = &mut declaration.cascade {
                cascade
                    .incompleteness
                    .retain(|item| item != &m::BuiltCssCascadeIncompleteness::OuterAncestor);
            }
        }
    }
    for child in node.children_mut() {
        remove_outer_ancestor_incompleteness(child);
    }
}

fn component_functions_with_defaults<'a>(
    file: &'a File,
    extras: &BTreeMap<String, Vec<String>>,
) -> Vec<(String, Ast<'a>)> {
    let mut out: Vec<(String, Ast<'a>)> = file
        .functions()
        .into_iter()
        .map(|(name, function)| (name.to_owned(), function))
        .collect();
    if let Some(names) = extras.get(&file.path) {
        for name in names {
            if out.iter().any(|(known, _)| known == name) {
                continue;
            }
            if let Some(function) = file.component_declaration(name) {
                out.push((name.clone(), function));
            }
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn extract_in_context_impl<'a>(
    project: &Path,
    entry: &Path,
    built_css: Option<&built_css::BuiltCssInput>,
    width: Option<u32>,
    root_attribute: Option<(&str, &str)>,
    cache: &mut ParseCache,
    refresh_imports: bool,
    oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
    changed_files: &[PathBuf],
    invalidate_all: bool,
) -> Result<(m::SourceModel, LoadStats, ModuleDefaultExports), String> {
    if let Some((name, value)) = root_attribute
        && (built_css.is_none()
            || !name.starts_with("data-")
            || name.len() == 5
            || [name, value].iter().any(|s| {
                s.is_empty()
                    || !s
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            }))
    {
        return Err(
            "root attribute requires built CSS and data-NAME=VALUE with simple identifiers".into(),
        );
    }
    if width.is_some() && (built_css.is_none() || width == Some(0)) {
        return Err("viewport width requires built CSS and a positive width in CSS pixels".into());
    }
    let extract_start = Instant::now();
    let mut diagnostics = Vec::new();
    if let Some(input) = built_css {
        diagnostics.extend(input.diagnostics.iter().cloned());
    }
    let built_paths = built_css.map_or_else(Vec::new, |input| input.paths());
    let load_cached_start = Instant::now();
    let (
        syntax::Sources {
            entry,
            artifact,
            mut files,
        },
        stats,
    ) = syntax::load_cached_with_oracle(
        project,
        entry,
        built_css.map(|_| built_paths.as_slice()),
        &mut diagnostics,
        cache,
        refresh_imports,
        oracle,
        changed_files,
        invalidate_all,
    )?;
    log_extract_phase("load_cached", load_cached_start);
    let external_stylesheet_start = Instant::now();
    let resources = fonts::document_resources(
        project,
        artifact.first().map(Path::new),
        built_css.and_then(|input| {
            (!input.output_root.as_os_str().is_empty()).then_some(input.output_root.as_path())
        }),
        built_css
            .map(|input| input.html_files.as_slice())
            .unwrap_or(&[]),
    );
    log_extract_phase("external_stylesheet_scan", external_stylesheet_start);
    let mut remote_files = BTreeMap::<String, Arc<File>>::new();
    let mut remote_unknown_sheets = Vec::<m::BuiltCssUnknownSheet>::new();
    let mut remote_readable_hrefs = BTreeMap::<String, (String, String)>::new();
    let mut remote_failed_stylesheets = Vec::<(String, String)>::new();
    let mut remote_records = BTreeMap::<String, m::RemoteResource>::new();
    let mut remote_parser = tree_sitter::Parser::new();
    for link in resources
        .ordered_stylesheets
        .iter()
        .filter(|link| link.external)
    {
        let url = link.key.clone();
        let position = link.position;
        let mut refused_no_rules = false;
        let (reason, fetched) = if remote_files.len() >= 32 {
            (
                Some("the remote stylesheet bound was exceeded".to_owned()),
                None,
            )
        } else {
            match dui_built_css::remote::fetch_stylesheet(&link.key) {
                dui_built_css::remote::StylesheetIntake::Readable(fetched) => {
                    for resource in
                        std::iter::once(&fetched.resource).chain(fetched.imported_resources.iter())
                    {
                        remote_records.insert(
                            resource.url.clone(),
                            dui_built_css::remote::model_resource(
                                resource,
                                m::RemoteResourceKind::Stylesheet,
                            ),
                        );
                    }
                    (fetched.import_gap.clone(), Some(fetched))
                }
                dui_built_css::remote::StylesheetIntake::Unreadable { reason, resource } => {
                    if let Some(resource) = resource {
                        refused_no_rules = resource.stylesheet_refused();
                        remote_records.insert(
                            resource.url.clone(),
                            dui_built_css::remote::model_resource(
                                &resource,
                                m::RemoteResourceKind::Stylesheet,
                            ),
                        );
                    }
                    (Some(reason), None)
                }
            }
        };
        if refused_no_rules {
            if let Some(reason) = reason {
                remote_failed_stylesheets.push((url.clone(), reason));
            }
            continue;
        }
        if let Some(fetched) = fetched {
            let sha256 = fetched.resource.sha256.clone();
            let path = format!("remote-stylesheet/{sha256}.css");
            match syntax::parse_file(&path, fetched.css, &mut remote_parser) {
                Ok(mut file) => {
                    file.sha256 = sha256.clone();
                    let file = Arc::new(file);
                    files.insert(path.clone(), file.clone());
                    remote_files.insert(url.clone(), file);
                    remote_readable_hrefs.insert(url.clone(), (url.clone(), path));
                }
                Err(parse_reason) => {
                    remote_unknown_sheets.push(m::BuiltCssUnknownSheet {
                        position,
                        href: Some(url.clone()),
                        reason: format!("stylesheet rules could not be extracted: {parse_reason}"),
                        when: Vec::new(),
                    });
                    continue;
                }
            }
        }
        if let Some(reason) = reason {
            remote_unknown_sheets.push(m::BuiltCssUnknownSheet {
                position,
                href: Some(url),
                reason,
                when: Vec::new(),
            });
        }
    }
    let default_exports = module_exports::resolve_all_defaults(&files);
    let default_candidates =
        module_exports::cross_file_default_candidates(&files, &default_exports);
    let built_sheet_start = Instant::now();
    let theme_classes = style::built::ThemeClasses {
        dark: true,
        light: true,
    };
    let mut built_unreadable: Vec<m::UnreadableStylesheet> = Vec::new();
    let built_bundle = if artifact.is_empty() {
        None
    } else if let Some(input) = built_css {
        match built_css::load(&files, input) {
            Ok(mut bundle) => {
                built_css::weave_remote_stylesheets(
                    &mut bundle,
                    &resources.ordered_stylesheets,
                    &remote_files,
                );
                Some(bundle)
            }
            Err(reason) => {
                diagnostics.push(m::Diagnostic {
                    code: "unparseable-built-css".into(),
                    message: reason.clone(),
                    location: None,
                });
                for path in input.paths() {
                    built_unreadable.push(m::UnreadableStylesheet {
                        href: path.to_string_lossy().replace('\\', "/"),
                        reason: reason.clone(),
                    });
                }
                None
            }
        }
    } else {
        None
    };
    let built_sheet = built_bundle
        .as_ref()
        .zip(built_css)
        .and_then(|(bundle, input)| {
            let key = built_sheet_key(&bundle.sha256, input, width, root_attribute, theme_classes);
            if let Some(cached) = cache
                .built_sheet
                .as_ref()
                .filter(|cached| cached.key == key)
            {
                return Some(cached.sheet.clone());
            }
            match (syntax::CachedSheetTryBuilder {
                built: bundle.clone(),
                sheet_builder: |built| {
                    let (files, order) = built.inputs();
                    let sheet = style::built::Sheet::independent(
                        &files,
                        &order,
                        width,
                        root_attribute,
                        theme_classes,
                    )?;
                    Ok::<_, String>(sheet)
                },
            }
            .try_build())
            {
                Ok(sheet) => {
                    let sheet = std::sync::Arc::new(sheet);
                    cache.built_sheet = Some(syntax::CachedBuiltSheet {
                        key,
                        sheet: sheet.clone(),
                    });
                    Some(sheet)
                }
                Err(reason) => {
                    diagnostics.push(m::Diagnostic {
                        code: "unparseable-built-css".into(),
                        message: reason.clone(),
                        location: None,
                    });
                    for path in input.paths() {
                        built_unreadable.push(m::UnreadableStylesheet {
                            href: path.to_string_lossy().replace('\\', "/"),
                            reason: reason.clone(),
                        });
                    }
                    None
                }
            }
        });
    let built = built_sheet.as_ref().map(|sheet| sheet.borrow_sheet());
    if let Some(sheet) = built {
        for entry in sheet.unparseable_stylesheets() {
            built_unreadable.push(m::UnreadableStylesheet {
                href: entry.path.clone(),
                reason: entry.reason.clone(),
            });
        }
    }
    log_extract_phase("built_sheet_parse", built_sheet_start);
    let source_sheets_start = Instant::now();
    let mut sheet_diagnostics = Vec::new();
    let sheet_order = stylesheet_order(&files, &entry);
    let mut build_time_sheets = BTreeSet::new();
    if built.is_none() {
        for path in &sheet_order {
            if !path.ends_with(".css")
                || path.ends_with(".module.css")
                || artifact.iter().any(|built| built == path)
            {
                continue;
            }
            let Some(file) = files.get(path) else {
                continue;
            };
            if let Some(finding) = file
                .build_time_imports
                .first()
                .or_else(|| file.build_time_at_rules.first())
            {
                build_time_sheets.insert(path.clone());
                sheet_diagnostics.push(m::Diagnostic {
                    code: "stylesheet-needs-build".into(),
                    message: format!("{}: {}", css_source::NEEDS_BUILD_REASON, finding.summary),
                    location: Some(finding.location.clone()),
                });
            }
        }
        // Propagate transitively across `@import` edges: a stylesheet importing a build-time-only
        // stylesheet also requires a build.
        loop {
            let mut added = false;
            for path in &sheet_order {
                if !path.ends_with(".css")
                    || path.ends_with(".module.css")
                    || build_time_sheets.contains(path)
                {
                    continue;
                }
                if files.get(path).is_some_and(|file| {
                    file.imports
                        .iter()
                        .any(|imported| build_time_sheets.contains(imported))
                }) {
                    build_time_sheets.insert(path.clone());
                    added = true;
                }
            }
            if !added {
                break;
            }
        }
    }
    let stylesheet_needs_build = built.is_none() && !build_time_sheets.is_empty();
    let source_sheets: Vec<_> = if built.is_some() {
        Vec::new()
    } else {
        sheet_order
            .iter()
            .filter(|path| {
                path.ends_with(".css")
                    && !path.ends_with(".module.css")
                    && !artifact.iter().any(|built| built == *path)
                    && !build_time_sheets.contains(*path)
            })
            .cloned()
            .filter_map(|path| {
                let file = files.get(&path)?;
                match style::built::Sheet::source(file) {
                    Ok(sheet) => {
                        // A successfully parsed sheet can still carry evidence such as
                        // declarations dropped at parse time; none of it may be silent.
                        sheet_diagnostics.extend(sheet.diagnostics().iter().cloned());
                        Some(sheet)
                    }
                    Err(reason) => {
                        sheet_diagnostics.push(m::Diagnostic {
                            code: "unsupported-stylesheet".into(),
                            message: reason,
                            location: None,
                        });
                        None
                    }
                }
            })
            .collect()
    };
    log_extract_phase("source_sheet_parse", source_sheets_start);
    let model_scan_start = Instant::now();
    let mut model = m::SourceModel {
        schema_version: m::SCHEMA_VERSION,
        extractor: m::Extractor {
            name: "dui-lang-typescript".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        },
        files: vec![],
        screens: vec![],
        components: vec![],
        document_style: None,
        document_ancestry: Vec::new(),
        built_css_cascade: built.map(|sheet| sheet.cascade_model()),
        motion: vec![],
        animations: vec![],
        item_schemas: vec![],
        session_reads: vec![],
        session_writes: vec![],
        fetch_reads: vec![],
        tokens: vec![],
        edges: vec![],
        redirect_edges: vec![],
        diagnostics,
        mock_values: Vec::new(),
        viewport_values: Vec::new(),
        environment: None,
        executed_document: None,
    };
    if let Some(sheet) = built {
        model
            .diagnostics
            .extend(sheet.diagnostics().iter().cloned());
    }
    model.diagnostics.extend(sheet_diagnostics);
    let dependency_closures = dependency_closures(&files);
    let mut dependency_hashes: BTreeMap<String, String> = dependency_closures
        .iter()
        .map(|(path, closure)| (path.clone(), dependency_content_hash(&files, closure)))
        .collect();
    for (path, names) in &default_candidates {
        if let Some(hash) = dependency_hashes.get_mut(path) {
            hash.push_str(":default-export-candidates:");
            hash.push_str(&names.join(","));
        }
    }
    let mut catalogs = BTreeMap::new();
    for module in files.values().flat_map(|file| file.json_modules.values()) {
        catalogs.insert(&module.path, &module.sha256);
    }
    for (path, hash) in catalogs {
        model.files.push(m::SourceFile {
            path: path.clone(),
            language: m::Language::Json,
            sha256: hash.clone(),
            imports: Vec::new(),
        });
    }
    let registry_packages = registry_package::RegistryPackages::load(project, &files);
    let mut signatures = BTreeMap::new();
    let mut binding_signatures = BTreeMap::new();
    for file in files.values() {
        let css = file.path.ends_with(".css");
        model.files.push(m::SourceFile {
            path: file.path.clone(),
            language: if css {
                m::Language::Css
            } else {
                m::Language::Typescript
            },
            sha256: file.sha256.clone(),
            imports: file
                .imports
                .iter()
                .chain(file.json_modules.values().map(|module| &module.path))
                .cloned()
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect(),
        });
        let is_build_time_css = build_time_sheets.contains(&file.path);
        let dependency_hash = format!(
            "{}{}{}",
            dependency_hashes[&file.path],
            registry_packages.fingerprint(&file.path),
            if is_build_time_css {
                ":build-time-css"
            } else {
                ""
            }
        );
        let facts = if let Some((key, facts)) = cache.facts.get(&file.path) {
            (*key == dependency_hash).then(|| (key.clone(), facts.clone()))
        } else {
            None
        };
        let (_, facts) = facts.unwrap_or_else(|| {
            let mut tokens = Vec::new();
            let mut item_schemas: Vec<m::ItemSchema> = Vec::new();
            let mut file_signatures = Vec::new();
            let mut sample_diagnostics = Vec::new();
            if css {
                if !is_build_time_css {
                    tokens.extend(style::theme(file));
                }
            } else {
                for n in file.declarations().into_iter().filter(|n| {
                    n.kind() == "interface_declaration"
                        || (n.kind() == "type_alias_declaration"
                            && field(*n, "value").is_some_and(|value| unwrap_expr(value).kind() == "object_type"))
                }) {
                    let body = if n.kind() == "interface_declaration" {
                        field(n, "body")
                    } else {
                        field(n, "value").map(unwrap_expr)
                    };
                    if let (Some(name), Some(body)) = (file.name(n, "name"), body) {
                        let id = format!("{}#{name}", file.path);
                        let parsed_fields = fields(&files, file, body);
                        if let Some(existing) =
                            item_schemas.iter_mut().find(|schema| schema.id == id)
                        {
                            for field in parsed_fields {
                                if !existing.fields.iter().any(|old| old.name == field.name) {
                                    existing.fields.push(field);
                                }
                            }
                        } else {
                            item_schemas.push(m::ItemSchema {
                                id,
                                name: name.into(),
                                fields: parsed_fields,
                                origin: m::Origin::Syntax,
                                location: file.loc(n),
                            });
                        }
                    }
                }
                if file.path.ends_with(".tsx") || file.path.ends_with(".jsx") {
                    for (name, f) in component_functions_with_defaults(file, &default_candidates) {
                        let id = format!("{}#{name}", file.path);
                        let mut public_names = BTreeMap::new();
                        let bindings = slots(
                            &files,
                            file,
                            f,
                            &id,
                            &mut sample_diagnostics,
                            &mut public_names,
                        );
                        if !public_names.is_empty() {
                            let mut keys = std::collections::BTreeSet::new();
                            let duplicate = bindings.iter().filter(|s| s.kind == m::SlotKind::Prop)
                                .find(|s| !keys.insert(public_names.get(&s.name).unwrap_or(&s.name)));
                            if let Some(slot) = duplicate {
                                sample_diagnostics.push(m::Diagnostic {
                                    code: "repeated-destructured-prop".into(),
                                    message: "The same public property has multiple lexical bindings; its prop signature remains unresolved.".into(),
                                    location: Some(slot.location.clone()),
                                });
                                public_names.clear();
                            }
                        }
                        file_signatures.push(syntax::ComponentSignature {
                            id,
                            bindings,
                            public_names,
                        });
                    }
                }
            }
            let session_reads = if css {
                Vec::new()
            } else if let Some(reads) = &file.compiler_session_reads {
                reads.clone()
            } else {
                crate::session_reads::extract(file)
            };
            let session_writes = if css {
                Vec::new()
            } else {
                file.compiler_session_writes.clone()
            };
            let fetch_reads = if css {
                Vec::new()
            } else {
                file.compiler_fetch_reads.clone()
            };
            let facts = Arc::new(syntax::FileFacts {
                tokens,
                item_schemas,
                signatures: file_signatures,
                sample_diagnostics,
                session_reads,
                session_writes,
                fetch_reads,
            });
            cache
                .facts
                .insert(file.path.clone(), (dependency_hash, facts.clone()));
            (String::new(), facts)
        });
        model
            .diagnostics
            .extend(facts.sample_diagnostics.iter().cloned());
        model.tokens.extend(facts.tokens.iter().cloned());
        model
            .item_schemas
            .extend(facts.item_schemas.iter().cloned());
        model
            .session_reads
            .extend(facts.session_reads.iter().cloned());
        model
            .session_writes
            .extend(facts.session_writes.iter().cloned());
        model.fetch_reads.extend(facts.fetch_reads.iter().cloned());
        for signature in &facts.signatures {
            let mut public = signature.bindings.clone();
            if !signature.public_names.is_empty() {
                binding_signatures.insert(signature.id.clone(), signature.bindings.clone());
                let mut used = std::collections::BTreeSet::new();
                for slot in public
                    .iter_mut()
                    .filter(|slot| slot.kind == m::SlotKind::Prop)
                {
                    if let Some(key) = signature.public_names.get(&slot.name) {
                        slot.name.clone_from(key);
                    }
                    used.insert(slot.name.clone());
                }
                // A component may rename a prop to declare a local with the public name.
                // Keep the lexical slot id intact and disambiguate only its display name.
                for slot in public
                    .iter_mut()
                    .filter(|slot| slot.kind != m::SlotKind::Prop)
                {
                    while !used.insert(slot.name.clone()) {
                        slot.name.insert_str(0, "local:");
                    }
                }
            }
            signatures.insert(signature.id.clone(), public);
        }
    }
    log_extract_phase("model_files_tokens_schemas_signatures", model_scan_start);
    let root_classes = root_classes::default_document_classes(&files);
    let modules_start = Instant::now();
    let modules = style::modules::Modules::new(&files);
    log_extract_phase("module_css_parse", modules_start);
    let catalog_preview = catalog_preview::Preview::load(project, &files);
    if let Some(preview) = &catalog_preview {
        for (path, hash) in &preview.files {
            if !model.files.iter().any(|f| f.path == *path) {
                model.files.push(m::SourceFile {
                    path: path.clone(),
                    sha256: hash.clone(),
                    language: if path.ends_with(".json") {
                        m::Language::Json
                    } else {
                        m::Language::Typescript
                    },
                    imports: vec![],
                });
            }
        }
    }
    let message_catalogs = message_namespace::Catalog::reachable(project, &files);
    for catalog in &message_catalogs {
        for (path, hash) in &catalog.files {
            if !path.ends_with(".json") || model.files.iter().any(|file| file.path == *path) {
                continue;
            }
            model.files.push(m::SourceFile {
                path: path.clone(),
                sha256: hash.clone(),
                language: m::Language::Json,
                imports: vec![],
            });
        }
    }
    let component_render_start = Instant::now();
    let mut render_reused: u64 = 0;
    let mut render_fresh: u64 = 0;
    for file in files
        .values()
        .filter(|f| f.path.ends_with(".tsx") || f.path.ends_with(".jsx"))
    {
        let file_render_start = Instant::now();
        let preview = catalog_preview.as_ref().filter(|p| p.applies(file));
        let messages = message_namespace::Catalog::for_file(&message_catalogs, &files, file);
        // Locale catalog bytes are not part of the file fingerprint. A component records the
        // static keys it rendered and stays cached until one of those values, including
        // presence, changes. A non-literal key is an opaque unresolved translation and does
        // not read catalog bytes, so it does not invalidate this component.
        let dependency_hash = if let Some(preview) = preview {
            dependency_content_hash_excluding(
                &files,
                &dependency_closures[&file.path],
                preview.catalog_paths(),
            )
        } else {
            dependency_hashes[&file.path].clone()
        };
        let mut fingerprint = semantic_fingerprint(
            &files,
            &dependency_hash,
            &entry,
            SemanticStyleFingerprint {
                artifact: &artifact,
                sheet_order: &sheet_order,
                width,
                root_attribute,
                theme_classes,
                stylesheet_needs_build,
            },
        );
        if let Some(p) = preview {
            for (path, hash) in &p.files {
                if p.catalog_paths().contains(path) {
                    continue;
                }
                fingerprint.push_str(hash);
            }
            if let Some(owner) = model.files.iter_mut().find(|f| f.path == file.path) {
                owner
                    .imports
                    .extend(p.files.keys().filter(|k| *k != &file.path).cloned());
                owner.imports.sort();
                owner.imports.dedup();
            }
        }
        if let Some(catalog) = messages {
            fingerprint.push_str("paraglide-message-catalog");
            for hash in catalog.files.values() {
                fingerprint.push_str(hash);
            }
            if let Some(owner) = model.files.iter_mut().find(|item| item.path == file.path) {
                owner.imports.extend(
                    catalog
                        .files
                        .keys()
                        .filter(|path| path.ends_with(".json") && *path != &file.path)
                        .cloned(),
                );
                owner.imports.sort();
                owner.imports.dedup();
            }
        }
        fingerprint.push_str(&registry_packages.fingerprint(&file.path));
        let mut parts = Vec::new();
        let mut saw_screen = false;
        let mut file_reused = 0u64;
        let mut file_fresh = 0u64;
        for (name, f) in component_functions_with_defaults(file, &default_candidates) {
            let id = format!("{}#{name}", file.path);
            let reused = cache.rendered.get(&file.path).and_then(|cached| {
                if !cached.cacheable || cached.fingerprint != fingerprint {
                    return None;
                }
                cached
                    .parts
                    .iter()
                    .find(|part| part.components.iter().any(|component| component.id == id))
                    .filter(|part| {
                        preview.is_none_or(|preview| preview.dependency_current(&part.catalog))
                    })
                    .cloned()
            });
            if let Some(part) = reused {
                if let Some(table) = model.built_css_cascade.as_mut() {
                    for set in &part.cascade_candidate_sets {
                        if !table
                            .candidate_sets
                            .iter()
                            .any(|existing| existing.id == set.id)
                        {
                            table.candidate_sets.push(set.clone());
                        }
                    }
                }
                model.components.extend(part.components.iter().cloned());
                model.edges.extend(part.edges.iter().cloned());
                model.diagnostics.extend(part.diagnostics.iter().cloned());
                parts.push(part);
                file_reused += 1;
                continue;
            }
            if let Some(preview) = preview {
                preview.clear_use();
            }
            let component_start = model.components.len();
            let screen_start = model.screens.len();
            let edge_start = model.edges.len();
            let diagnostic_start = model.diagnostics.len();
            let mut slot_values = binding_signatures
                .get(&id)
                .unwrap_or(&signatures[&id])
                .clone();
            if let Some(p) = preview
                && !slot_values.iter().any(|slot| slot.name == "$previewLocale")
                && p.has_consumer(file, f)
            {
                slot_values.push(p.slot(file, f, &id));
                p.diagnostics(file, f, &slot_values, &mut model.diagnostics);
            }
            let referenced = render::Context::referenced_factories(file, f, &slot_values);
            if let Some(catalog) = messages {
                let calls = catalog.component_calls(&files, file, f, referenced.direct_calls());
                if catalog.declares(&files, file, &calls)
                    && !slot_values.iter().any(|slot| slot.name == "$previewLocale")
                {
                    slot_values.push(catalog.slot(file, f, &id));
                }
                catalog.diagnostics(
                    &files,
                    file,
                    f,
                    &calls,
                    &slot_values,
                    &mut model.diagnostics,
                );
            }
            let slot = &slot_values;
            let mut cx = render::Context {
                catalog_preview: preview,
                message_catalog: messages,
                file,
                component: Some(f),
                files: &files,
                slots: slot,
                props_object: props_object_name(file, f),
                class_render: f.kind() == "method_definition",
                stylesheet_needs_build,
                built,
                sources: &source_sheets,
                modules: modules.bindings(file, f),
                signatures: &signatures,
                items: vec![],
                item_types: BTreeMap::new(),
                table_template: false,
                bindings: vec![],
                constants: constant_env(file, f, slot),
                jsx_const_uses: Vec::new(),
                model: &mut model,
                pending_diagnostics: std::cell::RefCell::new(Vec::new()),
                registry: Some(&registry_packages),
                use_render_rule: registry_packages
                    .render_rule(&file.path)
                    .map(|(rule, _)| rule.to_owned()),
            };
            let mut root = component_root(&mut cx, f, format!("{id}@0"));
            canvas_camera::apply(&cx, f, &mut root);
            let mut initials = cx.collection_initials(f);
            let mut factories = cx.factory_initials(referenced);
            let pending = cx.pending_diagnostics.into_inner();
            push_unique_diagnostics(&mut model.diagnostics, pending);
            for slot in &mut slot_values {
                if let Some(initial) = initials.remove(&slot.id) {
                    slot.initial = Some(initial);
                }
                if let Some(initial) = factories.remove(&slot.id) {
                    slot.initial = Some(initial);
                    slot.kind = m::SlotKind::Local;
                }
            }
            if binding_signatures.contains_key(&id) {
                for (slot, public) in slot_values.iter_mut().zip(&signatures[&id]) {
                    slot.name.clone_from(&public.name);
                }
            }
            model.components.push(m::Component {
                id,
                name,
                location: file.loc(f),
                slots: slot_values,
                root,
            });
            if model.screens.len() > screen_start {
                saw_screen = true;
            }
            let catalog = match preview {
                Some(preview) => preview.dependency(&preview.snapshot_use()),
                None => catalog_preview::CatalogDependency::None,
            };
            let cascade_candidate_sets =
                cascade_candidate_sets_for(&model, &model.components[component_start..]);
            parts.push(syntax::RenderedPart {
                components: model.components[component_start..].to_vec(),
                edges: model.edges[edge_start..].to_vec(),
                diagnostics: model.diagnostics[diagnostic_start..].to_vec(),
                cascade_candidate_sets,
                catalog,
            });
            file_fresh += 1;
        }
        cache.rendered.insert(
            file.path.clone(),
            syntax::RenderedFile {
                fingerprint,
                cacheable: !saw_screen,
                parts,
            },
        );
        render_reused += file_reused;
        render_fresh += file_fresh;
        log_render_file(&file.path, file_fresh == 0, file_render_start);
    }
    if timing_enabled() {
        eprintln!(
            "{{\"kind\":\"render-reuse\",\"reused\":{},\"rendered\":{}}}",
            render_reused, render_fresh
        );
    }
    log_extract_phase("component_model_render", component_render_start);
    materialize_tanstack_tables(
        &files,
        &mut model,
        &signatures,
        &binding_signatures,
        TableStyleInputs {
            modules: &modules,
            stylesheet_needs_build,
            built,
            sources: &source_sheets,
        },
    );
    let route_discovery_start = Instant::now();
    routes::discover(&files, &mut model);
    log_extract_phase("route_discovery", route_discovery_start);
    let route_postprocess_start = Instant::now();
    let mut pending_bootstrap_diag: Option<m::Diagnostic> = None;
    if model.screens.is_empty() {
        let entry_file = &files[&entry];
        match bootstrap::discover_mounted_root(&files, entry_file, &model) {
            bootstrap::Discovery::Component(id) => {
                if let Some(c) = model.components.iter().find(|c| c.id == id) {
                    model.screens.push(m::Screen {
                        route_template: None,
                        id: c.id.clone(),
                        name: c.name.clone(),
                        route: None,
                        component: c.id.clone(),
                        layout_chain: Vec::new(),
                        origin: m::Origin::Syntax,
                        location: c.location.clone(),
                    });
                }
            }
            bootstrap::Discovery::InlineJsx { node, name } => {
                let base_id = format!("{}#{name}", entry_file.path);
                let id = if model.components.iter().any(|c| c.id == base_id) {
                    format!("{base_id}@mount@{}", node.start_byte())
                } else {
                    base_id
                };
                let preview = catalog_preview.as_ref().filter(|p| p.applies(entry_file));
                let messages =
                    message_namespace::Catalog::for_file(&message_catalogs, &files, entry_file);
                let mut cx = render::Context {
                    catalog_preview: preview,
                    message_catalog: messages,
                    file: entry_file,
                    component: None,
                    files: &files,
                    slots: &[],
                    props_object: None,
                    class_render: false,
                    stylesheet_needs_build,
                    built,
                    sources: &source_sheets,
                    modules: modules.bindings(entry_file, node),
                    signatures: &signatures,
                    items: vec![],
                    item_types: BTreeMap::new(),
                    table_template: false,
                    bindings: vec![],
                    constants: BTreeMap::new(),
                    jsx_const_uses: Vec::new(),
                    model: &mut model,
                    pending_diagnostics: std::cell::RefCell::new(Vec::new()),
                    registry: Some(&registry_packages),
                    use_render_rule: registry_packages
                        .render_rule(&entry_file.path)
                        .map(|(rule, _)| rule.to_owned()),
                };
                let root = cx.node(node, format!("{id}@0"));
                let pending = cx.pending_diagnostics.into_inner();
                push_unique_diagnostics(&mut model.diagnostics, pending);
                let location = entry_file.loc(node);
                model.components.push(m::Component {
                    id: id.clone(),
                    name: name.clone(),
                    location: location.clone(),
                    slots: Vec::new(),
                    root,
                });
                model.screens.push(m::Screen {
                    route_template: None,
                    id: id.clone(),
                    name,
                    route: None,
                    component: id,
                    layout_chain: Vec::new(),
                    origin: m::Origin::Syntax,
                    location,
                });
            }
            bootstrap::Discovery::Unresolved { reason, location } => {
                pending_bootstrap_diag = Some(m::Diagnostic {
                    code: "unresolved-bootstrap-mount".into(),
                    message: format!("{entry}: {reason}"),
                    location: Some(location),
                });
            }
            bootstrap::Discovery::None => {
                let candidates: Vec<_> = model
                    .components
                    .iter()
                    .filter(|c| c.location.file == entry)
                    .collect();
                let default_resolution = module_exports::resolve_default_export(&files, entry_file);
                if let Err(error) = &default_resolution
                    && error.reason != "module does not declare a default export"
                {
                    model.diagnostics.push(m::Diagnostic {
                        code: "unresolved-default-export".into(),
                        message: format!("{}: {}", entry, error.reason),
                        location: error.location.clone(),
                    });
                }
                let default_resolution = default_resolution.ok();
                let explicit_nonrenderable =
                    default_resolution.as_ref().is_some_and(|(target, name)| {
                        target.renderable_component_declaration(name).is_none()
                    });
                let default = default_resolution.and_then(|(target, name)| {
                    target.renderable_component_declaration(name)?;
                    let id = format!("{}#{name}", target.path);
                    model.components.iter().find(|c| c.id == id)
                });
                let exported: Vec<_> = entry_file
                    .exported_names()
                    .into_iter()
                    .filter_map(|exported| candidates.iter().find(|c| c.name == exported).copied())
                    .collect();
                let root = if explicit_nonrenderable {
                    None
                } else {
                    default
                        .or(match candidates.as_slice() {
                            [root] => Some(*root),
                            _ => None,
                        })
                        .or(match exported.as_slice() {
                            [root] => Some(*root),
                            _ => None,
                        })
                };
                if let Some(c) = root {
                    model.screens.push(m::Screen {
                        route_template: None,
                        id: c.id.clone(),
                        name: c.name.clone(),
                        route: None,
                        component: c.id.clone(),
                        layout_chain: Vec::new(),
                        origin: m::Origin::Syntax,
                        location: c.location.clone(),
                    })
                }
            }
        }
    }
    model.components.sort_by(|a, b| a.id.cmp(&b.id));
    hash_routes::apply(&files[&entry], &mut model);
    query_views::apply(&files, &entry, &mut model);
    if model.screens.is_empty()
        && let Some(diag) = pending_bootstrap_diag
    {
        model.diagnostics.push(diag);
    }
    for e in &mut model.edges {
        if let m::EdgeTarget::Route { route } = &e.to
            && model
                .screens
                .iter()
                .any(|s| s.route.as_ref() == Some(route))
        {
            e.to = m::EdgeTarget::Screen {
                screen: format!("route:{route}"),
            }
        }
    }
    model.screens.sort_by(|a, b| a.id.cmp(&b.id));
    model.edges.sort_by(|a, b| a.id.cmp(&b.id));
    model.item_schemas.sort_by(|a, b| a.id.cmp(&b.id));
    model.tokens.sort_by(|a, b| a.id.cmp(&b.id));
    log_extract_phase("route_postprocess", route_postprocess_start);
    let document_style_start = Instant::now();
    if let Some(sheet) = &built {
        model.document_style = sheet.document_style(&root_classes);
    } else {
        model.document_style = source_sheets
            .iter()
            .rev()
            .find_map(|sheet| sheet.document_style(&root_classes));
        let supplement_key = document_supplement_key(
            &files,
            &sheet_order,
            &artifact,
            stylesheet_needs_build,
            model.document_style.as_ref(),
        );
        let supplement_start = Instant::now();
        if let Some(cached) = cache
            .document_supplement
            .as_ref()
            .filter(|cached| cached.key == supplement_key)
        {
            model.document_style.clone_from(&cached.style);
        } else {
            model.document_style = if stylesheet_needs_build {
                style::document::unresolved_for_build(
                    model.document_style,
                    &files,
                    &sheet_order,
                    &artifact,
                )
            } else {
                style::document::supplement(
                    model.document_style,
                    &files,
                    &sheet_order,
                    &artifact,
                    false,
                )
            };
            cache.document_supplement = Some(syntax::CachedDocumentSupplement {
                key: supplement_key,
                style: model.document_style.clone(),
            });
        }
        record_phase("document_style_supplement", supplement_start, false);
    }
    log_extract_phase("document_style", document_style_start);
    let external_stylesheet_start = Instant::now();
    let resources = fonts::document_resources(
        project,
        artifact.first().map(Path::new),
        built_css.and_then(|input| {
            (!input.output_root.as_os_str().is_empty()).then_some(input.output_root.as_path())
        }),
        built_css
            .map(|input| input.html_files.as_slice())
            .unwrap_or(&[]),
    );
    log_extract_phase("external_stylesheet_scan", external_stylesheet_start);
    if let Some(html) = &resources.html_file
        && let Ok(html_src) = fs::read_to_string(project.join(&html.path))
        && let Some(entry_file) = files.get(&entry)
    {
        let mount_ancestors = document_mount::mount_ancestors(&html.path, &html_src, entry_file);
        if !mount_ancestors.is_empty() {
            model
                .document_style
                .get_or_insert_with(m::DocumentStyle::default)
                .mount_ancestors = mount_ancestors;
            for component in &mut model.components {
                remove_outer_ancestor_incompleteness(&mut component.root);
            }
        }
    }
    let font_face_start = Instant::now();
    if let Some(html) = resources.html_file.clone()
        && !model.files.iter().any(|file| file.path == html.path)
    {
        model.files.push(html);
    }
    let stylesheet_containers = built_css
        .map(|input| input.stylesheet_containers.as_slice())
        .unwrap_or(&[]);
    let font_key = font_intake_key(&files, &artifact, &resources, stylesheet_containers);
    let mut intake = if let Some(cached) = cache.fonts.as_ref().filter(|cached| {
        cached.key == font_key && cached_font_inputs_current(project, &cached.intake)
    }) {
        cached.intake.clone()
    } else {
        let diagnostic_start = model.diagnostics.len();
        let intake = fonts::font_faces(
            project,
            &files,
            &artifact,
            &resources,
            stylesheet_containers,
            &mut model.diagnostics,
        );
        if model.diagnostics.len() == diagnostic_start {
            cache.fonts = Some(syntax::CachedFontIntake {
                key: font_key,
                intake: intake.clone(),
            });
        } else {
            cache.fonts = None;
        }
        intake
    };
    fonts::apply_included_font_face_evidence(project, &resources, &mut intake.faces);
    for file in intake.extra_files {
        if !model
            .files
            .iter()
            .any(|existing| existing.path == file.path)
        {
            model.files.push(file);
        }
    }
    model.files.sort_by(|a, b| a.path.cmp(&b.path));
    if !stylesheet_containers.is_empty() {
        let document = model.document_style.get_or_insert_with(Default::default);
        document.stylesheet_containers = stylesheet_containers
            .iter()
            .map(|proof| m::StylesheetContainerProof {
                stylesheet: proof.stylesheet.to_string_lossy().replace('\\', "/"),
                stylesheet_sha256: proof.stylesheet_sha256.clone(),
                artifact: proof.artifact.to_string_lossy().replace('\\', "/"),
                artifact_sha256: proof.artifact_sha256.clone(),
            })
            .collect();
    }
    if !resources.external_stylesheets.is_empty() || !intake.faces.is_empty() {
        let document = model
            .document_style
            .get_or_insert_with(|| m::DocumentStyle {
                display_classes: Default::default(),
                root: None,
                body: None,
                root_font_size: None,
                color_scheme: None,
                external_stylesheets: vec![],
                remote_resources: vec![],
                page_styles: None,
                style_evidence: vec![],
                font_faces: vec![],
                stylesheet_containers: vec![],
                mount_ancestors: vec![],
            });
        document.external_stylesheets = resources.external_stylesheets.clone();
        document.remote_resources = remote_records.values().cloned().collect();
        document.font_faces = intake.faces;
        if !resources.external_stylesheets.is_empty() {
            let screens: Vec<String> = model
                .screens
                .iter()
                .map(|screen| screen.id.clone())
                .collect();
            for screen in screens {
                for href in &resources.external_stylesheets {
                    if let Some((href, path)) = remote_readable_hrefs.get(href) {
                        document.record_readable_stylesheet(
                            &screen,
                            Some(m::StyleEvidenceKind::StylesheetLink),
                            m::ReadableStylesheet {
                                href: Some(href.clone()),
                                file: Some(path.clone()),
                                cascade_file: Some(path.clone()),
                                source_start: None,
                                source_end: None,
                            },
                        );
                    } else if !remote_failed_stylesheets
                        .iter()
                        .any(|(failed, _)| failed == href)
                    {
                        let reason = remote_unknown_sheets
                            .iter()
                            .find(|sheet| sheet.href.as_deref() == Some(href.as_str()))
                            .map(|sheet| sheet.reason.clone())
                            .unwrap_or_else(|| {
                                "external stylesheet rules are unavailable without fetching"
                                    .to_owned()
                            });
                        document.record_style_evidence(
                            &screen,
                            Some(m::StyleEvidenceKind::StylesheetLink),
                            Some(m::UnreadableStylesheet {
                                href: href.clone(),
                                reason,
                            }),
                        );
                    }
                }
            }
        }
    }
    for (href, _, reason) in &resources.failed_stylesheets {
        let message = format!("{href}: {reason}");
        if !model.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stylesheet-load-failed" && diagnostic.message == message
        }) {
            model.diagnostics.push(m::Diagnostic {
                code: "stylesheet-load-failed".into(),
                message,
                location: None,
            });
        }
    }
    for (href, reason) in &remote_failed_stylesheets {
        let message = format!("{href}: {reason}");
        if !model.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stylesheet-load-failed" && diagnostic.message == message
        }) {
            model.diagnostics.push(m::Diagnostic {
                code: "stylesheet-load-failed".into(),
                message,
                location: None,
            });
        }
    }
    for (href, _, reason) in &resources.unreadable_stylesheets {
        built_unreadable.push(m::UnreadableStylesheet {
            href: href.clone(),
            reason: reason.clone(),
        });
    }
    if !built_unreadable.is_empty() {
        let screens: Vec<String> = model
            .screens
            .iter()
            .map(|screen| screen.id.clone())
            .collect();
        if !screens.is_empty() {
            let document = model.document_style.get_or_insert_with(Default::default);
            for screen in &screens {
                for entry in &built_unreadable {
                    document.record_style_evidence(
                        screen,
                        Some(m::StyleEvidenceKind::StylesheetLink),
                        Some(entry.clone()),
                    );
                }
            }
        }
    }
    if !resources.local_stylesheets.is_empty() {
        let cascade_input_paths: BTreeSet<String> = built_paths
            .iter()
            .map(|path| path.to_string_lossy().replace('\\', "/"))
            .collect();
        let screens: Vec<String> = model
            .screens
            .iter()
            .map(|screen| screen.id.clone())
            .collect();
        let document = model.document_style.get_or_insert_with(Default::default);
        for screen in screens {
            for (path, _) in &resources.local_stylesheets {
                let Ok(src) = fs::read_to_string(project.join(path)) else {
                    continue;
                };
                if dui_css::StylesheetFile::parse(path.clone(), src).is_err() {
                    continue;
                }
                document.record_readable_stylesheet(
                    &screen,
                    Some(m::StyleEvidenceKind::StylesheetLink),
                    m::ReadableStylesheet {
                        href: None,
                        file: Some(path.clone()),
                        cascade_file: cascade_input_paths.contains(path).then(|| path.clone()),
                        source_start: None,
                        source_end: None,
                    },
                );
            }
        }
    }
    if let Some(table) = model.built_css_cascade.as_mut() {
        table.unknown_sheets.extend(remote_unknown_sheets);
        table.unknown_sheets.sort_by_key(|sheet| sheet.position);
        table
            .unknown_sheets
            .dedup_by(|a, b| a.position == b.position && a.href == b.href && a.reason == b.reason);
        let mut position = table
            .unknown_sheets
            .last()
            .map_or(0, |sheet| sheet.position.saturating_add(1));
        let mut seen: BTreeSet<(String, String)> = table
            .unknown_sheets
            .iter()
            .map(|sheet| (sheet.href.clone().unwrap_or_default(), sheet.reason.clone()))
            .collect();
        let mut push_unknown = |href: String, reason: String| {
            if seen.insert((href.clone(), reason.clone())) {
                table.unknown_sheets.push(m::BuiltCssUnknownSheet {
                    position,
                    href: Some(href),
                    reason,
                    when: Vec::new(),
                });
                position = position.saturating_add(1);
            }
        };
        for entry in &built_unreadable {
            push_unknown(entry.href.clone(), entry.reason.clone());
        }
        table.unknown_sheets.sort_by_key(|sheet| sheet.position);
    }
    log_extract_phase("font_face_scan", font_face_start);
    static_selection::apply(project, &files, &mut model);
    image::apply(project, &mut model);
    model.screens.sort_by(|a, b| a.id.cmp(&b.id));
    model.components.sort_by(|a, b| a.id.cmp(&b.id));
    canonicalize_cascade_candidate_sets(&mut model);
    let validate_start = Instant::now();
    validate_or_degrade_components(&mut model, "invalid source model")?;
    log_extract_phase("validate_model", validate_start);
    log_extract_phase("extract_total", extract_start);
    Ok((model, stats, default_exports))
}

fn component_index_from_pointer(pointer: &str) -> Option<usize> {
    let rest = pointer.strip_prefix("/components/")?;
    let (index, suffix) = rest.split_once('/')?;
    if suffix.is_empty() {
        return None;
    }
    index.parse().ok()
}

fn collect_node_ids(node: &m::Node, out: &mut BTreeSet<String>) {
    out.insert(node.id().to_owned());
    for child in node.children() {
        collect_node_ids(child, out);
    }
}

pub fn validate_or_degrade_components(
    model: &mut m::SourceModel,
    label: &str,
) -> Result<(), String> {
    let max_rounds = model.components.len().saturating_add(1);
    let mut degraded = BTreeSet::new();
    for _ in 0..max_rounds {
        let errs = match m::validate(model) {
            Ok(()) => return Ok(()),
            Err(errs) => errs,
        };
        let mut offending: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        for err in &errs {
            if let Some(index) = component_index_from_pointer(&err.pointer)
                && index < model.components.len()
                && !degraded.contains(&index)
            {
                offending.entry(index).or_default().push(err.to_string());
            }
        }
        if offending.is_empty() {
            return Err(format!("{label}: {errs:?}"));
        }
        let known_files: BTreeSet<String> =
            model.files.iter().map(|file| file.path.clone()).collect();
        for (index, messages) in offending {
            degraded.insert(index);
            let summary = messages
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join("; ");
            let mut old_nodes = BTreeSet::new();
            let component = &mut model.components[index];
            collect_node_ids(&component.root, &mut old_nodes);
            let placeholder_id = format!("{}@0", component.id);
            old_nodes.remove(&placeholder_id);
            component.root = m::Node::Placeholder(m::Placeholder {
                id: placeholder_id,
                reason: format!("Unrepresentable component model: {summary}"),
                subject: Some(component.name.clone()),
                location: component.location.clone(),
            });
            let component_location = component.location.clone();
            let mut seen_ids = BTreeSet::new();
            let mut seen_names = BTreeSet::new();
            component.slots.retain_mut(|slot| {
                if slot.kind != m::SlotKind::Prop
                    || slot.id.trim().is_empty()
                    || slot.name.trim().is_empty()
                    || !seen_ids.insert(slot.id.clone())
                    || !seen_names.insert(slot.name.clone())
                {
                    return false;
                }
                slot.initial = None;
                slot.first_visit = None;
                slot.measurement = None;
                slot.ty = m::TypeRef::Unknown { text: None };
                if !known_files.contains(&slot.location.file) {
                    slot.location = component_location.clone();
                }
                true
            });
            let name = component.name.clone();
            let prefix = format!("{}@", component.id);
            model
                .edges
                .retain(|edge| !old_nodes.contains(&edge.from) && !edge.from.starts_with(&prefix));
            push_unique_diagnostics(
                &mut model.diagnostics,
                vec![m::Diagnostic {
                    code: "invalid-component-model".into(),
                    message: format!(
                        "Component `{name}` could not be represented in the source model and was replaced with a placeholder: {summary}"
                    ),
                    location: Some(component_location),
                }],
            );
        }
    }
    m::validate(model).map_err(|errs| format!("{label}: {errs:?}"))
}
