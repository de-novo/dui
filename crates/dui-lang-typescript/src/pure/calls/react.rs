//! Owns lowering calls to React's own functions.

use super::Call;
use crate::pure::{
    Compiler,
    functions::is_function,
    lexical::Scope,
    model_values::builtin,
    opacity::has_opaque,
    react_api::{react_api, react_hook_call},
};
use crate::syntax::{children, field, unwrap_expr};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

#[derive(Clone, Copy)]
pub(super) enum ReactForm<'n> {
    Wrapper,
    CreateElement,
    /// `jsx`, `jsxs` and `jsxDEV`, which carry children in the props.
    AutomaticElement,
    ContextRead,
    /// `useMemo` with this callback, on the first render.
    Memo(Ast<'n>),
}

impl<'a> Compiler<'a> {
    pub(super) fn react_form<'n>(
        &self,
        scope: Scope<'_>,
        node: Ast<'n>,
        call: &Call<'n>,
    ) -> Option<ReactForm<'n>> {
        let exports = [
            "forwardRef",
            "memo",
            "createElement",
            "jsx",
            "jsxs",
            "jsxDEV",
            "useContext",
        ];
        if let Some((local, api)) = react_api(scope.file, call.function, &exports)
            && !scope.lexical.contains(&local)
        {
            return Some(match api.as_str() {
                "forwardRef" | "memo" => ReactForm::Wrapper,
                "createElement" => ReactForm::CreateElement,
                "useContext" => ReactForm::ContextRead,
                _ => ReactForm::AutomaticElement,
            });
        }
        if !self.first_visit_hooks || !react_hook_call(scope.file, node, &["useMemo"]) {
            return None;
        }
        let callback = call.arguments.first().map(|node| unwrap_expr(*node))?;
        let takes_nothing =
            field(callback, "parameters").is_none_or(|parameters| children(parameters).is_empty());
        (is_function(callback) && takes_nothing).then_some(ReactForm::Memo(callback))
    }

    pub(super) fn react_call(
        &mut self,
        scope: Scope<'_>,
        form: ReactForm<'_>,
        call: &Call<'_>,
    ) -> Option<m::Expr> {
        match form {
            ReactForm::Wrapper => {
                let [render] = call.arguments.as_slice() else {
                    return None;
                };
                let wrapped = self.operand(scope, *render);
                // These React wrappers are transparent for static rendering: the wrapped render
                // function is the evidence, while wrapper identity metadata stays outside the
                // model.
                matches!(wrapped, m::Expr::Function { .. }).then_some(wrapped)
            }
            ReactForm::CreateElement => self.react_element(scope, call, false),
            ReactForm::AutomaticElement => self.react_element(scope, call, true),
            ReactForm::ContextRead => self.context_read(scope, call),
            ReactForm::Memo(callback) => Some(m::Expr::Call {
                callee: Box::new(self.function_node(scope.deeper(), callback)?),
                arguments: vec![],
            }),
        }
    }

    fn react_element(
        &mut self,
        scope: Scope<'_>,
        call: &Call<'_>,
        automatic: bool,
    ) -> Option<m::Expr> {
        let [tag, props, child_nodes @ ..] = call.arguments.as_slice() else {
            return None;
        };
        if (automatic && !child_nodes.is_empty())
            || call
                .arguments
                .iter()
                .any(|argument| argument.kind() == "spread_element")
        {
            return None;
        }
        let tag = self.operand(scope, *tag);
        let props = unwrap_expr(*props);
        let props = if props.kind() == "null" {
            m::Expr::Object {
                properties: BTreeMap::new(),
            }
        } else {
            self.operand(scope, props)
        };
        let children = match child_nodes {
            [] => m::Expr::Undefined,
            [child] => self.operand(scope, *child),
            children => {
                let items = children
                    .iter()
                    .map(|child| self.operand(scope, *child))
                    .collect();
                builtin("array", items)
            }
        };
        if has_opaque(&tag) || has_opaque(&props) || has_opaque(&children) {
            return None;
        }
        let operation = if automatic {
            "react.jsx"
        } else {
            "react.createElement"
        };
        Some(builtin(operation, vec![tag, props, children]))
    }

    fn context_read(&mut self, scope: Scope<'_>, call: &Call<'_>) -> Option<m::Expr> {
        let [argument] = call.arguments.as_slice() else {
            return None;
        };
        let argument = unwrap_expr(*argument);
        let name = scope.file.text(argument);
        if argument.kind() != "identifier" || scope.lexical.contains(name) {
            return None;
        }
        let (context, target, declaration) =
            crate::provider::definition(self.files, scope.file, name)?;
        let create = field(declaration, "value").map(unwrap_expr)?;
        let default = match children(field(create, "arguments")?).first() {
            Some(default) => {
                let module = Scope::module(target, scope.depth);
                Some(self.operand(module, *default)).filter(|value| !has_opaque(value))
            }
            None => Some(m::Expr::Undefined),
        };
        Some(m::Expr::Context {
            context,
            path: vec![],
            default: default.map(Box::new),
        })
    }
}
