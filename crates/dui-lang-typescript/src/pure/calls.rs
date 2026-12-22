//! Owns lowering a call to a built-in operation or a project function.

use super::{
    Compiler, MAX_DEPTH,
    binding_patterns::binding_pattern,
    lexical::Lexical,
    opacity::{has_opaque, is_opaque},
    react_api::{react_api, react_hook_call},
    regex_subset::regex_test_object,
    syntax_facts::{object_key, pure_literal, static_member_chain},
};
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

fn meta_selector_name(selector: &str) -> Option<String> {
    let inner = selector
        .trim()
        .strip_prefix("meta[name=")?
        .strip_suffix(']')?;
    if inner.len() < 2 {
        return None;
    }
    let quote = inner.as_bytes()[0];
    if !matches!(quote, b'\'' | b'"') || inner.as_bytes()[inner.len() - 1] != quote {
        return None;
    }
    let name = &inner[1..inner.len() - 1];
    (!name.is_empty() && !name.contains(['\'', '"', ']'])).then(|| name.to_owned())
}

impl<'a> Compiler<'a> {
    fn regex_argument(
        &mut self,
        file: &File,
        node: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::Expr> {
        let node = unwrap_expr(node);
        if node.kind() != "regex" {
            return Some(self.expression(file, node, lexical, host_active, depth + 1));
        }
        let pattern = file.text(field(node, "pattern")?);
        let flags = field(node, "flags")
            .map(|flags| file.text(flags))
            .unwrap_or("");
        regex_test_object(pattern, flags)?;
        let mut properties = BTreeMap::new();
        properties.insert(
            "$duiPureRegex".into(),
            m::Expr::Literal { value: true.into() },
        );
        properties.insert(
            "pattern".into(),
            m::Expr::Literal {
                value: pattern.into(),
            },
        );
        properties.insert(
            "global".into(),
            m::Expr::Literal {
                value: (flags == "g").into(),
            },
        );
        Some(m::Expr::Object { properties })
    }

    pub(super) fn call_expression(
        &mut self,
        file: &File,
        node: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::Expr> {
        if depth >= MAX_DEPTH || node.kind() != "call_expression" || !self.spend() {
            return None;
        }
        let function = field(node, "function")?;
        let argument_nodes = children(field(node, "arguments")?);
        if let Some((local, _api)) = react_api(file, function, &["forwardRef", "memo"])
            && !lexical.contains(&local)
        {
            if argument_nodes.len() != 1 {
                return None;
            }
            let wrapped = self.expression(file, argument_nodes[0], lexical, host_active, depth + 1);
            // These React wrappers are transparent for static rendering: the wrapped render
            // function is the evidence, while wrapper identity metadata stays outside the model.
            return matches!(wrapped, m::Expr::Function { .. }).then_some(wrapped);
        }
        if let Some((local, api)) =
            react_api(file, function, &["createElement", "jsx", "jsxs", "jsxDEV"])
            && !lexical.contains(&local)
        {
            let automatic = matches!(api.as_str(), "jsx" | "jsxs" | "jsxDEV");
            let arity_ok = if automatic {
                argument_nodes.len() == 2
            } else {
                argument_nodes.len() >= 2
            };
            if !arity_ok
                || argument_nodes
                    .iter()
                    .any(|argument| argument.kind() == "spread_element")
            {
                return None;
            }
            let tag = self.expression(file, argument_nodes[0], lexical, host_active, depth + 1);
            let props_node = unwrap_expr(argument_nodes[1]);
            let props = if props_node.kind() == "null" {
                m::Expr::Object {
                    properties: BTreeMap::new(),
                }
            } else {
                self.expression(file, props_node, lexical, host_active, depth + 1)
            };
            let child_nodes = &argument_nodes[2..];
            let children = if automatic || child_nodes.is_empty() {
                m::Expr::Undefined
            } else if child_nodes.len() == 1 {
                self.expression(file, child_nodes[0], lexical, host_active, depth + 1)
            } else {
                m::Expr::Builtin {
                    name: "array".into(),
                    arguments: child_nodes
                        .iter()
                        .map(|child| self.expression(file, *child, lexical, host_active, depth + 1))
                        .collect(),
                }
            };
            if has_opaque(&tag) || has_opaque(&props) || has_opaque(&children) {
                return None;
            }
            return Some(m::Expr::Builtin {
                name: if automatic {
                    "react.jsx".into()
                } else {
                    "react.createElement".into()
                },
                arguments: vec![tag, props, children],
            });
        }
        if let Some((local, _api)) = react_api(file, function, &["useContext"])
            && !lexical.contains(&local)
        {
            if argument_nodes.len() != 1 {
                return None;
            }
            let argument = unwrap_expr(argument_nodes[0]);
            if argument.kind() != "identifier" || lexical.contains(file.text(argument)) {
                return None;
            }
            let (context, target, declaration) =
                crate::provider::definition(self.files, file, file.text(argument))?;
            let call = field(declaration, "value").map(unwrap_expr)?;
            let arguments_node = field(call, "arguments")?;
            let default = if let Some(default_node) = children(arguments_node).first() {
                let value =
                    self.expression(target, *default_node, &Lexical::default(), false, depth + 1);
                if has_opaque(&value) {
                    None
                } else {
                    Some(Box::new(value))
                }
            } else {
                Some(Box::new(m::Expr::Undefined))
            };
            return Some(m::Expr::Context {
                context,
                path: vec![],
                default,
            });
        }
        if self.first_visit_hooks
            && react_hook_call(file, node, &["useMemo"])
            && let Some(callback) = argument_nodes.first().map(|node| unwrap_expr(*node))
            && matches!(callback.kind(), "arrow_function" | "function_expression")
            && field(callback, "parameters")
                .is_none_or(|parameters| children(parameters).is_empty())
        {
            let callee =
                self.function_node(file, callback, lexical.clone(), host_active, depth + 1)?;
            return Some(m::Expr::Call {
                callee: Box::new(callee),
                arguments: vec![],
            });
        }
        let arguments = |compiler: &mut Self| {
            argument_nodes
                .iter()
                .map(|argument| {
                    if argument.kind() == "spread_element"
                        && let Some(value) = first(*argument)
                    {
                        // Function-call spread uses the same bounded iterable evidence as array
                        // spread; expansion flattens only proven arrays and keeps others unknown.
                        // https://tc39.es/ecma262/#sec-argumentlistevaluation
                        return m::Expr::Builtin {
                            name: "spread".into(),
                            arguments: vec![compiler.expression(
                                file,
                                value,
                                lexical,
                                host_active,
                                depth + 1,
                            )],
                        };
                    }
                    compiler.expression(file, *argument, lexical, host_active, depth + 1)
                })
                .collect::<Vec<_>>()
        };
        if function.kind() == "identifier" {
            let name = file.text(function);
            if self.global(file, name, lexical, host_active) {
                match (name, argument_nodes.len()) {
                    ("Number", 1) => {
                        return Some(m::Expr::Builtin {
                            name: "number".into(),
                            arguments: arguments(self),
                        });
                    }
                    ("encodeURIComponent" | "Boolean" | "String", 1) => {
                        return Some(m::Expr::Builtin {
                            name: match name {
                                "encodeURIComponent" => "encodeURIComponent".into(),
                                "Boolean" => "boolean".into(),
                                _ => "string".into(),
                            },
                            arguments: arguments(self),
                        });
                    }
                    _ => {}
                }
            }
        }
        if function.kind() == "member_expression" {
            let property = file.name(function, "property")?;
            let receiver_node = field(function, "object")?;
            if property == "querySelector"
                && argument_nodes.len() == 1
                && unwrap_expr(receiver_node).kind() == "identifier"
                && file.text(unwrap_expr(receiver_node)) == "document"
                && self.static_html.is_some()
                && let Some(selector) = pure_literal(file, unwrap_expr(argument_nodes[0]))
                    .and_then(|value| value.as_str().map(str::to_owned))
                && let Some(name) = meta_selector_name(&selector)
            {
                let html = self.static_html.as_deref().unwrap_or("");
                return match crate::static_selection::html_meta(html, &name) {
                    crate::static_selection::MetaRead::Value(content) => {
                        let mut properties = BTreeMap::new();
                        properties.insert(
                            "content".into(),
                            m::Expr::Literal {
                                value: content.into(),
                            },
                        );
                        Some(m::Expr::Object { properties })
                    }
                    crate::static_selection::MetaRead::Absent => Some(m::Expr::Literal {
                        value: serde_json::Value::Null,
                    }),
                    crate::static_selection::MetaRead::Competing => None,
                };
            }
            if unwrap_expr(receiver_node).kind() == "identifier"
                && file.text(unwrap_expr(receiver_node)) == "Object"
                && self.global(file, "Object", lexical, host_active)
                && property == "entries"
                && argument_nodes.len() == 1
            {
                let (object_file, object, direct) =
                    self.static_object_literal(file, unwrap_expr(argument_nodes[0]))?;
                let object_lexical = if direct {
                    lexical.clone()
                } else {
                    Lexical::default()
                };
                let mut seen = BTreeSet::new();
                let mut items = Vec::new();
                for child in children(object) {
                    if child.kind() != "pair" {
                        return None;
                    }
                    let key_node = field(child, "key")?;
                    if key_node.kind() == "computed_property_name" {
                        return None;
                    }
                    let key = object_key(object_file, key_node)?;
                    // Array-index keys sort before string keys in JavaScript, and duplicate or
                    // `__proto__` properties have additional object-literal ordering semantics.
                    // Those cases stay outside this exact source-order subset.
                    if key == "__proto__"
                        || (!key.is_empty()
                            && key.bytes().all(|byte| byte.is_ascii_digit())
                            && (key == "0" || !key.starts_with('0')))
                        || !seen.insert(key.clone())
                        || items.len() >= 64
                    {
                        return None;
                    }
                    let value = self.expression(
                        object_file,
                        field(child, "value")?,
                        &object_lexical,
                        host_active,
                        depth + 1,
                    );
                    if has_opaque(&value) {
                        return None;
                    }
                    items.push(m::Expr::Array {
                        items: vec![m::Expr::Literal { value: key.into() }, value],
                    });
                }
                return Some(m::Expr::Array { items });
            }
            if unwrap_expr(receiver_node).kind() == "identifier"
                && file.text(unwrap_expr(receiver_node)) == "Number"
                && self.global(file, "Number", lexical, host_active)
                && matches!(property, "isInteger" | "isFinite")
                && argument_nodes.len() == 1
            {
                return Some(m::Expr::Builtin {
                    name: format!("number.{property}"),
                    arguments: arguments(self),
                });
            }
            if unwrap_expr(receiver_node).kind() == "identifier"
                && file.text(unwrap_expr(receiver_node)) == "Array"
                && self.global(file, "Array", lexical, host_active)
                && property == "isArray"
                && argument_nodes.len() == 1
            {
                return Some(m::Expr::Builtin {
                    name: "array.isArray".into(),
                    arguments: arguments(self),
                });
            }
            if unwrap_expr(receiver_node).kind() == "identifier"
                && file.text(unwrap_expr(receiver_node)) == "JSON"
                && self.global(file, "JSON", lexical, host_active)
                && property == "stringify"
                && argument_nodes.len() == 1
            {
                return Some(m::Expr::Builtin {
                    name: "json.stringify".into(),
                    arguments: arguments(self),
                });
            }
            if unwrap_expr(receiver_node).kind() == "identifier"
                && file.text(unwrap_expr(receiver_node)) == "Math"
                && self.global(file, "Math", lexical, host_active)
            {
                let arity = match property {
                    "round" | "abs" | "ceil" | "floor" | "sqrt" => Some(1),
                    "min" | "max" | "hypot" => Some(usize::MAX),
                    _ => None,
                };
                if let Some(arity) = arity
                    && (arity == usize::MAX || argument_nodes.len() == arity)
                {
                    return Some(m::Expr::Builtin {
                        name: format!("math.{property}"),
                        arguments: arguments(self),
                    });
                }
            }
            // `Object.prototype.hasOwnProperty.call(object, key)` is the static, own-key
            // predicate from ECMA-262 OrdinaryHasOwnProperty. Pure-runtime objects are closed
            // data graphs, so field membership is exact; open host objects evaluate unknown.
            // https://tc39.es/ecma262/#sec-object.prototype.hasownproperty
            // https://tc39.es/ecma262/#sec-function.prototype.call
            if property == "call" && argument_nodes.len() == 2 {
                let receiver_chain = static_member_chain(file, unwrap_expr(receiver_node));
                if receiver_chain
                    .as_deref()
                    .is_some_and(|chain| chain == ["Object", "prototype", "hasOwnProperty"])
                {
                    return Some(m::Expr::Builtin {
                        name: "objectHas".into(),
                        arguments: vec![
                            self.expression(
                                file,
                                argument_nodes[0],
                                lexical,
                                host_active,
                                depth + 1,
                            ),
                            self.expression(
                                file,
                                argument_nodes[1],
                                lexical,
                                host_active,
                                depth + 1,
                            ),
                        ],
                    });
                }
            }
            if property == "test" && argument_nodes.len() == 1 {
                let receiver_node = unwrap_expr(receiver_node);
                if receiver_node.kind() == "regex" {
                    let pattern = file.text(field(receiver_node, "pattern")?);
                    let flags = field(receiver_node, "flags")
                        .map(|flags| file.text(flags))
                        .unwrap_or("");
                    let regex = regex_test_object(pattern, flags)?;
                    let input =
                        self.expression(file, argument_nodes[0], lexical, host_active, depth + 1);
                    return Some(m::Expr::Builtin {
                        name: "regexTest".into(),
                        arguments: vec![regex, input],
                    });
                }
                return None;
            }
            let optional_method = field(function, "optional_chain").is_some();
            // A continuous optional chain short-circuits all following calls, not only the
            // method carrying `?.` (ECMA-262 ChainEvaluation). Lower the bounded two-call
            // string chain `value?.split(separator).filter(callback)` as one nullish branch;
            // compiling each method independently would incorrectly call `filter` on undefined.
            // https://tc39.es/ecma262/#sec-optional-chaining-evaluation
            if !optional_method
                && property == "filter"
                && argument_nodes.len() == 1
                && unwrap_expr(receiver_node).kind() == "call_expression"
            {
                let split_call = unwrap_expr(receiver_node);
                if let Some(split_function) = field(split_call, "function")
                    && split_function.kind() == "member_expression"
                    && field(split_function, "optional_chain").is_some()
                    && file.name(split_function, "property") == Some("split")
                    && children(field(split_call, "arguments")?).len() == 1
                {
                    let base_node = field(split_function, "object")?;
                    let base = self.expression(file, base_node, lexical, host_active, depth + 1);
                    let separator = self.expression(
                        file,
                        children(field(split_call, "arguments")?)[0],
                        lexical,
                        host_active,
                        depth + 1,
                    );
                    let split = m::Expr::Builtin {
                        name: "split".into(),
                        arguments: vec![base.clone(), separator],
                    };
                    let callback =
                        self.expression(file, argument_nodes[0], lexical, host_active, depth + 1);
                    if !is_opaque(&callback) {
                        let filtered = m::Expr::Builtin {
                            name: "filter".into(),
                            arguments: vec![split, callback],
                        };
                        let nullish = m::Expr::Binary {
                            operator: "||".into(),
                            left: Box::new(m::Expr::Binary {
                                operator: "===".into(),
                                left: Box::new(base.clone()),
                                right: Box::new(m::Expr::Literal {
                                    value: serde_json::Value::Null,
                                }),
                            }),
                            right: Box::new(m::Expr::Binary {
                                operator: "===".into(),
                                left: Box::new(base),
                                right: Box::new(m::Expr::Undefined),
                            }),
                        };
                        return Some(m::Expr::Conditional {
                            condition: Box::new(nullish),
                            consequent: Box::new(m::Expr::Undefined),
                            alternate: Box::new(filtered),
                        });
                    }
                }
            }
            if !optional_method
                && property == "map"
                && argument_nodes.len() == 1
                && unwrap_expr(receiver_node).kind() == "call_expression"
            {
                let filter_call = unwrap_expr(receiver_node);
                if let Some(filter_function) = field(filter_call, "function")
                    && filter_function.kind() == "member_expression"
                    && field(filter_function, "optional_chain").is_some()
                    && file.name(filter_function, "property") == Some("filter")
                    && children(field(filter_call, "arguments")?).len() == 1
                {
                    let base_node = field(filter_function, "object")?;
                    let base = self.expression(file, base_node, lexical, host_active, depth + 1);
                    let filter_callback = self.expression(
                        file,
                        children(field(filter_call, "arguments")?)[0],
                        lexical,
                        host_active,
                        depth + 1,
                    );
                    let map_callback =
                        self.expression(file, argument_nodes[0], lexical, host_active, depth + 1);
                    if !is_opaque(&filter_callback) && !is_opaque(&map_callback) {
                        let filtered = m::Expr::Builtin {
                            name: "filter".into(),
                            arguments: vec![base.clone(), filter_callback],
                        };
                        let mapped = m::Expr::Builtin {
                            name: "map".into(),
                            arguments: vec![filtered, map_callback],
                        };
                        let nullish = m::Expr::Binary {
                            operator: "||".into(),
                            left: Box::new(m::Expr::Binary {
                                operator: "===".into(),
                                left: Box::new(base.clone()),
                                right: Box::new(m::Expr::Literal {
                                    value: serde_json::Value::Null,
                                }),
                            }),
                            right: Box::new(m::Expr::Binary {
                                operator: "===".into(),
                                left: Box::new(base),
                                right: Box::new(m::Expr::Undefined),
                            }),
                        };
                        return Some(m::Expr::Conditional {
                            condition: Box::new(nullish),
                            consequent: Box::new(m::Expr::Undefined),
                            alternate: Box::new(mapped),
                        });
                    }
                }
            }
            let receiver = self.expression(file, receiver_node, lexical, host_active, depth + 1);
            if optional_method && property == "trim" && argument_nodes.is_empty() {
                let nullish = m::Expr::Binary {
                    operator: "||".into(),
                    left: Box::new(m::Expr::Binary {
                        operator: "===".into(),
                        left: Box::new(receiver.clone()),
                        right: Box::new(m::Expr::Literal {
                            value: serde_json::Value::Null,
                        }),
                    }),
                    right: Box::new(m::Expr::Binary {
                        operator: "===".into(),
                        left: Box::new(receiver.clone()),
                        right: Box::new(m::Expr::Undefined),
                    }),
                };
                return Some(m::Expr::Conditional {
                    condition: Box::new(nullish),
                    consequent: Box::new(m::Expr::Undefined),
                    alternate: Box::new(m::Expr::Builtin {
                        name: "trim".into(),
                        arguments: vec![receiver],
                    }),
                });
            }
            if optional_method && property != "find" {
                return None;
            }
            if property == "getBoundingClientRect"
                && argument_nodes.is_empty()
                && self.element_rects
            {
                return Some(m::Expr::Builtin {
                    name: "elementRect".into(),
                    arguments: vec![receiver],
                });
            }
            match property {
                "get" if argument_nodes.len() == 1 => {
                    return Some(m::Expr::Builtin {
                        name: "get".into(),
                        arguments: vec![
                            receiver,
                            self.expression(
                                file,
                                argument_nodes[0],
                                lexical,
                                host_active,
                                depth + 1,
                            ),
                        ],
                    });
                }
                "add" if argument_nodes.len() == 1 => {
                    return Some(m::Expr::Builtin {
                        name: "setAdd".into(),
                        arguments: vec![
                            receiver,
                            self.expression(
                                file,
                                argument_nodes[0],
                                lexical,
                                host_active,
                                depth + 1,
                            ),
                        ],
                    });
                }
                "has" if argument_nodes.len() == 1 => {
                    return Some(m::Expr::Builtin {
                        name: "setHas".into(),
                        arguments: vec![
                            receiver,
                            self.expression(
                                file,
                                argument_nodes[0],
                                lexical,
                                host_active,
                                depth + 1,
                            ),
                        ],
                    });
                }
                "sort" if argument_nodes.len() <= 1 => {
                    let mut all = vec![receiver];
                    if let Some(compare) = argument_nodes.first() {
                        let compare =
                            self.expression(file, *compare, lexical, host_active, depth + 1);
                        if is_opaque(&compare) {
                            return None;
                        }
                        all.push(compare);
                    }
                    return Some(m::Expr::Builtin {
                        name: "sort".into(),
                        arguments: all,
                    });
                }
                "trim" | "toLowerCase" | "toUpperCase" if argument_nodes.is_empty() => {
                    return Some(m::Expr::Builtin {
                        name: property.into(),
                        arguments: vec![receiver],
                    });
                }
                "toFixed" if argument_nodes.len() <= 1 => {
                    let mut all = vec![receiver];
                    all.extend(arguments(self));
                    return Some(m::Expr::Builtin {
                        name: "number.toFixed".into(),
                        arguments: all,
                    });
                }
                "startsWith" | "endsWith" | "charAt" if argument_nodes.len() == 1 => {
                    return Some(m::Expr::Builtin {
                        name: property.into(),
                        arguments: vec![
                            receiver,
                            self.expression(
                                file,
                                argument_nodes[0],
                                lexical,
                                host_active,
                                depth + 1,
                            ),
                        ],
                    });
                }
                "match" if argument_nodes.len() == 1 => {
                    let pattern = self.regex_argument(
                        file,
                        argument_nodes[0],
                        lexical,
                        host_active,
                        depth + 1,
                    )?;
                    return Some(m::Expr::Builtin {
                        name: "match".into(),
                        arguments: vec![receiver, pattern],
                    });
                }
                "replace" if argument_nodes.len() == 2 => {
                    let pattern = self.regex_argument(
                        file,
                        argument_nodes[0],
                        lexical,
                        host_active,
                        depth + 1,
                    )?;
                    let replacement =
                        self.expression(file, argument_nodes[1], lexical, host_active, depth + 1);
                    return Some(m::Expr::Builtin {
                        name: "replace".into(),
                        arguments: vec![receiver, pattern, replacement],
                    });
                }
                "slice" if argument_nodes.len() <= 2 => {
                    let mut all = vec![receiver];
                    all.extend(arguments(self));
                    return Some(m::Expr::Builtin {
                        name: "slice".into(),
                        arguments: all,
                    });
                }
                "find" | "map" | "filter" | "some" | "every" | "flatMap"
                    if argument_nodes.len() == 1 =>
                {
                    let callback =
                        self.expression(file, argument_nodes[0], lexical, host_active, depth + 1);
                    if is_opaque(&callback) {
                        return None;
                    }
                    let call = m::Expr::Builtin {
                        name: property.into(),
                        arguments: vec![receiver.clone(), callback],
                    };
                    if optional_method {
                        return Some(m::Expr::Conditional {
                            condition: Box::new(m::Expr::Binary {
                                operator: "!=".into(),
                                left: Box::new(receiver),
                                right: Box::new(m::Expr::Literal {
                                    value: serde_json::Value::Null,
                                }),
                            }),
                            consequent: Box::new(call),
                            alternate: Box::new(m::Expr::Undefined),
                        });
                    }
                    return Some(call);
                }
                "reduce" if matches!(argument_nodes.len(), 1 | 2) => {
                    let mut callback_lexical = lexical.clone();
                    if argument_nodes.len() == 2
                        && unwrap_expr(argument_nodes[1]).kind() == "object"
                        && let Some(callback_node) =
                            argument_nodes.first().map(|node| unwrap_expr(*node))
                        && let Some(parameters) = field(callback_node, "parameters")
                        && let Some(first_parameter) = children(parameters).first()
                        && let Some((m::BindingPattern::Identifier { name }, _)) =
                            binding_pattern(file, *first_parameter)
                    {
                        // A reduce accumulator created from this call's fresh object literal has
                        // no pre-existing alias. Copying on indexed writes is therefore exactly
                        // JavaScript's observable result inside this bounded callback.
                        callback_lexical.copy_mutable_objects.insert(name);
                    }
                    let callback = self.expression(
                        file,
                        argument_nodes[0],
                        &callback_lexical,
                        host_active,
                        depth + 1,
                    );
                    if is_opaque(&callback) {
                        return None;
                    }
                    let mut all = vec![receiver, callback];
                    if argument_nodes.len() == 2 {
                        all.push(self.expression(
                            file,
                            argument_nodes[1],
                            lexical,
                            host_active,
                            depth + 1,
                        ));
                    }
                    return Some(m::Expr::Builtin {
                        name: "reduce".into(),
                        arguments: all,
                    });
                }
                "toSorted" if argument_nodes.len() <= 1 => {
                    let mut all = vec![receiver];
                    if let Some(compare) = argument_nodes.first() {
                        let compare =
                            self.expression(file, *compare, lexical, host_active, depth + 1);
                        if is_opaque(&compare) {
                            return None;
                        }
                        all.push(compare);
                    }
                    return Some(m::Expr::Builtin {
                        name: "toSorted".into(),
                        arguments: all,
                    });
                }
                "reverse" if argument_nodes.is_empty() => {
                    // `reverse` mutates its receiver in JavaScript. Only a fresh array literal
                    // (the idiom is `[...items].reverse()`) can be lowered as a pure copy.
                    if unwrap_expr(receiver_node).kind() != "array" {
                        return None;
                    }
                    return Some(m::Expr::Builtin {
                        name: "reverse".into(),
                        arguments: vec![receiver],
                    });
                }
                "keys" if argument_nodes.is_empty() => {
                    return Some(m::Expr::Builtin {
                        name: "keys".into(),
                        arguments: vec![receiver],
                    });
                }
                "findIndex" if argument_nodes.len() == 1 => {
                    let callback =
                        self.expression(file, argument_nodes[0], lexical, host_active, depth + 1);
                    if is_opaque(&callback) {
                        return None;
                    }
                    return Some(m::Expr::Builtin {
                        name: "findIndex".into(),
                        arguments: vec![receiver, callback],
                    });
                }
                "indexOf" if matches!(argument_nodes.len(), 1 | 2) => {
                    let mut all = vec![receiver];
                    all.extend(arguments(self));
                    return Some(m::Expr::Builtin {
                        name: property.into(),
                        arguments: all,
                    });
                }
                "split" if matches!(argument_nodes.len(), 1 | 2) => {
                    let separator = self.regex_argument(
                        file,
                        argument_nodes[0],
                        lexical,
                        host_active,
                        depth + 1,
                    )?;
                    let mut all = vec![receiver, separator];
                    if argument_nodes.len() == 2 {
                        all.push(self.expression(
                            file,
                            argument_nodes[1],
                            lexical,
                            host_active,
                            depth + 1,
                        ));
                    }
                    return Some(m::Expr::Builtin {
                        name: "split".into(),
                        arguments: all,
                    });
                }
                "includes" | "at" | "join" if argument_nodes.len() == 1 => {
                    let mut all = vec![receiver];
                    all.extend(arguments(self));
                    return Some(m::Expr::Builtin {
                        name: property.into(),
                        arguments: all,
                    });
                }
                "join" if argument_nodes.is_empty() => {
                    return Some(m::Expr::Builtin {
                        name: "join".into(),
                        arguments: vec![receiver],
                    });
                }
                _ => {}
            }
        }
        if matches!(
            function.kind(),
            "member_expression" | "subscript_expression"
        ) {
            return None;
        }
        let callee = self.expression(file, function, lexical, host_active, depth + 1);
        if is_opaque(&callee) {
            return None;
        }
        let arguments = arguments(self);
        if !self.first_visit_hooks && arguments.iter().any(has_opaque) {
            return None;
        }
        if let m::Expr::Function { parameters, .. } = &callee {
            let has_spread = argument_nodes
                .iter()
                .any(|argument| argument.kind() == "spread_element");
            let missing_required = !has_spread
                && parameters.iter().enumerate().any(|(index, parameter)| {
                    index >= arguments.len()
                        && !matches!(
                            parameter,
                            m::BindingPattern::Default { .. } | m::BindingPattern::Rest { .. }
                        )
                });
            if missing_required {
                return None;
            }
        }
        Some(m::Expr::Call {
            callee: Box::new(callee),
            arguments,
        })
    }
}
