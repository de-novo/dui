//! Owns the initial value a React context gives its consumers.

use super::{
    derived_values::SlotReads,
    provider, pure, render,
    symbols::{Files, literal, returned, symbol},
    syntax::{File, children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use serde_json::json;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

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
                            closed_syntax_expr(files, file, value, depth + 1)
                                .unwrap_or_else(|| opaque(file.text(value))),
                        );
                    }
                    "shorthand_property_identifier" => {
                        let name = file.text(child);
                        properties.insert(name.into(), opaque(name));
                    }
                    "method_definition" | "arrow_function" | "function_expression" => {
                        if let Some(key) = child
                            .child_by_field_name("name")
                            .and_then(|key| render::object_key(file, key))
                        {
                            properties.insert(key, opaque(file.text(child)));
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
            compiler
                .compile_render_expression(file, n)
                .or_else(|| Some(opaque(file.text(n))))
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
            let no_slots = SlotReads {
                file,
                slots: &[],
                props_object: None,
            };
            if let Some(expr) = no_slots.pure_initializer(files, initial, &mut ignored) {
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

/// A hook that returns `useContext(context)` and the object its only provider passes.
struct ContextHook<'a> {
    files: &'a Files,
    file: &'a File,
    provided: Ast<'a>,
    default_locale: Option<String>,
}

/// Initial values of the context fields `call` destructures, by field name.
pub(crate) fn context_object_initial(
    files: &Files,
    file: &File,
    call: Ast<'_>,
    component_id: &str,
    destructured: &[String],
) -> BTreeMap<String, m::Expr> {
    let Some(hook) = context_hook(files, file, call) else {
        return BTreeMap::new();
    };
    children(hook.provided)
        .into_iter()
        .filter_map(|property| {
            let (key, value) = match property.kind() {
                "shorthand_property_identifier" => {
                    (hook.file.text(property).to_owned(), Some(property))
                }
                "pair" => (
                    render::object_key(hook.file, field(property, "key")?)?,
                    field(property, "value").map(unwrap_expr),
                ),
                _ => return None,
            };
            if !destructured.contains(&key) {
                return None;
            }
            let initial = value
                .and_then(|value| hook.field_initial(value, component_id, destructured))
                .or_else(|| hook.default_locale_of(&key))
                .or_else(|| value.map(|value| opaque(hook.file.text(value))))?;
            Some((key, initial))
        })
        .collect()
}

fn context_hook<'a>(files: &'a Files, file: &'a File, call: Ast<'_>) -> Option<ContextHook<'a>> {
    let callee = field(call, "function").filter(|node| node.kind() == "identifier")?;
    let (hook_file, hook_name) = symbol(files, file, file.text(callee))?;
    let hook = hook_file
        .declarations()
        .into_iter()
        .find(|node| hook_file.name(*node, "name") == Some(hook_name))?;
    let body = returned(hook).filter(|node| node.kind() == "call_expression")?;
    let function = field(body, "function")?;
    let uses_context = hook_file
        .bindings
        .get(hook_file.text(function))
        .is_some_and(|(module, export)| module == "react" && export == "useContext")
        || (function.kind() == "member_expression"
            && hook_file.name(function, "property") == Some("useContext"));
    if !uses_context {
        return None;
    }
    let context_name = hook_file.text(field(body, "arguments").and_then(first)?);
    provider::identity(files, hook_file, context_name)?;
    let provided = sole_provider_value(hook_file, &format!("{context_name}.Provider"))
        .filter(|value| value.kind() == "object")?;
    Some(ContextHook {
        files,
        file: hook_file,
        provided,
        default_locale: create_context_default_string(hook_file, "locale"),
    })
}

/// The `value` of the provider elements named `tag`, when the file passes exactly one.
fn sole_provider_value<'a>(file: &'a File, tag: &str) -> Option<Ast<'a>> {
    let mut provided = None;
    let mut pending = vec![file.tree.root_node()];
    while let Some(node) = pending.pop() {
        let open = match node.kind() {
            "jsx_element" => Some(field(node, "open_tag").unwrap_or(node)),
            "jsx_self_closing_element" => Some(node),
            _ => None,
        };
        if let Some(open) = open.filter(|open| file.name(*open, "name") == Some(tag)) {
            for attribute in open.children_by_field_name("attribute", &mut open.walk()) {
                let parts = children(attribute);
                if let [key, value, ..] = parts.as_slice()
                    && file.text(*key) == "value"
                    && provided.replace(unwrap_expr(*value)).is_some()
                {
                    return None;
                }
            }
        }
        pending.extend(children(node));
    }
    provided
}

impl ContextHook<'_> {
    fn field_initial(
        &self,
        value: Ast<'_>,
        component_id: &str,
        destructured: &[String],
    ) -> Option<m::Expr> {
        match value.kind() {
            "identifier" | "shorthand_property_identifier" => self
                .provider_state(self.file.text(value))
                .or_else(|| closed_syntax_expr(self.files, self.file, value, 0)),
            "subscript_expression" => {
                let object = field(value, "object").filter(|node| node.kind() == "identifier")?;
                let index = field(value, "index").filter(|node| node.kind() == "identifier")?;
                let catalog = const_object_expr(self.files, self.file, self.file.text(object))?;
                let index = self.file.text(index);
                let key = if destructured.iter().any(|name| name == index) {
                    m::Expr::Slot {
                        slot: format!("{component_id}.{index}"),
                        path: Vec::new(),
                    }
                } else {
                    self.provider_state(index)
                        .or_else(|| self.default_locale_of(index))
                        .unwrap_or_else(|| opaque(index))
                };
                Some(m::Expr::Index {
                    object: Box::new(catalog),
                    key: Box::new(key),
                })
            }
            _ => closed_syntax_expr(self.files, self.file, value, 0),
        }
    }

    fn provider_state(&self, name: &str) -> Option<m::Expr> {
        provider_state_initial(self.files, self.file, self.provided, name)
    }

    fn default_locale_of(&self, key: &str) -> Option<m::Expr> {
        let locale = self.default_locale.as_ref().filter(|_| key == "locale")?;
        Some(m::Expr::Literal {
            value: json!(locale),
        })
    }
}

fn opaque(text: &str) -> m::Expr {
    m::Expr::Opaque {
        text: text.into(),
        reads: vec![],
    }
}
