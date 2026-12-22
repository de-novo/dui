//! Owns call and `new` expressions, and running a function's body.

use super::{
    constructors,
    host_methods::{decoded_uri_component, encoded_uri_component, match_media},
    interpreter::Interpreter,
    statements::Flow,
    syntax::{field, named_children},
    value::{Env, Function, Host, Scope, V, js_string_value, numeric, truthiness},
    value_methods::{list_iterator, string_method},
};
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

impl<'a> Interpreter<'a> {
    pub(super) fn eval_call(&mut self, node: Ast<'a>, scope: &Scope<'a>) -> V<'a> {
        let Some(function_node) = field(node, "function") else {
            return self.unknown(node, scope);
        };
        if function_node.kind() == "member_expression"
            && let Some(value) = self.eval_method_call(function_node, node, scope)
        {
            return value;
        }
        let function = self.eval(function_node, scope);
        let args = self.arguments(node, scope);
        self.call_function(function, args)
    }

    fn eval_method_call(
        &mut self,
        member: Ast<'a>,
        node: Ast<'a>,
        scope: &Scope<'a>,
    ) -> Option<V<'a>> {
        let object_node = field(member, "object")?;
        let method = scope.text(field(member, "property")?);
        let object = self.eval(object_node, scope);
        let args = self.arguments(node, scope);
        match &object {
            V::Host(host) => self.host_method(host, method, &args),
            V::Element(index) => self.element_method(*index, method, &args),
            V::Array(items) => self.array_method(items, method, args),
            V::ElementList(items) => {
                let items: Vec<_> = items.iter().copied().map(V::Element).collect();
                list_iterator(&items, method)
            }
            V::String(text) => string_method(text, method, &args),
            V::Undefined
            | V::Null
            | V::Bool(_)
            | V::Number(_)
            | V::Object(_)
            | V::Function(_)
            | V::Unknown(_) => None,
        }
    }

    pub(super) fn eval_new(&mut self, node: Ast<'a>, scope: &Scope<'a>) -> V<'a> {
        let Some(constructor) = field(node, "constructor") else {
            return self.unknown(node, scope);
        };
        let args = self.arguments(node, scope);
        match scope.text(constructor) {
            "URLSearchParams" | "window.URLSearchParams" => {
                constructors::search_params(args.first())
            }
            "URL" | "window.URL" => constructors::url(&args),
            "Object" => V::object(BTreeMap::new()),
            "Array" => V::array(vec![]),
            name => V::unknown(format!("unsupported constructor {name}")),
        }
    }

    /// Evaluates the arguments of a call or `new` expression.
    fn arguments(&mut self, call: Ast<'a>, scope: &Scope<'a>) -> Vec<V<'a>> {
        field(call, "arguments")
            .map(named_children)
            .unwrap_or_default()
            .into_iter()
            .map(|child| self.eval(child, scope))
            .collect()
    }

    pub(super) fn call_function(&mut self, function: V<'a>, args: Vec<V<'a>>) -> V<'a> {
        let first = args.first();
        match function {
            V::Function(function) => self.run_function(&function, &args),
            V::Host(Host::StringConstructor) => first
                .and_then(js_string_value)
                .map(V::String)
                .unwrap_or_else(|| V::unknown("unproven String conversion")),
            V::Host(Host::NumberConstructor) => first
                .and_then(numeric)
                .map(V::Number)
                .unwrap_or_else(|| V::unknown("unproven Number conversion")),
            V::Host(Host::BooleanConstructor) => first
                .and_then(truthiness)
                .map(V::Bool)
                .unwrap_or_else(|| V::unknown("unproven Boolean conversion")),
            V::Host(Host::MatchMedia) => match_media(&args),
            V::Host(Host::EncodeUriComponent) => encoded_uri_component(&args),
            V::Host(Host::DecodeUriComponent) => decoded_uri_component(&args),
            V::Unknown(reason) => {
                self.global_unknown_effect(format!(
                    "unproven callable may mutate the document: {reason}"
                ));
                V::unknown(reason)
            }
            _ => {
                self.global_unknown_effect("unsupported callable may mutate the document");
                V::unknown("unsupported callable")
            }
        }
    }

    fn run_function(&mut self, function: &Function<'a>, args: &[V<'a>]) -> V<'a> {
        if function.is_async || self.call_depth >= 32 || !self.spend() {
            self.global_unknown_effect("unbounded or asynchronous function call");
            return V::unknown("unbounded or asynchronous function call");
        }
        self.call_depth += 1;
        let local = function.scope.nested();
        for (index, name) in function.parameters.iter().enumerate() {
            if name.starts_with("$unsupported") {
                continue;
            }
            Env::define(
                &local.env,
                name.clone(),
                args.get(index).cloned().unwrap_or(V::Undefined),
            );
        }
        let result = if function.expression_body {
            self.eval(function.body, &local)
        } else {
            match self.exec_statements(named_children(function.body), &local) {
                Flow::Return(value) => value,
                Flow::Normal | Flow::Break | Flow::Continue => V::Undefined,
            }
        };
        self.call_depth -= 1;
        result
    }
}
