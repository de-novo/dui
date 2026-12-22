//! Owns the initial value a React context gives its consumers.

use super::{
    derived_values::pure_zero_arg_initializer,
    provider, pure, render,
    symbols::{Files, literal, symbol},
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

pub(crate) fn context_object_initial(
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
    let Some(body) = crate::symbols::returned(hook).filter(|node| node.kind() == "call_expression")
    else {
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
