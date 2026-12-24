//! Owns evaluating expressions.

use super::{
    interpreter::Interpreter,
    operators::{binary, unary},
    syntax::{children, field, first_named, js_string, named_children},
    value::{Env, Function, Host, Scope, V, js_string_value, object_key, truthiness},
};
use std::{collections::BTreeMap, rc::Rc};
use tree_sitter::Node as Ast;

impl<'a> Interpreter<'a> {
    pub(super) fn global_value(&self, name: &str) -> V<'a> {
        if let Some(value) = Env::get(&self.global, name) {
            return value;
        }
        match name {
            "undefined" => V::Undefined,
            "NaN" => V::Number(f64::NAN),
            "Infinity" => V::Number(f64::INFINITY),
            "document" => V::Host(Host::Document),
            "window" | "globalThis" => V::Host(Host::Window),
            "localStorage" => V::Host(Host::LocalStorage),
            "navigator" => V::Host(Host::Navigator),
            "location" => V::Host(Host::Location),
            "matchMedia" => V::Host(Host::MatchMedia),
            "encodeURIComponent" => V::Host(Host::EncodeUriComponent),
            "decodeURIComponent" => V::Host(Host::DecodeUriComponent),
            "Array" => V::Host(Host::ArrayConstructor),
            "Object" => V::Host(Host::ObjectConstructor),
            "String" => V::Host(Host::StringConstructor),
            "Number" => V::Host(Host::NumberConstructor),
            "Boolean" => V::Host(Host::BooleanConstructor),
            "URLSearchParams" | "URL" => V::unknown(format!(
                "host constructor {name} is only available through new"
            )),
            _ => V::unknown(format!("unknown global `{name}`")),
        }
    }

    fn eval_member(&mut self, node: Ast<'a>, scope: &Scope<'a>) -> V<'a> {
        let Some(object_node) = field(node, "object") else {
            return self.unknown(node, scope);
        };
        let Some(property_node) = field(node, "property") else {
            return self.unknown(node, scope);
        };
        let object = self.eval(object_node, scope);
        if matches!(object, V::Null | V::Undefined) && field(node, "optional_chain").is_some() {
            return V::Undefined;
        }
        self.get_property(&object, scope.text(property_node), scope.src, node)
    }

    fn eval_subscript(&mut self, node: Ast<'a>, scope: &Scope<'a>) -> V<'a> {
        let Some(object_node) = field(node, "object") else {
            return self.unknown(node, scope);
        };
        let Some(index_node) = field(node, "index") else {
            return self.unknown(node, scope);
        };
        let object = self.eval(object_node, scope);
        let key_value = self.eval(index_node, scope);
        let position = match key_value {
            V::Number(index) if index >= 0.0 => Some(index as usize),
            _ => None,
        };
        let item = match &object {
            V::Object(fields) => match object_key(key_value) {
                Some(key) => fields.borrow().get(&key).cloned(),
                None => return V::unknown("unproven object key"),
            },
            V::Array(items) => match position {
                Some(index) => items.borrow().get(index).cloned(),
                None => return V::unknown("unproven array index"),
            },
            V::String(text) => match position {
                Some(index) => text.chars().nth(index).map(|c| V::String(c.to_string())),
                None => return V::unknown("unproven string index"),
            },
            V::ElementList(items) => match position {
                Some(index) => items.get(index).copied().map(V::Element),
                None => return V::unknown("unproven element-list index"),
            },
            V::Unknown(reason) => return V::unknown(reason.clone()),
            _ => return V::unknown("unsupported indexed access"),
        };
        item.unwrap_or(V::Undefined)
    }

    fn eval_object(&mut self, node: Ast<'a>, scope: &Scope<'a>) -> V<'a> {
        let mut fields = BTreeMap::new();
        for child in named_children(node) {
            match child.kind() {
                "pair" => {
                    let Some(key_node) = field(child, "key") else {
                        return self.unknown(node, scope);
                    };
                    let key = match key_node.kind() {
                        "string" => js_string(scope.text(key_node)),
                        "number" | "property_identifier" | "identifier" => {
                            scope.text(key_node).to_owned()
                        }
                        _ => return self.unknown(node, scope),
                    };
                    let Some(value_node) = field(child, "value") else {
                        return self.unknown(node, scope);
                    };
                    let value = self.eval(value_node, scope);
                    fields.insert(key, value);
                }
                "shorthand_property_identifier" => {
                    let name = scope.text(child).to_owned();
                    let value = self.eval(child, scope);
                    fields.insert(name, value);
                }
                "method_definition" | "spread_element" => return self.unknown(node, scope),
                _ => {}
            }
        }
        V::object(fields)
    }

    fn eval_array(&mut self, node: Ast<'a>, scope: &Scope<'a>) -> V<'a> {
        let mut items = Vec::new();
        for child in named_children(node) {
            if child.kind() == "spread_element" {
                let Some(value_node) = first_named(child) else {
                    return self.unknown(node, scope);
                };
                match self.eval(value_node, scope) {
                    V::Array(values) => items.extend(values.borrow().iter().cloned()),
                    V::ElementList(values) => items.extend(values.into_iter().map(V::Element)),
                    _ => return self.unknown(node, scope),
                }
            } else {
                items.push(self.eval(child, scope));
            }
        }
        V::array(items)
    }

    pub(super) fn function_value(&self, node: Ast<'a>, scope: &Scope<'a>) -> V<'a> {
        let Some(body) = field(node, "body") else {
            return self.unknown(node, scope);
        };
        let expression_body = body.kind() != "statement_block";
        let is_async = children(node).iter().any(|child| child.kind() == "async");
        V::Function(Rc::new(Function {
            parameters: parameter_names(node, scope),
            body,
            expression_body,
            scope: scope.clone(),
            is_async,
        }))
    }

    fn eval_binary(&mut self, node: Ast<'a>, scope: &Scope<'a>) -> V<'a> {
        let (Some(left_node), Some(right_node)) = (field(node, "left"), field(node, "right"))
        else {
            return self.unknown(node, scope);
        };
        let operator = field(node, "operator")
            .or_else(|| node.child(1))
            .map_or("", |operator| scope.text(operator));
        let left = self.eval(left_node, scope);
        let left_decides = match operator {
            "&&" | "||" => match truthiness(&left) {
                Some(truth) => truth == (operator == "||"),
                None => return V::unknown(format!("unproven condition in {operator}")),
            },
            "??" => !matches!(left, V::Null | V::Undefined),
            _ => return binary(operator, &left, &self.eval(right_node, scope)),
        };
        if left_decides {
            left
        } else {
            self.eval(right_node, scope)
        }
    }

    fn eval_ternary(&mut self, node: Ast<'a>, scope: &Scope<'a>) -> V<'a> {
        let Some(condition) = field(node, "condition") else {
            return self.unknown(node, scope);
        };
        let arm = match truthiness(&self.eval(condition, scope)) {
            Some(true) => "consequence",
            Some(false) => "alternative",
            None => return V::unknown("unproven conditional expression"),
        };
        field(node, arm).map_or(V::Undefined, |arm| self.eval(arm, scope))
    }

    fn eval_unary(&mut self, node: Ast<'a>, scope: &Scope<'a>) -> V<'a> {
        let Some(argument) = field(node, "argument") else {
            return self.unknown(node, scope);
        };
        let operator = field(node, "operator").map_or("", |operator| scope.text(operator));
        unary(operator, &self.eval(argument, scope))
    }

    fn eval_template(&mut self, node: Ast<'a>, scope: &Scope<'a>) -> V<'a> {
        let mut out = String::new();
        for child in children(node) {
            match child.kind() {
                "string_fragment" | "escape_sequence" => {
                    out.push_str(&js_string(scope.text(child)))
                }
                "template_substitution" => {
                    let Some(expr) = first_named(child) else {
                        return self.unknown(node, scope);
                    };
                    let value = self.eval(expr, scope);
                    let Some(text) = js_string_value(&value) else {
                        return V::unknown("unproven template substitution");
                    };
                    out.push_str(&text);
                }
                "`" | "${" | "}" => {}
                _ => {}
            }
        }
        V::String(out)
    }

    pub(super) fn eval(&mut self, node: Ast<'a>, scope: &Scope<'a>) -> V<'a> {
        if !self.spend() {
            return V::unknown("script analysis work budget exceeded");
        }
        let node = if node.kind() == "parenthesized_expression" {
            first_named(node).unwrap_or(node)
        } else {
            node
        };
        match node.kind() {
            "number" => scope
                .text(node)
                .replace('_', "")
                .parse::<f64>()
                .map(V::Number)
                .unwrap_or_else(|_| V::unknown("unsupported number literal")),
            "string" => V::String(js_string(scope.text(node))),
            "true" => V::Bool(true),
            "false" => V::Bool(false),
            "null" => V::Null,
            "undefined" => V::Undefined,
            "identifier" | "shorthand_property_identifier" => {
                Env::get(&scope.env, scope.text(node))
                    .unwrap_or_else(|| self.global_value(scope.text(node)))
            }
            "array" => self.eval_array(node, scope),
            "object" => self.eval_object(node, scope),
            "arrow_function" | "function_expression" => self.function_value(node, scope),
            "member_expression" => self.eval_member(node, scope),
            "subscript_expression" => self.eval_subscript(node, scope),
            "binary_expression" => self.eval_binary(node, scope),
            "assignment_expression" => self.eval_assignment(node, scope),
            "call_expression" => self.eval_call(node, scope),
            "new_expression" => self.eval_new(node, scope),
            "template_string" => self.eval_template(node, scope),
            "ternary_expression" => self.eval_ternary(node, scope),
            "unary_expression" => self.eval_unary(node, scope),
            "update_expression" => self.eval_update(node, scope),
            "sequence_expression" => {
                let mut result = V::Undefined;
                for child in named_children(node) {
                    result = self.eval(child, scope);
                }
                result
            }
            "regex" | "regex_pattern" => V::unknown("regular expressions are opaque"),
            "await_expression" => {
                V::unknown("async continuations are outside the first-visit model")
            }
            _ => self.unknown(node, scope),
        }
    }
}

/// Names the parameters in order. A pattern gets a name no script can use.
fn parameter_names<'a>(function: Ast<'a>, scope: &Scope<'a>) -> Vec<String> {
    let mut names = Vec::new();
    if let Some(parameter) = field(function, "parameter")
        && parameter.kind() == "identifier"
    {
        names.push(scope.text(parameter).to_owned());
    }
    for child in field(function, "parameters")
        .map(named_children)
        .unwrap_or_default()
    {
        let binding = if child.kind() == "assignment_pattern" {
            field(child, "left")
        } else {
            Some(child)
        };
        names.push(match binding.filter(|name| name.kind() == "identifier") {
            Some(name) => scope.text(name).to_owned(),
            None => format!("$unsupported{}", names.len()),
        });
    }
    names
}
