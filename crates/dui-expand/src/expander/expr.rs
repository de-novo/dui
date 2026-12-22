//! Evaluates one expression in a scope.

use super::state::Expander;
use crate::media_query::media_query_matches;
use crate::options::ResourceAvailability;
use crate::runtime::element::function_content_from_node;
use crate::runtime::js_number::{js_number, type_of};
use crate::runtime::js_value::{
    array_items, is_object, is_scalar, runtime_number, runtime_string, same_json,
    scalar_strict_equal, truthy,
};
use crate::runtime::json::{exact_json_runtime, input_json_runtime, lookup_path};
use crate::runtime::style_input::merged_excluded_keys;
use crate::runtime::value::{Eval, NodeContent, PureFunction, RuntimeObject, RuntimeValue, Scope};
use dui_core::source_model as sm;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

impl<'a> Expander<'a> {
    pub(crate) fn length_px(value: &sm::Length, initial_font_size: f64) -> Option<f64> {
        match value.unit {
            sm::LengthUnit::Px | sm::LengthUnit::Pt | sm::LengthUnit::Dp => Some(value.value),
            sm::LengthUnit::Rem | sm::LengthUnit::Em => Some(value.value * initial_font_size),
            _ => None,
        }
    }

    pub(crate) fn eval_expr(
        &mut self,
        expr: &sm::Expr,
        scope: &Scope,
        list_limit: Option<usize>,
        budget: &mut usize,
    ) -> Eval {
        if *budget == 0 {
            return Eval::unknown();
        }
        *budget -= 1;
        match expr {
            sm::Expr::ViewportMatches {
                min_width,
                max_width,
            } => {
                let Some(viewport) = scope.viewport else {
                    return Eval::unknown();
                };
                if let Some(min) = min_width {
                    let Some(px) = Self::length_px(min, viewport.initial_font_size) else {
                        return Eval::unknown();
                    };
                    if viewport.width < px {
                        return Eval::known(RuntimeValue::Bool(false));
                    }
                }
                if let Some(max) = max_width {
                    let Some(px) = Self::length_px(max, viewport.initial_font_size) else {
                        return Eval::unknown();
                    };
                    if viewport.width > px {
                        return Eval::known(RuntimeValue::Bool(false));
                    }
                }
                Eval::known(RuntimeValue::Bool(true))
            }
            sm::Expr::ViewportWidth => scope
                .viewport
                .map(|viewport| Eval::known(RuntimeValue::Number(viewport.width)))
                .unwrap_or_else(Eval::unknown),
            sm::Expr::ViewportHeight => scope
                .viewport
                .and_then(|viewport| viewport.height)
                .map(|height| Eval::known(RuntimeValue::Number(height)))
                .unwrap_or_else(Eval::unknown),
            sm::Expr::ViewportMedia { query } => scope
                .viewport
                .and_then(|viewport| media_query_matches(query, viewport))
                .map(|matches| Eval::known(RuntimeValue::Bool(matches)))
                .unwrap_or_else(Eval::unknown),
            sm::Expr::Environment { fact, resource } => match fact {
                sm::EnvironmentFact::Language => self
                    .values
                    .environment
                    .language
                    .as_ref()
                    .map(|language| Eval::known(RuntimeValue::String(language.clone())))
                    .unwrap_or_else(Eval::unknown),
                sm::EnvironmentFact::Languages => self
                    .values
                    .environment
                    .language
                    .as_ref()
                    .map(|language| {
                        Eval::known(RuntimeValue::Array(vec![RuntimeValue::String(
                            language.clone(),
                        )]))
                    })
                    .unwrap_or_else(Eval::unknown),
                sm::EnvironmentFact::ResourceAvailability => resource
                    .as_ref()
                    .and_then(|resource| self.values.environment.resources.get(resource))
                    .and_then(|availability| match availability {
                        ResourceAvailability::Loaded | ResourceAvailability::Failed => Some(
                            Eval::known(RuntimeValue::String(availability.as_str().to_owned())),
                        ),
                        ResourceAvailability::Unknown => None,
                    })
                    .unwrap_or_else(Eval::unknown),
            },
            sm::Expr::Literal { value } => Eval::known(exact_json_runtime(value)),
            sm::Expr::StaticAsset { sha256, .. } => self
                .values
                .assets
                .get(sha256)
                .map(|value| Eval::known(exact_json_runtime(value)))
                .unwrap_or_else(Eval::unknown),
            sm::Expr::RegistryClass { .. } => Eval::unknown(),
            sm::Expr::SelectRows {
                source,
                field,
                equals,
                first,
            } => {
                let rows = self.eval_expr(source, scope, None, budget);
                if !rows.known {
                    return rows;
                }
                let Some(rows) = array_items(&rows.value) else {
                    return Eval::unknown();
                };
                if rows.len() > 2048 {
                    return Eval::unknown();
                }
                let expected = self.eval_expr(equals, scope, None, budget);
                if !expected.known || !is_scalar(&expected.value) {
                    return Eval::unknown();
                }
                let mut matches = Vec::new();
                for row in &rows {
                    let actual = lookup_path(row, std::slice::from_ref(field));
                    if !actual.known || !is_scalar(&actual.value) {
                        return Eval::unknown();
                    }
                    if !scalar_strict_equal(&actual.value, &expected.value) {
                        continue;
                    }
                    if *first {
                        return Eval::known(row.clone());
                    }
                    matches.push(row.clone());
                }
                if *first {
                    Eval::known(RuntimeValue::Undefined)
                } else {
                    Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(matches))))
                }
            }
            sm::Expr::MapPairs { source } => {
                let source = self.eval_expr(source, scope, None, budget);
                if !source.known {
                    return source;
                }
                let Some(items) = array_items(&source.value) else {
                    return Eval::unknown();
                };
                if items.len() > 2048 {
                    return Eval::unknown();
                }
                let mut pairs: Vec<(String, RuntimeValue)> = Vec::new();
                for entry in items {
                    let Some(pair) = array_items(&entry) else {
                        return Eval::unknown();
                    };
                    if pair.len() != 2 {
                        return Eval::unknown();
                    }
                    let RuntimeValue::String(key) = &pair[0] else {
                        return Eval::unknown();
                    };
                    if let Some((_, value)) = pairs.iter_mut().find(|(pair_key, _)| pair_key == key)
                    {
                        *value = pair[1].clone();
                    } else {
                        pairs.push((key.clone(), pair[1].clone()));
                    }
                }
                Eval::known(RuntimeValue::Array(
                    pairs
                        .into_iter()
                        .map(|(key, value)| {
                            RuntimeValue::Array(vec![RuntimeValue::String(key), value])
                        })
                        .collect(),
                ))
            }
            sm::Expr::Project {
                source,
                parameter,
                body,
            } => {
                let source = self.eval_expr(source, scope, None, budget);
                if !source.known {
                    return source;
                }
                let Some(items) = array_items(&source.value) else {
                    return Eval::unknown();
                };
                if items.len() > 2048 {
                    return Eval::unknown();
                }
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    let mut inner = scope.clone();
                    inner.bindings.insert(parameter.clone(), item.clone());
                    let result = self.eval_expr(body, &inner, None, budget);
                    if !result.known {
                        return result;
                    }
                    out.push(result.value);
                }
                Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(out))))
            }
            sm::Expr::Entries { source } => {
                let source = self.eval_expr(source, scope, None, budget);
                if !source.known {
                    return source;
                }
                let Some(items) = array_items(&source.value) else {
                    return Eval::unknown();
                };
                if items.len() > 2048 {
                    return Eval::unknown();
                }
                let mut fields = BTreeMap::new();
                for entry in items {
                    let Some(pair) = array_items(&entry) else {
                        return Eval::unknown();
                    };
                    if pair.len() != 2 {
                        return Eval::unknown();
                    }
                    let RuntimeValue::String(key) = &pair[0] else {
                        return Eval::unknown();
                    };
                    fields.insert(key.clone(), pair[1].clone());
                }
                Eval::known(RuntimeValue::Object(Rc::new(RuntimeObject {
                    excluded_keys: BTreeSet::new(),
                    fields,
                    closed: false,
                })))
            }
            sm::Expr::Program { statements } => self.eval_program(statements, scope, budget),
            sm::Expr::Function { parameters, body } => {
                Eval::known(RuntimeValue::PureFunction(Rc::new(PureFunction {
                    parameters: parameters.clone(),
                    body: (**body).clone(),
                    scope: scope.clone(),
                })))
            }
            sm::Expr::Call { callee, arguments } => {
                if scope.pure_depth >= 24 {
                    return Eval::unknown();
                }
                let callee = self.eval_expr(callee, scope, None, budget);
                if !callee.known {
                    return callee;
                }
                let RuntimeValue::PureFunction(function) = callee.value else {
                    return Eval::unknown();
                };
                let mut nested = function.scope.clone();
                nested.contexts = scope.contexts.clone();
                nested.viewport = scope.viewport.or(nested.viewport);
                nested.pure_depth = scope.pure_depth + 1;
                let mut flattened: Vec<Option<Eval>> = Vec::new();
                for argument in arguments {
                    let value = self.eval_expr(argument, scope, None, budget);
                    if value.known
                        && let RuntimeValue::Object(object) = &value.value
                        && object.fields.len() == 1
                        && let Some(RuntimeValue::Array(items)) =
                            object.fields.get("$duiPureSpread")
                    {
                        flattened.extend(items.iter().cloned().map(|item| Some(Eval::known(item))));
                    } else {
                        flattened.push(Some(value));
                    }
                }
                let arguments = flattened;
                Self::bind_pure_parameters(&mut nested, &function.parameters, &arguments);
                self.eval_expr(&function.body, &nested, None, budget)
            }
            sm::Expr::Builtin { name, arguments } => {
                let values: Vec<_> = arguments
                    .iter()
                    .map(|argument| self.eval_expr(argument, scope, None, budget))
                    .collect();
                if values.iter().any(|value| !value.known) {
                    return Eval::unknown();
                }
                self.eval_builtin(
                    name,
                    values.into_iter().map(|value| value.value).collect(),
                    budget,
                )
            }
            sm::Expr::Template { node } => {
                if let Some(function) = function_content_from_node(node, scope) {
                    Eval::known(RuntimeValue::FunctionContent(Rc::new(function)))
                } else {
                    Eval::unknown()
                }
            }
            sm::Expr::NodeValue { node } => {
                Eval::known(RuntimeValue::NodeContent(Rc::new(NodeContent {
                    nodes: vec![(**node).clone()],
                    scope: scope.clone(),
                    declaration_stack: scope.stack.clone(),
                    route_outlet: None,
                })))
            }
            sm::Expr::Array { items } => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    let value = self.eval_expr(item, scope, None, budget);
                    if !value.known {
                        return value;
                    }
                    if let RuntimeValue::Object(object) = &value.value
                        && object.fields.len() == 1
                        && let Some(RuntimeValue::Array(items)) =
                            object.fields.get("$duiPureSpread")
                    {
                        out.extend(items.iter().cloned());
                    } else {
                        out.push(value.value);
                    }
                }
                Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(out))))
            }
            sm::Expr::Context {
                context,
                path,
                default,
            } => {
                let value = scope
                    .contexts
                    .as_ref()
                    .and_then(|contexts| contexts.get(context));
                let Some(value) = value else {
                    let Some(default) = default else {
                        return Eval::unknown();
                    };
                    let fallback = self.eval_expr(default, scope, None, budget);
                    if !fallback.known {
                        return Eval::unknown();
                    };
                    return lookup_path(&fallback.value, path);
                };
                if !value.known {
                    return Eval::unknown();
                }
                lookup_path(&value.value, path)
            }
            sm::Expr::Record { base, fields } => {
                let mut object = BTreeMap::new();
                let mut closed = true;
                let mut base_object = None;
                if let Some(base) = base {
                    let base = self.eval_expr(base, scope, None, budget);
                    if base.known {
                        match &base.value {
                            RuntimeValue::Object(base_value) => {
                                closed = base_value.closed;
                                object.extend(base_value.fields.clone());
                                base_object = Some(base_value.clone());
                            }
                            RuntimeValue::Null
                            | RuntimeValue::Undefined
                            | RuntimeValue::Bool(_)
                            | RuntimeValue::Number(_) => {}
                            _ => closed = false,
                        }
                    } else {
                        closed = false;
                    }
                }
                for (key, field) in fields {
                    let result = self.eval_expr(field, scope, None, budget);
                    object.insert(
                        key.clone(),
                        if result.known {
                            result.value
                        } else {
                            RuntimeValue::Unknown
                        },
                    );
                }
                let excluded_keys = merged_excluded_keys(base_object.iter(), &object, closed);
                Eval::known(RuntimeValue::Object(Rc::new(RuntimeObject {
                    excluded_keys,
                    fields: object,
                    closed,
                })))
            }
            sm::Expr::Slot { slot, path } => {
                let Some(value) = scope.slots.get(slot) else {
                    return Eval::unknown();
                };
                if let Some(table) = self.table_lookup(value, path, list_limit) {
                    return table;
                }
                lookup_path(value, path)
            }
            sm::Expr::Item { list, path } => {
                let Some(value) = scope.items.get(list) else {
                    return Eval::unknown();
                };
                lookup_path(value, path)
            }
            sm::Expr::Binding { name, path } => {
                let Some(value) = scope.bindings.get(name) else {
                    return Eval::unknown();
                };
                lookup_path(value, path)
            }
            sm::Expr::Undefined => Eval::known(RuntimeValue::Undefined),
            sm::Expr::Opaque { text, .. } => {
                if let Some(value) = scope.expressions.get(text) {
                    Eval::known(input_json_runtime(
                        value,
                        self.values.exact_expressions.get(text),
                        false,
                    ))
                } else {
                    Eval::unknown()
                }
            }
            sm::Expr::Index { object, key } | sm::Expr::OptionalIndex { object, key } => {
                let object_value = self.eval_expr(object, scope, None, budget);
                if !object_value.known {
                    return Eval::unknown();
                }
                if matches!(expr, sm::Expr::OptionalIndex { .. })
                    && matches!(
                        object_value.value,
                        RuntimeValue::Null | RuntimeValue::Undefined
                    )
                {
                    return Eval::known(RuntimeValue::Undefined);
                }
                let key_value = self.eval_expr(key, scope, None, budget);
                if !key_value.known {
                    return Eval::unknown();
                }
                let Some(key) = runtime_string(&key_value.value) else {
                    return Eval::unknown();
                };
                if !is_object(&object_value.value)
                    && !matches!(
                        object_value.value,
                        RuntimeValue::Array(_)
                            | RuntimeValue::LocalArray(_)
                            | RuntimeValue::LocalMap(_)
                            | RuntimeValue::String(_)
                    )
                {
                    return Eval::unknown();
                }
                let exists = match &object_value.value {
                    RuntimeValue::Object(object) => object.fields.contains_key(&key),
                    RuntimeValue::Array(items) => {
                        key.parse::<usize>().ok().is_some_and(|i| i < items.len())
                            || key == "length"
                    }
                    RuntimeValue::LocalArray(items) => {
                        let items = items.borrow();
                        key.parse::<usize>().ok().is_some_and(|i| i < items.len())
                            || key == "length"
                            || key == "size"
                    }
                    RuntimeValue::LocalMap(_) => key == "size",
                    RuntimeValue::String(_) => key == "length",
                    _ => false,
                };
                if !exists {
                    let missing_is_undefined = match &object_value.value {
                        RuntimeValue::Object(object) => object.closed,
                        RuntimeValue::Array(_) | RuntimeValue::LocalArray(_) => {
                            key.parse::<usize>().is_ok()
                        }
                        _ => false,
                    };
                    if !missing_is_undefined {
                        return Eval::unknown();
                    }
                }
                lookup_path(&object_value.value, &[key])
            }
            sm::Expr::Object { properties } => {
                let mut fields = BTreeMap::new();
                for (key, property) in properties {
                    let value = self.eval_expr(property, scope, None, budget);
                    fields.insert(
                        key.clone(),
                        if value.known {
                            value.value
                        } else {
                            RuntimeValue::Unknown
                        },
                    );
                }
                let closed = !fields.contains_key("$duiTable");
                Eval::known(RuntimeValue::Object(Rc::new(RuntimeObject {
                    excluded_keys: BTreeSet::new(),
                    fields,
                    closed,
                })))
            }
            sm::Expr::Unary { operator, value } => {
                if !matches!(operator.as_str(), "!" | "-" | "typeof") {
                    return Eval::unknown();
                }
                let value = self.eval_expr(value, scope, None, budget);
                if !value.known {
                    return value;
                }
                match operator.as_str() {
                    "!" => Eval::known(RuntimeValue::Bool(!truthy(&value.value))),
                    "typeof" => Eval::known(RuntimeValue::String(type_of(&value.value).into())),
                    "-" => runtime_number(&value.value)
                        .map(|number| Eval::known(RuntimeValue::Number(-number)))
                        .unwrap_or_else(Eval::unknown),
                    _ => Eval::unknown(),
                }
            }
            sm::Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                let condition = self.eval_expr(condition, scope, None, budget);
                if condition.known {
                    return self.eval_expr(
                        if truthy(&condition.value) {
                            consequent
                        } else {
                            alternate
                        },
                        scope,
                        None,
                        budget,
                    );
                }
                let consequent = self.eval_expr(consequent, scope, None, budget);
                let alternate = self.eval_expr(alternate, scope, None, budget);
                if consequent.known
                    && alternate.known
                    && is_scalar(&consequent.value)
                    && same_json(&consequent.value, &alternate.value)
                {
                    return consequent;
                }
                Eval::unknown()
            }
            sm::Expr::Binary {
                operator,
                left,
                right,
            } => {
                let left_value = self.eval_expr(left, scope, None, budget);
                if operator == "&&" {
                    if left_value.known && !truthy(&left_value.value) {
                        return left_value;
                    }
                    let right_value = self.eval_expr(right, scope, None, budget);
                    if !left_value.known && right_value.known && !truthy(&right_value.value) {
                        return Eval::known(RuntimeValue::Bool(false));
                    }
                    return if left_value.known {
                        right_value
                    } else {
                        Eval::unknown()
                    };
                }
                if operator == "||" {
                    if left_value.known && truthy(&left_value.value) {
                        return left_value;
                    }
                    let right_value = self.eval_expr(right, scope, None, budget);
                    if !left_value.known && right_value.known && truthy(&right_value.value) {
                        return Eval::known(RuntimeValue::Bool(true));
                    }
                    return if left_value.known {
                        right_value
                    } else {
                        Eval::unknown()
                    };
                }
                if !left_value.known {
                    return Eval::unknown();
                }
                if operator == "??" {
                    if !matches!(
                        left_value.value,
                        RuntimeValue::Null | RuntimeValue::Undefined
                    ) {
                        return left_value;
                    }
                    return self.eval_expr(right, scope, None, budget);
                }
                let right_value = self.eval_expr(right, scope, None, budget);
                if !right_value.known {
                    return Eval::unknown();
                }
                match operator.as_str() {
                    "in" => {
                        let Some(key) = runtime_string(&left_value.value) else {
                            return Eval::unknown();
                        };
                        match &right_value.value {
                            RuntimeValue::Object(object) => {
                                if object.fields.contains_key(&key) {
                                    Eval::known(RuntimeValue::Bool(true))
                                } else if object.closed {
                                    Eval::known(RuntimeValue::Bool(false))
                                } else {
                                    Eval::unknown()
                                }
                            }
                            _ => Eval::unknown(),
                        }
                    }
                    "+" => {
                        let primitive = |value: &RuntimeValue| {
                            matches!(
                                value,
                                RuntimeValue::Null
                                    | RuntimeValue::Undefined
                                    | RuntimeValue::String(_)
                                    | RuntimeValue::Number(_)
                                    | RuntimeValue::Bool(_)
                            )
                        };
                        let string_left = matches!(left_value.value, RuntimeValue::String(_));
                        let string_right = matches!(right_value.value, RuntimeValue::String(_));
                        if string_left || string_right {
                            if primitive(&left_value.value) && primitive(&right_value.value) {
                                let text = |value: &RuntimeValue| match value {
                                    RuntimeValue::Null => "null".to_owned(),
                                    RuntimeValue::Undefined => "undefined".to_owned(),
                                    RuntimeValue::String(value) => value.clone(),
                                    RuntimeValue::Number(value) => {
                                        runtime_string(&RuntimeValue::Number(*value))
                                            .unwrap_or_default()
                                    }
                                    RuntimeValue::Bool(value) => value.to_string(),
                                    _ => String::new(),
                                };
                                Eval::known(RuntimeValue::String(format!(
                                    "{}{}",
                                    text(&left_value.value),
                                    text(&right_value.value)
                                )))
                            } else {
                                Eval::unknown()
                            }
                        } else if let (Some(a), Some(b)) = (
                            runtime_number(&left_value.value),
                            runtime_number(&right_value.value),
                        ) {
                            Eval::known(RuntimeValue::Number(a + b))
                        } else {
                            Eval::unknown()
                        }
                    }
                    "-" | "*" | "/" | "%" => {
                        let (Some(a), Some(b)) = (
                            runtime_number(&left_value.value),
                            runtime_number(&right_value.value),
                        ) else {
                            return Eval::unknown();
                        };
                        if !a.is_finite() || !b.is_finite() {
                            return Eval::unknown();
                        }
                        let value = match operator.as_str() {
                            "-" => a - b,
                            "*" => a * b,
                            "/" if b != 0.0 => a / b,
                            "%" if b != 0.0 => a % b,
                            _ => return Eval::unknown(),
                        };
                        if value.is_finite() {
                            Eval::known(RuntimeValue::Number(value))
                        } else {
                            Eval::unknown()
                        }
                    }
                    "===" => Eval::known(RuntimeValue::Bool(same_json(
                        &left_value.value,
                        &right_value.value,
                    ))),
                    "!==" => Eval::known(RuntimeValue::Bool(!same_json(
                        &left_value.value,
                        &right_value.value,
                    ))),
                    "==" | "!=" => {
                        let nullish = |value: &RuntimeValue| {
                            matches!(value, RuntimeValue::Null | RuntimeValue::Undefined)
                        };
                        let equal = if nullish(&left_value.value) || nullish(&right_value.value) {
                            nullish(&left_value.value) && nullish(&right_value.value)
                        } else if is_scalar(&left_value.value)
                            && is_scalar(&right_value.value)
                            && std::mem::discriminant(&left_value.value)
                                == std::mem::discriminant(&right_value.value)
                        {
                            same_json(&left_value.value, &right_value.value)
                        } else {
                            return Eval::unknown();
                        };
                        Eval::known(RuntimeValue::Bool(if operator == "==" {
                            equal
                        } else {
                            !equal
                        }))
                    }
                    ">" | ">=" | "<" | "<=" => {
                        let value = if let (RuntimeValue::String(a), RuntimeValue::String(b)) =
                            (&left_value.value, &right_value.value)
                        {
                            let a = a.encode_utf16().collect::<Vec<_>>();
                            let b = b.encode_utf16().collect::<Vec<_>>();
                            match operator.as_str() {
                                ">" => a > b,
                                ">=" => a >= b,
                                "<" => a < b,
                                _ => a <= b,
                            }
                        } else {
                            let (Some(a), Some(b)) =
                                (js_number(&left_value.value), js_number(&right_value.value))
                            else {
                                return Eval::unknown();
                            };
                            if a.is_nan() || b.is_nan() {
                                false
                            } else {
                                match operator.as_str() {
                                    ">" => a > b,
                                    ">=" => a >= b,
                                    "<" => a < b,
                                    _ => a <= b,
                                }
                            }
                        };
                        Eval::known(RuntimeValue::Bool(value))
                    }
                    _ => Eval::unknown(),
                }
            }
        }
    }
}
