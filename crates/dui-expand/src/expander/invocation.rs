//! Expands the content a function call returns.

use super::state::Expander;
use crate::expr_label::expr_label;
use crate::runtime::element::{as_function_content, as_runtime_element};
use crate::runtime::js_value::runtime_string;
use crate::runtime::value::{Eval, PureFunction, RuntimeValue, Scope};
use dui_core::source_model as sm;

/// The deepest nesting of pure function calls that is evaluated.
const MAX_PURE_DEPTH: usize = 24;

impl<'a> Expander<'a> {
    pub(super) fn expand_invoke(
        &mut self,
        invoke: &sm::Invoke,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        self.report.expanded_invocations += 1;
        let mut budget = 262_144;
        let callee = self.eval_expr(&invoke.callee, scope, None, &mut budget);
        if !callee.known {
            let reason = self.unproven_expr_reason(&invoke.callee, scope);
            return vec![self.placeholder_for_expr(reason, &invoke.callee, &invoke.location)];
        }
        if scope.pure_depth < MAX_PURE_DEPTH
            && let RuntimeValue::PureFunction(function) = &callee.value
        {
            return self.expand_pure_call(invoke, function, scope, stack, &mut budget);
        }
        let callable = match &callee.value {
            RuntimeValue::FunctionContent(function) => Some((**function).clone()),
            _ => as_function_content(&callee.value, scope),
        };
        let Some(callable) = callable else {
            return vec![self.failed_call(invoke, "evaluates to a non-callable value")];
        };
        let arguments = self.call_arguments(invoke, scope, &mut budget);
        let mut nested = callable.scope.clone();
        nested.contexts = scope.contexts.clone();
        Self::bind_pure_parameters(&mut nested, &callable.parameters, &arguments);
        self.expand_nodes(&callable.nodes, &nested, stack)
    }

    fn expand_pure_call(
        &mut self,
        invoke: &sm::Invoke,
        function: &PureFunction,
        scope: &Scope,
        stack: &[String],
        budget: &mut usize,
    ) -> Vec<sm::Node> {
        let arguments = self.call_arguments(invoke, scope, budget);
        let mut nested = function.scope.clone();
        nested.contexts = scope.contexts.clone();
        nested.viewport = scope.viewport.or(nested.viewport);
        nested.pure_depth = scope.pure_depth + 1;
        nested.runtime_location = Some(invoke.location.clone());
        Self::bind_pure_parameters(&mut nested, &function.parameters, &arguments);
        let result = self.eval_expr(&function.body, &nested, None, budget);
        if !result.known {
            return vec![self.failed_call(invoke, "pure function result is unproven")];
        }
        match &result.value {
            RuntimeValue::String(_) | RuntimeValue::Number(_) => {
                let Some(text) = runtime_string(&result.value) else {
                    return Vec::new();
                };
                vec![sm::Node::Text(sm::Text {
                    id: format!("{}.0", invoke.id),
                    parts: vec![sm::Expr::Literal { value: text.into() }],
                    location: invoke.location.clone(),
                })]
            }
            RuntimeValue::Null | RuntimeValue::Undefined | RuntimeValue::Bool(_) => Vec::new(),
            RuntimeValue::NodeContent(content) => self.expand_content(content, &scope.contexts),
            RuntimeValue::Object(_) if as_runtime_element(&result.value).is_some() => {
                self.expand_runtime_element(&result.value, &nested, stack)
            }
            _ => vec![self.failed_call(invoke, "pure function result is not renderable")],
        }
    }

    fn call_arguments(
        &mut self,
        invoke: &sm::Invoke,
        scope: &Scope,
        budget: &mut usize,
    ) -> Vec<Option<Eval>> {
        invoke
            .arguments
            .iter()
            .map(|argument| Some(self.eval_expr(argument, scope, None, budget)))
            .collect()
    }

    fn failed_call(&mut self, invoke: &sm::Invoke, problem: &str) -> sm::Node {
        let reason = format!("{} - not expandable: {problem}", expr_label(&invoke.callee));
        self.placeholder_for_expr(reason, &invoke.callee, &invoke.location)
    }
}
