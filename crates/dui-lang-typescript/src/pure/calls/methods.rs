//! Owns lowering method calls on values.

use super::Call;
use crate::pure::{
    Compiler,
    binding_patterns::binding_pattern,
    lexical::Scope,
    model_values::{binary, builtin, conditional, is_nullish, null},
    opacity::is_opaque,
    regex_subset::regex_literal,
};
use crate::syntax::{File, children, field, unwrap_expr};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

/// `value?.method(argument)`
struct OptionalCall<'n> {
    value: Ast<'n>,
    argument: Ast<'n>,
}

fn optional_call<'n>(file: &File, node: Ast<'n>, method: &str) -> Option<OptionalCall<'n>> {
    let call = unwrap_expr(node);
    let function = field(call, "function").filter(|_| call.kind() == "call_expression")?;
    if function.kind() != "member_expression"
        || field(function, "optional_chain").is_none()
        || file.name(function, "property") != Some(method)
    {
        return None;
    }
    let arguments = children(field(call, "arguments")?);
    let [argument] = arguments.as_slice() else {
        return None;
    };
    Some(OptionalCall {
        value: field(function, "object")?,
        argument: *argument,
    })
}

/// The accumulator parameter of a `reduce` whose initial value is an object literal.
fn fresh_accumulator(file: &File, arguments: &[Ast<'_>]) -> Option<String> {
    let [callback, initial] = arguments else {
        return None;
    };
    if unwrap_expr(*initial).kind() != "object" {
        return None;
    }
    let parameters = children(field(unwrap_expr(*callback), "parameters")?);
    match binding_pattern(file, *parameters.first()?)?.0 {
        m::BindingPattern::Identifier { name } => Some(name),
        _ => None,
    }
}

impl<'a> Compiler<'a> {
    pub(super) fn method_call(&mut self, scope: Scope<'_>, call: &Call<'_>) -> Option<m::Expr> {
        let method = scope.file.name(call.function, "property")?;
        let receiver_node = field(call.function, "object")?;
        if let Some(global) = self.global_call(scope, receiver_node, method, call) {
            return self.lower_global_call(scope, global, call);
        }
        if let ("test", [input]) = (method, call.arguments.as_slice()) {
            let pattern = unwrap_expr(receiver_node);
            if pattern.kind() != "regex" {
                return None;
            }
            let pattern = regex_literal(scope.file, pattern)?;
            return Some(builtin(
                "regexTest",
                vec![pattern, self.operand(scope, *input)],
            ));
        }
        let optional = field(call.function, "optional_chain").is_some();
        if !optional && let Some(chain) = self.optional_chain(scope, receiver_node, method, call) {
            return Some(chain);
        }
        let receiver = self.operand(scope, receiver_node);
        if optional && method == "trim" && call.arguments.is_empty() {
            return Some(conditional(
                is_nullish(receiver.clone()),
                m::Expr::Undefined,
                builtin("trim", vec![receiver]),
            ));
        }
        if optional && method != "find" {
            return None;
        }
        let mut arguments = vec![receiver.clone()];
        arguments.extend(self.method_arguments(scope, receiver_node, method, call)?);
        let operation = match method {
            "add" => "setAdd",
            "has" => "setHas",
            "toFixed" => "number.toFixed",
            "getBoundingClientRect" => "elementRect",
            method => method,
        };
        let result = builtin(operation, arguments);
        Some(if optional {
            let is_present = binary("!=", receiver, null());
            conditional(is_present, result, m::Expr::Undefined)
        } else {
            result
        })
    }

    /// A continuous optional chain short-circuits all following calls, not only the method
    /// carrying `?.` (ECMA-262 ChainEvaluation). Lower the bounded two-call chains
    /// `value?.split(separator).filter(callback)` and `value?.filter(callback).map(callback)`
    /// as one nullish branch; compiling each method independently would incorrectly call the
    /// second one on undefined.
    /// https://tc39.es/ecma262/#sec-optional-chaining-evaluation
    fn optional_chain(
        &mut self,
        scope: Scope<'_>,
        receiver: Ast<'_>,
        method: &str,
        call: &Call<'_>,
    ) -> Option<m::Expr> {
        let first_method = match method {
            "filter" => "split",
            "map" => "filter",
            _ => return None,
        };
        let [callback] = call.arguments.as_slice() else {
            return None;
        };
        let first = optional_call(scope.file, receiver, first_method)?;
        let value = self.operand(scope, first.value);
        let argument = self.operand(scope, first.argument);
        let callback = self.operand(scope, *callback);
        if is_opaque(&callback) || (first_method == "filter" && is_opaque(&argument)) {
            return None;
        }
        let first = builtin(first_method, vec![value.clone(), argument]);
        Some(conditional(
            is_nullish(value),
            m::Expr::Undefined,
            builtin(method, vec![first, callback]),
        ))
    }

    /// The lowered arguments of a supported method, without its receiver.
    fn method_arguments(
        &mut self,
        scope: Scope<'_>,
        receiver: Ast<'_>,
        method: &str,
        call: &Call<'_>,
    ) -> Option<Vec<m::Expr>> {
        match (method, call.arguments.as_slice()) {
            ("getBoundingClientRect", []) if self.element_rects => Some(vec![]),
            ("trim" | "toLowerCase" | "toUpperCase" | "keys" | "join", []) => Some(vec![]),
            // `reverse` mutates its receiver in JavaScript. Only a fresh array literal
            // (the idiom is `[...items].reverse()`) can be lowered as a pure copy.
            ("reverse", []) if unwrap_expr(receiver).kind() == "array" => Some(vec![]),
            ("get" | "add" | "has" | "startsWith" | "endsWith" | "charAt", [argument]) => {
                Some(vec![self.operand(scope, *argument)])
            }
            ("toFixed" | "slice", [] | [_])
            | ("slice" | "indexOf", [_, _])
            | ("indexOf" | "includes" | "at" | "join", [_]) => Some(self.arguments(scope, call)),
            ("sort" | "toSorted", []) => Some(vec![]),
            (
                "sort" | "toSorted" | "find" | "map" | "filter" | "some" | "every" | "flatMap"
                | "findIndex",
                [callback],
            ) => Some(vec![self.callback(scope, *callback)?]),
            ("reduce", [callback, initial @ ..]) if initial.len() <= 1 => {
                // A reduce accumulator created from this call's fresh object literal has
                // no pre-existing alias. Copying on indexed writes is therefore exactly
                // JavaScript's observable result inside this bounded callback.
                let mut lexical = scope.lexical.clone();
                lexical
                    .copy_mutable_objects
                    .extend(fresh_accumulator(scope.file, &call.arguments));
                let mut arguments = vec![self.callback(scope.with_lexical(&lexical), *callback)?];
                arguments.extend(initial.iter().map(|initial| self.operand(scope, *initial)));
                Some(arguments)
            }
            ("match", [pattern])
            | ("split", [pattern] | [pattern, _])
            | ("replace", [pattern, _]) => {
                let mut arguments = vec![self.regex_argument(scope.deeper(), *pattern)?];
                let rest = &call.arguments[1..];
                arguments.extend(rest.iter().map(|argument| self.operand(scope, *argument)));
                Some(arguments)
            }
            _ => None,
        }
    }

    fn callback(&mut self, scope: Scope<'_>, node: Ast<'_>) -> Option<m::Expr> {
        let callback = self.operand(scope, node);
        (!is_opaque(&callback)).then_some(callback)
    }

    fn regex_argument(&mut self, scope: Scope<'_>, node: Ast<'_>) -> Option<m::Expr> {
        let node = unwrap_expr(node);
        if node.kind() == "regex" {
            regex_literal(scope.file, node)
        } else {
            Some(self.operand(scope, node))
        }
    }
}
