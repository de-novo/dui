//! Owns evaluating expressions.

use super::{
    interpreter::Interpreter,
    syntax::{children, field, first_named, js_string, named_children, node_text},
    value::{
        Env, EnvRef, Function, Host, V, js_string_value, loose_equal, numeric, strict_equal,
        truthiness,
    },
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use tree_sitter::Node as Ast;

impl<'a> Interpreter<'a> {
    fn env_value(&mut self, name: &str) -> V<'a> {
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

    fn eval_member(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        let Some(object_node) = field(node, "object") else {
            return self.unknown(node, src);
        };
        let Some(property_node) = field(node, "property") else {
            return self.unknown(node, src);
        };
        let object = self.eval(object_node, env, src);
        if matches!(object, V::Null | V::Undefined) && field(node, "optional_chain").is_some() {
            return V::Undefined;
        }
        self.get_property(&object, node_text(src, property_node), src, node)
    }

    fn eval_subscript(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        let Some(object_node) = field(node, "object") else {
            return self.unknown(node, src);
        };
        let Some(index_node) = field(node, "index") else {
            return self.unknown(node, src);
        };
        let object = self.eval(object_node, env, src);
        let key_value = self.eval(index_node, env, src);
        match object {
            V::Object(fields) => {
                let Some(key) = self.object_key(key_value) else {
                    return V::unknown("unproven object key");
                };
                fields.borrow().get(&key).cloned().unwrap_or(V::Undefined)
            }
            V::Array(items) => match key_value {
                V::Number(index) if index >= 0.0 => items
                    .borrow()
                    .get(index as usize)
                    .cloned()
                    .unwrap_or(V::Undefined),
                _ => V::unknown("unproven array index"),
            },
            V::String(text) => match key_value {
                V::Number(index) if index >= 0.0 => text
                    .chars()
                    .nth(index as usize)
                    .map(|c| V::String(c.to_string()))
                    .unwrap_or(V::Undefined),
                _ => V::unknown("unproven string index"),
            },
            V::ElementList(items) => match key_value {
                V::Number(index) if index >= 0.0 => items
                    .get(index as usize)
                    .copied()
                    .map(V::Element)
                    .unwrap_or(V::Undefined),
                _ => V::unknown("unproven element-list index"),
            },
            V::Unknown(reason) => V::unknown(reason),
            _ => V::unknown("unsupported indexed access"),
        }
    }

    fn eval_object(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        let mut fields = BTreeMap::new();
        for child in named_children(node) {
            match child.kind() {
                "pair" => {
                    let Some(key_node) = field(child, "key") else {
                        return self.unknown(node, src);
                    };
                    let key = match key_node.kind() {
                        "string" => js_string(node_text(src, key_node)),
                        "number" | "property_identifier" | "identifier" => {
                            node_text(src, key_node).to_owned()
                        }
                        _ => return self.unknown(node, src),
                    };
                    let Some(value_node) = field(child, "value") else {
                        return self.unknown(node, src);
                    };
                    let value = self.eval(value_node, env, src);
                    fields.insert(key, value);
                }
                "shorthand_property_identifier" => {
                    let name = node_text(src, child).to_owned();
                    let value = self.eval(child, env, src);
                    fields.insert(name, value);
                }
                "method_definition" | "spread_element" => return self.unknown(node, src),
                _ => {}
            }
        }
        V::Object(Rc::new(RefCell::new(fields)))
    }

    fn eval_array(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        let mut items = Vec::new();
        for child in named_children(node) {
            if child.kind() == "spread_element" {
                let Some(value_node) = first_named(child) else {
                    return self.unknown(node, src);
                };
                match self.eval(value_node, env, src) {
                    V::Array(values) => items.extend(values.borrow().iter().cloned()),
                    V::ElementList(values) => items.extend(values.into_iter().map(V::Element)),
                    _ => return self.unknown(node, src),
                }
            } else {
                items.push(self.eval(child, env, src));
            }
        }
        V::Array(Rc::new(RefCell::new(items)))
    }

    pub(super) fn function_value(
        &mut self,
        node: Ast<'a>,
        env: &EnvRef<'a>,
        src: &'a str,
    ) -> V<'a> {
        let mut parameters = Vec::new();
        if let Some(parameter) = field(node, "parameter")
            && parameter.kind() == "identifier"
        {
            parameters.push(node_text(src, parameter).to_owned());
        }
        if let Some(list) = field(node, "parameters") {
            for child in named_children(list) {
                if child.kind() == "identifier" {
                    parameters.push(node_text(src, child).to_owned());
                } else if child.kind() == "assignment_pattern"
                    && let Some(left) = field(child, "left")
                    && left.kind() == "identifier"
                {
                    parameters.push(node_text(src, left).to_owned());
                } else {
                    parameters.push(format!("$unsupported{}", parameters.len()));
                }
            }
        }
        let Some(body) = field(node, "body") else {
            return self.unknown(node, src);
        };
        let expression_body = body.kind() != "statement_block";
        let is_async = children(node).iter().any(|child| child.kind() == "async");
        V::Function(Rc::new(Function {
            parameters,
            body,
            expression_body,
            env: env.clone(),
            is_async,
            source: src,
        }))
    }

    fn eval_binary(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        let Some(left_node) = field(node, "left") else {
            return self.unknown(node, src);
        };
        let Some(right_node) = field(node, "right") else {
            return self.unknown(node, src);
        };
        let operator = field(node, "operator")
            .map(|op| node_text(src, op).to_owned())
            .or_else(|| node.child(1).map(|op| node_text(src, op).to_owned()))
            .unwrap_or_default();
        if operator == "&&" || operator == "||" {
            let left = self.eval(left_node, env, src);
            let Some(truth) = truthiness(&left) else {
                return V::unknown(format!("unproven condition in {operator}"));
            };
            return if (operator == "&&" && !truth) || (operator == "||" && truth) {
                left
            } else {
                self.eval(right_node, env, src)
            };
        }
        if operator == "??" {
            let left = self.eval(left_node, env, src);
            if left.is_unknown() {
                return left;
            }
            return if matches!(left, V::Null | V::Undefined) {
                self.eval(right_node, env, src)
            } else {
                left
            };
        }
        let left = self.eval(left_node, env, src);
        let right = self.eval(right_node, env, src);
        if left.is_unknown() || right.is_unknown() {
            return V::unknown(format!("unproven operand in {operator}"));
        }
        match operator.as_str() {
            "+" => {
                if matches!(left, V::String(_)) || matches!(right, V::String(_)) {
                    match (js_string_value(&left), js_string_value(&right)) {
                        (Some(a), Some(b)) => V::String(format!("{a}{b}")),
                        _ => V::unknown("unproven string concatenation"),
                    }
                } else if let (V::Number(a), V::Number(b)) = (&left, &right) {
                    V::Number(a + b)
                } else {
                    V::unknown("unsupported + operands")
                }
            }
            "-" | "*" | "/" | "%" => {
                let a = numeric(&left);
                let b = numeric(&right);
                match (a, b) {
                    (Some(a), Some(b)) => V::Number(match operator.as_str() {
                        "-" => a - b,
                        "*" => a * b,
                        "/" => a / b,
                        _ => a % b,
                    }),
                    _ => V::unknown("unsupported numeric operands"),
                }
            }
            "===" => strict_equal(&left, &right)
                .map(V::Bool)
                .unwrap_or_else(|| V::unknown("unproven strict equality")),
            "!==" => strict_equal(&left, &right)
                .map(|equal| V::Bool(!equal))
                .unwrap_or_else(|| V::unknown("unproven strict equality")),
            "==" => loose_equal(&left, &right)
                .map(V::Bool)
                .unwrap_or_else(|| V::unknown("unproven equality")),
            "!=" => loose_equal(&left, &right)
                .map(|equal| V::Bool(!equal))
                .unwrap_or_else(|| V::unknown("unproven equality")),
            "<" | "<=" | ">" | ">=" => {
                let ordering = match (&left, &right) {
                    (V::Number(a), V::Number(b)) => a.partial_cmp(b),
                    (V::String(a), V::String(b)) => Some(a.cmp(b)),
                    _ => None,
                };
                match ordering {
                    Some(ordering) => V::Bool(match operator.as_str() {
                        "<" => ordering.is_lt(),
                        "<=" => ordering.is_lt() || ordering.is_eq(),
                        ">" => ordering.is_gt(),
                        _ => ordering.is_gt() || ordering.is_eq(),
                    }),
                    None => V::unknown("unsupported comparison operands"),
                }
            }
            "in" => match (&left, &right) {
                (V::String(key), V::Object(fields)) => V::Bool(fields.borrow().contains_key(key)),
                _ => V::unknown("unsupported `in` operands"),
            },
            "instanceof" => V::unknown("prototype-chain checks are host type evidence"),
            _ => V::unknown(format!("unsupported operator {operator}")),
        }
    }

    fn eval_assignment(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        let Some(left) = field(node, "left") else {
            return self.unknown(node, src);
        };
        let Some(right) = field(node, "right") else {
            return self.unknown(node, src);
        };
        let operator = node
            .child(1)
            .map(|operator| node_text(src, operator).to_owned())
            .unwrap_or_else(|| "=".into());
        let right_value = self.eval(right, env, src);
        let mut assign = true;
        let value = if operator == "=" {
            right_value
        } else {
            let current = self.eval(left, env, src);
            match operator.as_str() {
                "+=" => {
                    if matches!(current, V::String(_)) || matches!(right_value, V::String(_)) {
                        match (js_string_value(&current), js_string_value(&right_value)) {
                            (Some(left), Some(right)) => V::String(format!("{left}{right}")),
                            _ => V::unknown("unproven compound string assignment"),
                        }
                    } else if let (V::Number(left), V::Number(right)) = (&current, &right_value) {
                        V::Number(left + right)
                    } else {
                        V::unknown("unsupported compound assignment operands")
                    }
                }
                "-=" | "*=" | "/=" | "%=" => match (numeric(&current), numeric(&right_value)) {
                    (Some(left), Some(right)) => V::Number(match operator.as_str() {
                        "-=" => left - right,
                        "*=" => left * right,
                        "/=" => left / right,
                        _ => left % right,
                    }),
                    _ => V::unknown("unsupported compound numeric assignment"),
                },
                "??=" => match current {
                    V::Null | V::Undefined => right_value,
                    V::Unknown(_) => V::unknown("unproven nullish assignment condition"),
                    _ => {
                        assign = false;
                        current
                    }
                },
                "||=" => match truthiness(&current) {
                    Some(false) => right_value,
                    Some(true) => {
                        assign = false;
                        current
                    }
                    None => V::unknown("unproven logical assignment condition"),
                },
                "&&=" => match truthiness(&current) {
                    Some(true) => right_value,
                    Some(false) => {
                        assign = false;
                        current
                    }
                    None => V::unknown("unproven logical assignment condition"),
                },
                _ => V::unknown(format!("unsupported assignment operator {operator}")),
            }
        };
        if !assign {
            return value;
        }
        match left.kind() {
            "identifier" => {
                let name = node_text(src, left);
                if !Env::assign(env, name, value.clone()) {
                    Env::define(env, name, value.clone());
                }
                value
            }
            "member_expression" => {
                let Some(object_node) = field(left, "object") else {
                    return self.unknown(node, src);
                };
                let Some(property_node) = field(left, "property") else {
                    return self.unknown(node, src);
                };
                let object = self.eval(object_node, env, src);
                let property = node_text(src, property_node).to_owned();
                if self.set_property(object.clone(), &property, value.clone()) {
                    value
                } else {
                    self.invalidate_assignment_target(object, &property);
                    self.unknown(node, src)
                }
            }
            "subscript_expression" => {
                let Some(object_node) = field(left, "object") else {
                    return self.unknown(node, src);
                };
                let Some(index_node) = field(left, "index") else {
                    return self.unknown(node, src);
                };
                let object = self.eval(object_node, env, src);
                let key_value = self.eval(index_node, env, src);
                match object {
                    V::Object(fields) => {
                        if let Some(key) = self.object_key(key_value) {
                            fields.borrow_mut().insert(key, value.clone());
                            value
                        } else {
                            self.unknown(node, src)
                        }
                    }
                    V::Array(items) => {
                        if let V::Number(index) = key_value
                            && index >= 0.0
                        {
                            let mut items = items.borrow_mut();
                            let index = index as usize;
                            if index >= items.len() {
                                items.resize(index + 1, V::Undefined);
                            }
                            items[index] = value.clone();
                            value
                        } else {
                            self.unknown(node, src)
                        }
                    }
                    _ => self.unknown(node, src),
                }
            }
            _ => self.unknown(node, src),
        }
    }

    fn eval_template(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        let mut out = String::new();
        for child in children(node) {
            match child.kind() {
                "string_fragment" | "escape_sequence" => {
                    out.push_str(&js_string(node_text(src, child)))
                }
                "template_substitution" => {
                    let Some(expr) = first_named(child) else {
                        return self.unknown(node, src);
                    };
                    let value = self.eval(expr, env, src);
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

    pub(super) fn eval(&mut self, node: Ast<'a>, env: &EnvRef<'a>, src: &'a str) -> V<'a> {
        if !self.spend() {
            return V::unknown("script analysis work budget exceeded");
        }
        let node = if node.kind() == "parenthesized_expression" {
            first_named(node).unwrap_or(node)
        } else {
            node
        };
        match node.kind() {
            "number" => node_text(src, node)
                .replace('_', "")
                .parse::<f64>()
                .map(V::Number)
                .unwrap_or_else(|_| V::unknown("unsupported number literal")),
            "string" => V::String(js_string(node_text(src, node))),
            "true" => V::Bool(true),
            "false" => V::Bool(false),
            "null" => V::Null,
            "undefined" => V::Undefined,
            "identifier" | "shorthand_property_identifier" => Env::get(env, node_text(src, node))
                .unwrap_or_else(|| self.env_value(node_text(src, node))),
            "array" => self.eval_array(node, env, src),
            "object" => self.eval_object(node, env, src),
            "arrow_function" | "function_expression" => self.function_value(node, env, src),
            "member_expression" => self.eval_member(node, env, src),
            "subscript_expression" => self.eval_subscript(node, env, src),
            "binary_expression" => self.eval_binary(node, env, src),
            "assignment_expression" => self.eval_assignment(node, env, src),
            "call_expression" => self.eval_call(node, env, src),
            "new_expression" => self.eval_new(node, env, src),
            "template_string" => self.eval_template(node, env, src),
            "ternary_expression" => {
                let Some(condition_node) = field(node, "condition") else {
                    return self.unknown(node, src);
                };
                let condition = self.eval(condition_node, env, src);
                match truthiness(&condition) {
                    Some(true) => field(node, "consequence")
                        .map(|arm| self.eval(arm, env, src))
                        .unwrap_or(V::Undefined),
                    Some(false) => field(node, "alternative")
                        .map(|arm| self.eval(arm, env, src))
                        .unwrap_or(V::Undefined),
                    None => V::unknown("unproven conditional expression"),
                }
            }
            "unary_expression" => {
                let Some(argument) = field(node, "argument") else {
                    return self.unknown(node, src);
                };
                let operator = field(node, "operator")
                    .map(|op| node_text(src, op).to_owned())
                    .unwrap_or_default();
                let value = self.eval(argument, env, src);
                match operator.as_str() {
                    "!" => truthiness(&value)
                        .map(|truth| V::Bool(!truth))
                        .unwrap_or_else(|| V::unknown("unproven ! operand")),
                    "-" => numeric(&value)
                        .map(|number| V::Number(-number))
                        .unwrap_or_else(|| V::unknown("unproven unary - operand")),
                    "+" => numeric(&value)
                        .map(V::Number)
                        .unwrap_or_else(|| V::unknown("unproven unary + operand")),
                    "typeof" => V::String(value.type_name().into()),
                    "void" => V::Undefined,
                    _ => V::unknown(format!("unsupported unary operator {operator}")),
                }
            }
            "sequence_expression" => {
                let mut result = V::Undefined;
                for child in named_children(node) {
                    result = self.eval(child, env, src);
                }
                result
            }
            "update_expression" => {
                let Some(argument) = field(node, "argument") else {
                    return self.unknown(node, src);
                };
                if argument.kind() != "identifier" {
                    return self.unknown(node, src);
                }
                let name = node_text(src, argument);
                let old = self.env_value(name);
                let Some(number) = numeric(&old) else {
                    return V::unknown("unproven update operand");
                };
                let operator = field(node, "operator")
                    .map(|op| node_text(src, op).to_owned())
                    .unwrap_or_default();
                let delta = if operator == "++" { 1.0 } else { -1.0 };
                let new = V::Number(number + delta);
                if !Env::assign(env, name, new.clone()) {
                    Env::define(env, name, new.clone());
                }
                new
            }
            "regex" | "regex_pattern" => V::unknown("regular expressions are opaque"),
            "await_expression" => {
                V::unknown("async continuations are outside the first-visit model")
            }
            _ => self.unknown(node, src),
        }
    }
}
