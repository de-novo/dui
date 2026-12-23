//! Evaluates one expression in a scope.

use super::builtin::bounded_items;
use super::state::Expander;
use crate::media_query::media_query_matches;
use crate::options::{ResourceAvailability, Viewport};
use crate::runtime::element::function_content_from_node;
use crate::runtime::js_url::spread_items;
use crate::runtime::js_value::{
    is_scalar, pair_items, runtime_string, same_json, scalar_strict_equal, truthy,
};
use crate::runtime::json::{exact_json_runtime, input_json_runtime, lookup_path};
use crate::runtime::operator;
use crate::runtime::style_input::merged_excluded_keys;
use crate::runtime::value::{
    Eval, NodeContent, PureFunction, RuntimeObject, RuntimeValue as V, Scope,
};
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

fn length_px(value: &sm::Length, initial_font_size: f64) -> Option<f64> {
    match value.unit {
        sm::LengthUnit::Px | sm::LengthUnit::Pt | sm::LengthUnit::Dp => Some(value.value),
        sm::LengthUnit::Rem | sm::LengthUnit::Em => Some(value.value * initial_font_size),
        _ => None,
    }
}

/// A bound that does not hold decides the answer before the next one is read.
fn viewport_matches(
    viewport: Viewport,
    min_width: Option<&sm::Length>,
    max_width: Option<&sm::Length>,
) -> Option<bool> {
    if let Some(min) = min_width
        && viewport.width < length_px(min, viewport.initial_font_size)?
    {
        return Some(false);
    }
    if let Some(max) = max_width
        && viewport.width > length_px(max, viewport.initial_font_size)?
    {
        return Some(false);
    }
    Some(true)
}

impl<'a> Expander<'a> {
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
        self.evaluate(expr, scope, list_limit, budget).into()
    }

    fn value_of(&mut self, expr: &sm::Expr, scope: &Scope, budget: &mut usize) -> Option<V> {
        self.eval_expr(expr, scope, None, budget).proven()
    }

    /// One arm per kind of expression.
    fn evaluate(
        &mut self,
        expr: &sm::Expr,
        scope: &Scope,
        list_limit: Option<usize>,
        budget: &mut usize,
    ) -> Option<V> {
        match expr {
            sm::Expr::ViewportMatches {
                min_width,
                max_width,
            } => viewport_matches(scope.viewport?, min_width.as_ref(), max_width.as_ref())
                .map(V::Bool),
            sm::Expr::ViewportWidth => Some(V::Number(scope.viewport?.width)),
            sm::Expr::ViewportHeight => scope.viewport?.height.map(V::Number),
            sm::Expr::ViewportMedia { query } => {
                media_query_matches(query, scope.viewport?).map(V::Bool)
            }
            sm::Expr::Environment { fact, resource } => {
                self.environment_fact(fact, resource.as_deref())
            }
            sm::Expr::Literal { value } => Some(exact_json_runtime(value)),
            sm::Expr::Undefined => Some(V::Undefined),
            sm::Expr::StaticAsset { sha256, .. } => {
                self.values.assets.get(sha256).map(exact_json_runtime)
            }
            sm::Expr::RegistryClass { .. } => None,
            sm::Expr::SelectRows {
                source,
                field,
                equals,
                first,
            } => {
                let rows = bounded_items(&self.value_of(source, scope, budget)?)?;
                let expected = self.value_of(equals, scope, budget)?;
                select_rows(&rows, field, &expected, *first)
            }
            sm::Expr::MapPairs { source } => {
                map_pairs(&bounded_items(&self.value_of(source, scope, budget)?)?)
            }
            sm::Expr::Entries { source } => {
                entries(&bounded_items(&self.value_of(source, scope, budget)?)?)
            }
            sm::Expr::Project {
                source,
                parameter,
                body,
            } => {
                let items = bounded_items(&self.value_of(source, scope, budget)?)?;
                self.project(items, parameter, body, scope, budget)
            }
            sm::Expr::Program { statements } => {
                self.eval_program(statements, scope, budget).proven()
            }
            sm::Expr::Function { parameters, body } => {
                Some(V::PureFunction(Rc::new(PureFunction {
                    parameters: parameters.clone(),
                    body: (**body).clone(),
                    scope: scope.clone(),
                })))
            }
            sm::Expr::Call { callee, arguments } => self.call(callee, arguments, scope, budget),
            sm::Expr::Builtin { name, arguments } => {
                let values: Vec<Option<V>> = arguments
                    .iter()
                    .map(|argument| self.value_of(argument, scope, budget))
                    .collect();
                let values: Option<Vec<V>> = values.into_iter().collect();
                self.eval_builtin(name, &values?, budget)
            }
            sm::Expr::Template { node } => function_content_from_node(node, scope)
                .map(|function| V::FunctionContent(Rc::new(function))),
            sm::Expr::NodeValue { node } => Some(V::NodeContent(Rc::new(NodeContent {
                nodes: vec![(**node).clone()],
                scope: scope.clone(),
                declaration_stack: scope.stack.clone(),
                route_outlet: None,
            }))),
            sm::Expr::Array { items } => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    let value = self.value_of(item, scope, budget)?;
                    match spread_items(&value) {
                        Some(items) => out.extend(items.iter().cloned()),
                        None => out.push(value),
                    }
                }
                Some(V::local_array(out))
            }
            sm::Expr::Context {
                context,
                path,
                default,
            } => {
                let provided = (scope.contexts.as_ref()).and_then(|contexts| contexts.get(context));
                let value = match provided {
                    Some(value) => value.clone().proven()?,
                    None => self.value_of(default.as_ref()?, scope, budget)?,
                };
                lookup_path(&value, path).proven()
            }
            sm::Expr::Record { base, fields } => {
                self.record(base.as_deref(), fields, scope, budget)
            }
            sm::Expr::Object { properties } => {
                let fields = self.fields(properties, scope, budget);
                let closed = !fields.contains_key("$duiTable");
                Some(V::Object(Rc::new(RuntimeObject {
                    excluded_keys: BTreeSet::new(),
                    fields,
                    closed,
                })))
            }
            sm::Expr::Slot { slot, path } => {
                let value = scope.slots.get(slot)?;
                self.table_lookup(value, path, list_limit)
                    .unwrap_or_else(|| lookup_path(value, path))
                    .proven()
            }
            sm::Expr::Item { list, path } => lookup_path(scope.items.get(list)?, path).proven(),
            sm::Expr::Binding { name, path } => {
                lookup_path(scope.bindings.get(name)?, path).proven()
            }
            sm::Expr::Opaque { text, .. } => {
                let exact = self.values.exact_expressions.get(text);
                Some(input_json_runtime(
                    scope.expressions.get(text)?,
                    exact,
                    false,
                ))
            }
            sm::Expr::Index { object, key } | sm::Expr::OptionalIndex { object, key } => {
                let object = self.value_of(object, scope, budget)?;
                if matches!(expr, sm::Expr::OptionalIndex { .. }) && operator::is_nullish(&object) {
                    return Some(V::Undefined);
                }
                let key = runtime_string(&self.value_of(key, scope, budget)?)?;
                lookup_path(&object, &[key]).proven()
            }
            sm::Expr::Unary { operator, value } => {
                if !matches!(operator.as_str(), "!" | "-" | "typeof") {
                    return None;
                }
                operator::unary(operator, &self.value_of(value, scope, budget)?)
            }
            sm::Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => self.conditional(condition, consequent, alternate, scope, budget),
            sm::Expr::Binary {
                operator,
                left,
                right,
            } => self.binary(operator, left, right, scope, budget),
        }
    }

    fn environment_fact(&self, fact: &sm::EnvironmentFact, resource: Option<&str>) -> Option<V> {
        let environment = &self.values.environment;
        let language = || environment.language.clone().map(V::String);
        match fact {
            sm::EnvironmentFact::Language => language(),
            sm::EnvironmentFact::Languages => Some(V::Array(vec![language()?])),
            sm::EnvironmentFact::ResourceAvailability => {
                let availability = environment.resources.get(resource?)?;
                match availability {
                    ResourceAvailability::Loaded | ResourceAvailability::Failed => {
                        Some(V::String(availability.as_str().to_owned()))
                    }
                    ResourceAvailability::Unknown => None,
                }
            }
        }
    }

    fn project(
        &mut self,
        items: Vec<V>,
        parameter: &str,
        body: &sm::Expr,
        scope: &Scope,
        budget: &mut usize,
    ) -> Option<V> {
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let mut inner = scope.clone();
            inner.bindings.insert(parameter.to_owned(), item);
            out.push(self.value_of(body, &inner, budget)?);
        }
        Some(V::local_array(out))
    }

    fn call(
        &mut self,
        callee: &sm::Expr,
        arguments: &[sm::Expr],
        scope: &Scope,
        budget: &mut usize,
    ) -> Option<V> {
        if scope.pure_depth >= 24 {
            return None;
        }
        let V::PureFunction(function) = self.value_of(callee, scope, budget)? else {
            return None;
        };
        let mut nested = function.scope.clone();
        nested.contexts = scope.contexts.clone();
        nested.viewport = scope.viewport.or(nested.viewport);
        nested.pure_depth = scope.pure_depth + 1;
        let mut values: Vec<Option<Eval>> = Vec::new();
        for argument in arguments {
            let value = self.eval_expr(argument, scope, None, budget);
            match spread_items(&value.value).filter(|_| value.known) {
                Some(items) => {
                    values.extend(items.iter().cloned().map(|item| Some(Eval::known(item))));
                }
                None => values.push(Some(value)),
            }
        }
        Self::bind_pure_parameters(&mut nested, &function.parameters, &values);
        self.value_of(&function.body, &nested, budget)
    }

    /// Each property, unknown ones included.
    fn fields(
        &mut self,
        properties: &BTreeMap<String, sm::Expr>,
        scope: &Scope,
        budget: &mut usize,
    ) -> BTreeMap<String, V> {
        let mut field = |(key, property): (&String, &sm::Expr)| {
            let value = self.value_of(property, scope, budget);
            (key.clone(), value.unwrap_or(V::Unknown))
        };
        properties.iter().map(&mut field).collect()
    }

    fn record(
        &mut self,
        base: Option<&sm::Expr>,
        fields: &BTreeMap<String, sm::Expr>,
        scope: &Scope,
        budget: &mut usize,
    ) -> Option<V> {
        let mut object = BTreeMap::new();
        let mut closed = true;
        let mut base_object = None;
        if let Some(base) = base {
            match self.value_of(base, scope, budget) {
                Some(V::Object(base)) => {
                    closed = base.closed;
                    object.extend(base.fields.clone());
                    base_object = Some(base);
                }
                Some(V::Null | V::Undefined | V::Bool(_) | V::Number(_)) => {}
                _ => closed = false,
            }
        }
        object.extend(self.fields(fields, scope, budget));
        let excluded_keys = merged_excluded_keys(base_object.iter(), &object, closed);
        Some(V::Object(Rc::new(RuntimeObject {
            excluded_keys,
            fields: object,
            closed,
        })))
    }

    /// An unknown condition still has an answer when both outcomes are the same scalar.
    fn conditional(
        &mut self,
        condition: &sm::Expr,
        consequent: &sm::Expr,
        alternate: &sm::Expr,
        scope: &Scope,
        budget: &mut usize,
    ) -> Option<V> {
        if let Some(condition) = self.value_of(condition, scope, budget) {
            let taken = if truthy(&condition) {
                consequent
            } else {
                alternate
            };
            return self.value_of(taken, scope, budget);
        }
        let consequent = self.value_of(consequent, scope, budget);
        let alternate = self.value_of(alternate, scope, budget);
        let consequent = consequent?;
        (is_scalar(&consequent) && same_json(&consequent, &alternate?)).then_some(consequent)
    }

    fn binary(
        &mut self,
        operator: &str,
        left: &sm::Expr,
        right: &sm::Expr,
        scope: &Scope,
        budget: &mut usize,
    ) -> Option<V> {
        let left = self.value_of(left, scope, budget);
        match operator {
            "&&" => self.short_circuit(left, right, false, scope, budget),
            "||" => self.short_circuit(left, right, true, scope, budget),
            "??" => {
                let left = left?;
                if operator::is_nullish(&left) {
                    self.value_of(right, scope, budget)
                } else {
                    Some(left)
                }
            }
            _ => {
                let left = left?;
                let right = self.value_of(right, scope, budget)?;
                operator::binary(operator, &left, &right)
            }
        }
    }

    /// `&&` and `||`. An operand whose truth is `decisive` settles the result, also when the
    /// other one is unknown.
    fn short_circuit(
        &mut self,
        left: Option<V>,
        right: &sm::Expr,
        decisive: bool,
        scope: &Scope,
        budget: &mut usize,
    ) -> Option<V> {
        let decides = |value: &V| truthy(value) == decisive;
        if left.as_ref().is_some_and(decides) {
            return left;
        }
        let right = self.value_of(right, scope, budget);
        if left.is_some() {
            return right;
        }
        right
            .as_ref()
            .is_some_and(decides)
            .then_some(V::Bool(decisive))
    }
}

fn select_rows(rows: &[V], field: &String, expected: &V, first: bool) -> Option<V> {
    if !is_scalar(expected) {
        return None;
    }
    let mut matches = Vec::new();
    for row in rows {
        let actual = lookup_path(row, std::slice::from_ref(field)).proven()?;
        if !is_scalar(&actual) {
            return None;
        }
        if !scalar_strict_equal(&actual, expected) {
            continue;
        }
        if first {
            return Some(row.clone());
        }
        matches.push(row.clone());
    }
    Some(if first {
        V::Undefined
    } else {
        V::local_array(matches)
    })
}

/// A list entry of a text key and a value.
fn keyed_pair(entry: &V) -> Option<(String, V)> {
    match pair_items(entry)? {
        (V::String(key), value) => Some((key, value)),
        _ => None,
    }
}

/// The entries of a map: a later value replaces an earlier one in its place.
fn map_pairs(items: &[V]) -> Option<V> {
    let mut pairs: Vec<(String, V)> = Vec::new();
    for entry in items {
        let (key, value) = keyed_pair(entry)?;
        match pairs.iter_mut().find(|(known, _)| *known == key) {
            Some((_, existing)) => *existing = value,
            None => pairs.push((key, value)),
        }
    }
    let pair = |(key, value)| V::Array(vec![V::String(key), value]);
    Some(V::Array(pairs.into_iter().map(pair).collect()))
}

fn entries(items: &[V]) -> Option<V> {
    let fields: Option<BTreeMap<String, V>> = items.iter().map(keyed_pair).collect();
    Some(V::Object(Rc::new(RuntimeObject {
        excluded_keys: BTreeSet::new(),
        fields: fields?,
        closed: false,
    })))
}
