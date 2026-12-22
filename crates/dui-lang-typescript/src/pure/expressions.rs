//! Owns lowering one expression by its syntax kind.

use super::{
    Compiler, MAX_DEPTH,
    lexical::Lexical,
    opacity::{has_opaque, is_opaque},
    syntax_facts::{object_key, pure_literal},
};
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

impl<'a> Compiler<'a> {
    pub(super) fn expression(
        &mut self,
        file: &File,
        node: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> m::Expr {
        let node = unwrap_expr(node);
        if depth >= MAX_DEPTH || !self.spend() {
            return self.opaque_expr(file, node, lexical, host_active, depth);
        }
        if let Some(value) = pure_literal(file, node) {
            return m::Expr::Literal { value };
        }
        if let Some(environment) = self.environment_expression(file, node, lexical, host_active) {
            return environment;
        }
        match node.kind() {
            "undefined" => m::Expr::Undefined,
            "identifier" | "shorthand_property_identifier" => {
                let name = file.text(node);
                if name == "undefined" {
                    return m::Expr::Undefined;
                }
                if name == "document"
                    && self.static_html.is_some()
                    && self.global(file, name, lexical, host_active)
                {
                    return m::Expr::Object {
                        properties: BTreeMap::new(),
                    };
                }
                if matches!(name, "NaN" | "Infinity")
                    && self.global(file, name, lexical, host_active)
                {
                    return m::Expr::Builtin {
                        name: if name == "NaN" {
                            "nan".into()
                        } else {
                            "infinity".into()
                        },
                        arguments: vec![],
                    };
                }
                if lexical.contains(name) {
                    return m::Expr::Binding {
                        name: name.into(),
                        path: vec![],
                    };
                }
                if let Some(value) = self.host_value(file, name, host_active) {
                    return value;
                }
                if self.global(file, name, lexical, host_active)
                    && matches!(name, "Boolean" | "Number" | "String" | "encodeURIComponent")
                {
                    let parameter = m::BindingPattern::Identifier {
                        name: "value".into(),
                    };
                    let body = m::Expr::Builtin {
                        name: match name {
                            "Boolean" => "boolean",
                            "Number" => "number",
                            "String" => "string",
                            _ => "encodeURIComponent",
                        }
                        .into(),
                        arguments: vec![m::Expr::Binding {
                            name: "value".into(),
                            path: vec![],
                        }],
                    };
                    return m::Expr::Function {
                        parameters: vec![parameter],
                        body: Box::new(body),
                    };
                }
                self.symbol_expression(file, name, depth + 1)
                    .unwrap_or_else(|| self.opaque_expr(file, node, lexical, host_active, depth))
            }
            "array" => {
                let parts = children(node);
                if parts.iter().any(|part| part.kind() == "spread_element") {
                    let mut arguments = Vec::new();
                    for part in parts {
                        if part.kind() == "spread_element" {
                            let Some(value) = first(part) else {
                                return self.opaque_expr(file, node, lexical, host_active, depth);
                            };
                            arguments.push(m::Expr::Builtin {
                                name: "spread".into(),
                                arguments: vec![self.expression(
                                    file,
                                    value,
                                    lexical,
                                    host_active,
                                    depth + 1,
                                )],
                            });
                        } else {
                            arguments.push(self.expression(
                                file,
                                part,
                                lexical,
                                host_active,
                                depth + 1,
                            ));
                        }
                    }
                    return m::Expr::Builtin {
                        name: "array".into(),
                        arguments,
                    };
                }
                let mut items = Vec::new();
                for child in parts {
                    items.push(self.expression(file, child, lexical, host_active, depth + 1));
                }
                m::Expr::Array { items }
            }
            "object" => {
                let parts = children(node);
                let legacy_leading_spread = parts
                    .first()
                    .is_some_and(|part| part.kind() == "spread_element")
                    && parts.iter().skip(1).all(|part| match part.kind() {
                        "pair" => {
                            field(*part, "key")
                                .and_then(|key| object_key(file, key))
                                .is_some()
                                && field(*part, "value").is_some()
                        }
                        "shorthand_property_identifier" => true,
                        _ => false,
                    });
                if legacy_leading_spread {
                    let Some(base_value) = parts.first().and_then(|part| first(*part)) else {
                        return self.opaque_expr(file, node, lexical, host_active, depth);
                    };
                    let base = Some(Box::new(self.expression(
                        file,
                        base_value,
                        lexical,
                        host_active,
                        depth + 1,
                    )));
                    let mut properties = BTreeMap::new();
                    for child in parts.iter().skip(1) {
                        match child.kind() {
                            "pair" => {
                                let Some(key) =
                                    field(*child, "key").and_then(|key| object_key(file, key))
                                else {
                                    return self.opaque_expr(
                                        file,
                                        node,
                                        lexical,
                                        host_active,
                                        depth,
                                    );
                                };
                                let Some(value) = field(*child, "value") else {
                                    return self.opaque_expr(
                                        file,
                                        node,
                                        lexical,
                                        host_active,
                                        depth,
                                    );
                                };
                                properties.insert(
                                    key,
                                    self.expression(file, value, lexical, host_active, depth + 1),
                                );
                            }
                            "shorthand_property_identifier" => {
                                let key = file.text(*child).to_owned();
                                properties.insert(
                                    key,
                                    self.expression(file, *child, lexical, host_active, depth + 1),
                                );
                            }
                            _ => return self.opaque_expr(file, node, lexical, host_active, depth),
                        }
                    }
                    return m::Expr::Record {
                        base,
                        fields: properties,
                    };
                }
                let has_dynamic_keys = parts.iter().any(|part| {
                    part.kind() == "pair"
                        && field(*part, "key")
                            .is_some_and(|key| key.kind() == "computed_property_name")
                });
                let has_spread =
                    parts.iter().any(|part| part.kind() == "spread_element") || has_dynamic_keys;
                let mut properties = BTreeMap::new();
                let mut fragments: Vec<m::Expr> = Vec::new();
                let flush = |properties: &mut BTreeMap<String, m::Expr>,
                             fragments: &mut Vec<m::Expr>| {
                    if !properties.is_empty() {
                        fragments.push(m::Expr::Object {
                            properties: std::mem::take(properties),
                        });
                    }
                };
                for child in parts {
                    match child.kind() {
                        "pair" => {
                            let key_node = field(child, "key").unwrap_or(child);
                            let Some(value) = field(child, "value") else {
                                return self.opaque_expr(file, node, lexical, host_active, depth);
                            };
                            if key_node.kind() == "computed_property_name" {
                                let Some(key_expression) = first(key_node) else {
                                    return self.opaque_expr(
                                        file,
                                        node,
                                        lexical,
                                        host_active,
                                        depth,
                                    );
                                };
                                flush(&mut properties, &mut fragments);
                                // Computed object-literal keys are evaluated before the object is
                                // created (ECMA-262 ObjectLiteral evaluation). Keep string/number
                                // keys bounded in the objectEntry runtime instead of guessing names.
                                // https://tc39.es/ecma262/#sec-object-initializer-runtime-semantics-evaluation
                                fragments.push(m::Expr::Builtin {
                                    name: "objectEntry".into(),
                                    arguments: vec![
                                        self.expression(
                                            file,
                                            key_expression,
                                            lexical,
                                            host_active,
                                            depth + 1,
                                        ),
                                        self.expression(
                                            file,
                                            value,
                                            lexical,
                                            host_active,
                                            depth + 1,
                                        ),
                                    ],
                                });
                                continue;
                            }
                            let Some(key) = object_key(file, key_node) else {
                                return self.opaque_expr(file, node, lexical, host_active, depth);
                            };
                            properties.insert(
                                key,
                                self.expression(file, value, lexical, host_active, depth + 1),
                            );
                        }
                        "shorthand_property_identifier" => {
                            let key = file.text(child).to_owned();
                            properties.insert(
                                key,
                                self.expression(file, child, lexical, host_active, depth + 1),
                            );
                        }
                        "spread_element" if has_spread => {
                            flush(&mut properties, &mut fragments);
                            let Some(value) = first(child) else {
                                return self.opaque_expr(file, node, lexical, host_active, depth);
                            };
                            fragments.push(self.expression(
                                file,
                                value,
                                lexical,
                                host_active,
                                depth + 1,
                            ));
                        }
                        _ => return self.opaque_expr(file, node, lexical, host_active, depth),
                    }
                }
                if has_spread {
                    flush(&mut properties, &mut fragments);
                    return m::Expr::Builtin {
                        name: "object".into(),
                        arguments: fragments,
                    };
                }
                m::Expr::Object { properties }
            }
            "template_string" => {
                let parts = children(node);
                if parts.len() > 32
                    || !parts.iter().all(|part| {
                        matches!(part.kind(), "string_fragment" | "template_substitution")
                    })
                {
                    return self.opaque_expr(file, node, lexical, host_active, depth);
                }
                let mut text = m::Expr::Literal { value: "".into() };
                for part in parts {
                    let piece = if part.kind() == "string_fragment" {
                        m::Expr::Literal {
                            value: file.text(part).into(),
                        }
                    } else if let Some(value) = first(part) {
                        self.expression(file, value, lexical, host_active, depth + 1)
                    } else {
                        continue;
                    };
                    text = m::Expr::Binary {
                        operator: "+".into(),
                        left: Box::new(text),
                        right: Box::new(piece),
                    };
                }
                text
            }
            "ternary_expression" => m::Expr::Conditional {
                condition: Box::new(self.expression(
                    file,
                    field(node, "condition").unwrap_or(node),
                    lexical,
                    host_active,
                    depth + 1,
                )),
                consequent: Box::new(self.expression(
                    file,
                    field(node, "consequence").unwrap_or(node),
                    lexical,
                    host_active,
                    depth + 1,
                )),
                alternate: Box::new(self.expression(
                    file,
                    field(node, "alternative").unwrap_or(node),
                    lexical,
                    host_active,
                    depth + 1,
                )),
            },
            "unary_expression" if file.name(node, "operator") == Some("void") => {
                let value = self.expression(
                    file,
                    field(node, "argument").unwrap_or(node),
                    lexical,
                    host_active,
                    depth + 1,
                );
                if has_opaque(&value) {
                    return self.opaque_expr(file, node, lexical, host_active, depth);
                }
                m::Expr::Undefined
            }
            "unary_expression"
                if matches!(file.name(node, "operator"), Some("!" | "-" | "typeof")) =>
            {
                m::Expr::Unary {
                    operator: file.name(node, "operator").unwrap_or("!").into(),
                    value: Box::new(self.expression(
                        file,
                        field(node, "argument").unwrap_or(node),
                        lexical,
                        host_active,
                        depth + 1,
                    )),
                }
            }
            "binary_expression" => {
                let operator = file.name(node, "operator").unwrap_or("?");
                if !matches!(
                    operator,
                    "+" | "-"
                        | "*"
                        | "/"
                        | "%"
                        | "&&"
                        | "||"
                        | "??"
                        | "in"
                        | "==="
                        | "!=="
                        | "=="
                        | "!="
                        | ">"
                        | ">="
                        | "<"
                        | "<="
                ) {
                    return self.opaque_expr(file, node, lexical, host_active, depth);
                }
                m::Expr::Binary {
                    operator: operator.into(),
                    left: Box::new(self.expression(
                        file,
                        field(node, "left").unwrap_or(node),
                        lexical,
                        host_active,
                        depth + 1,
                    )),
                    right: Box::new(self.expression(
                        file,
                        field(node, "right").unwrap_or(node),
                        lexical,
                        host_active,
                        depth + 1,
                    )),
                }
            }
            "member_expression" => {
                let object_node = field(node, "object").unwrap_or(node);
                // tree-sitter-typescript currently gives a postfix non-null assertion on the
                // right operand of a binary expression wider scope than TypeScript does:
                // `a - b!.x` is shaped as `(a - b)!.x`. Reassociate only the direct,
                // unparenthesized binary shape; a parenthesized `(a - b)!.x` keeps the
                // non-null expression node below the member object and follows the generic path.
                if field(node, "optional_chain").is_none()
                    && object_node.kind() == "non_null_expression"
                    && let Some(binary) = first(object_node)
                    && binary.kind() == "binary_expression"
                {
                    let operator = file.name(binary, "operator").unwrap_or("?");
                    if !matches!(
                        operator,
                        "+" | "-"
                            | "*"
                            | "/"
                            | "%"
                            | "&&"
                            | "||"
                            | "??"
                            | "in"
                            | "==="
                            | "!=="
                            | "=="
                            | "!="
                            | ">"
                            | ">="
                            | "<"
                            | "<="
                    ) {
                        return self.opaque_expr(file, node, lexical, host_active, depth);
                    }
                    let Some(property) = file.name(node, "property") else {
                        return self.opaque_expr(file, node, lexical, host_active, depth);
                    };
                    let right_object = self.expression(
                        file,
                        field(binary, "right").unwrap_or(binary),
                        lexical,
                        host_active,
                        depth + 1,
                    );
                    return m::Expr::Binary {
                        operator: operator.into(),
                        left: Box::new(self.expression(
                            file,
                            field(binary, "left").unwrap_or(binary),
                            lexical,
                            host_active,
                            depth + 1,
                        )),
                        right: Box::new(m::Expr::Index {
                            object: Box::new(right_object),
                            key: Box::new(m::Expr::Literal {
                                value: property.into(),
                            }),
                        }),
                    };
                }
                let object = self.expression(file, object_node, lexical, host_active, depth + 1);
                if is_opaque(&object) {
                    return self.opaque_expr(file, node, lexical, host_active, depth);
                }
                let Some(property) = file.name(node, "property") else {
                    return self.opaque_expr(file, node, lexical, host_active, depth);
                };
                let key = m::Expr::Literal {
                    value: property.into(),
                };
                if field(node, "optional_chain").is_some() {
                    m::Expr::OptionalIndex {
                        object: Box::new(object),
                        key: Box::new(key),
                    }
                } else {
                    m::Expr::Index {
                        object: Box::new(object),
                        key: Box::new(key),
                    }
                }
            }
            "subscript_expression" => {
                let object = self.expression(
                    file,
                    field(node, "object").unwrap_or(node),
                    lexical,
                    host_active,
                    depth + 1,
                );
                if is_opaque(&object) {
                    return self.opaque_expr(file, node, lexical, host_active, depth);
                }
                let key = self.expression(
                    file,
                    field(node, "index").unwrap_or(node),
                    lexical,
                    host_active,
                    depth + 1,
                );
                if field(node, "optional_chain").is_some() {
                    m::Expr::OptionalIndex {
                        object: Box::new(object),
                        key: Box::new(key),
                    }
                } else {
                    m::Expr::Index {
                        object: Box::new(object),
                        key: Box::new(key),
                    }
                }
            }
            "new_expression" => {
                let Some(constructor) = field(node, "constructor").map(unwrap_expr) else {
                    return self.opaque_expr(file, node, lexical, host_active, depth);
                };
                if constructor.kind() != "identifier" {
                    return self.opaque_expr(file, node, lexical, host_active, depth);
                }
                let name = file.text(constructor);
                if !self.global(file, name, lexical, host_active) {
                    return self.opaque_expr(file, node, lexical, host_active, depth);
                }
                let arguments = field(node, "arguments")
                    .map(|arguments| {
                        children(arguments)
                            .into_iter()
                            .map(|argument| {
                                self.expression(file, argument, lexical, host_active, depth + 1)
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                match name {
                    "URL" if matches!(arguments.len(), 1 | 2) => m::Expr::Builtin {
                        name: "url.create".into(),
                        arguments,
                    },
                    "URLSearchParams" if arguments.len() <= 1 => m::Expr::Builtin {
                        name: "urlSearchParams".into(),
                        arguments,
                    },
                    "Set" if arguments.len() <= 1 => m::Expr::Builtin {
                        name: "set".into(),
                        arguments,
                    },
                    "Map" if arguments.len() <= 1 => m::Expr::Builtin {
                        name: "map.create".into(),
                        arguments,
                    },
                    _ => self.opaque_expr(file, node, lexical, host_active, depth),
                }
            }
            "arrow_function" | "function_expression" => self
                .function_node(file, node, lexical.clone(), host_active, depth + 1)
                .unwrap_or_else(|| self.opaque_expr(file, node, lexical, host_active, depth)),
            "call_expression" => self
                .call_expression(file, node, lexical, host_active, depth + 1)
                .unwrap_or_else(|| self.opaque_expr(file, node, lexical, host_active, depth)),
            _ => self.opaque_expr(file, node, lexical, host_active, depth),
        }
    }
}
