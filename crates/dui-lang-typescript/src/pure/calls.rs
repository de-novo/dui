//! Owns lowering a call to a built-in operation or a project function.

mod global_functions;
mod methods;
mod react;

use super::{
    Compiler, MAX_DEPTH,
    expressions::conversion_builtin,
    lexical::Scope,
    model_values::builtin,
    opacity::{has_opaque, is_opaque},
};
use crate::syntax::{children, field};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

/// The parts of a call expression.
struct Call<'n> {
    function: Ast<'n>,
    arguments: Vec<Ast<'n>>,
}

impl<'a> Compiler<'a> {
    /// `None` means the call cannot be proven.
    pub(super) fn call_expression(&mut self, scope: Scope<'_>, node: Ast<'_>) -> Option<m::Expr> {
        if scope.depth >= MAX_DEPTH || node.kind() != "call_expression" || !self.spend() {
            return None;
        }
        let call = Call {
            function: field(node, "function")?,
            arguments: children(field(node, "arguments")?),
        };
        if let Some(form) = self.react_form(scope, node, &call) {
            return self.react_call(scope, form, &call);
        }
        match call.function.kind() {
            "member_expression" => return self.method_call(scope, &call),
            "subscript_expression" => return None,
            "identifier" if call.arguments.len() == 1 => {
                let name = scope.file.text(call.function);
                if let Some(conversion) = conversion_builtin(name)
                    && self.is_global(scope, name)
                {
                    return Some(builtin(conversion, self.arguments(scope, &call)));
                }
            }
            _ => {}
        }
        self.function_call(scope, &call)
    }

    fn arguments(&mut self, scope: Scope<'_>, call: &Call<'_>) -> Vec<m::Expr> {
        call.arguments
            .iter()
            .map(|argument| self.spreadable(scope, *argument))
            .collect()
    }

    fn function_call(&mut self, scope: Scope<'_>, call: &Call<'_>) -> Option<m::Expr> {
        let callee = self.operand(scope, call.function);
        if is_opaque(&callee) {
            return None;
        }
        let arguments = self.arguments(scope, call);
        if !self.first_visit_hooks && arguments.iter().any(has_opaque) {
            return None;
        }
        let has_spread = call
            .arguments
            .iter()
            .any(|argument| argument.kind() == "spread_element");
        if let m::Expr::Function { parameters, .. } = &callee
            && !has_spread
            && parameters.iter().skip(arguments.len()).any(|parameter| {
                !matches!(
                    parameter,
                    m::BindingPattern::Default { .. } | m::BindingPattern::Rest { .. }
                )
            })
        {
            return None;
        }
        Some(m::Expr::Call {
            callee: Box::new(callee),
            arguments,
        })
    }
}
