//! Owns lowering one expression by its syntax kind.

use super::{
    Compiler, MAX_DEPTH,
    lexical::Scope,
    model_values::{binary, binding, builtin, conditional, index, literal},
    opacity::{has_opaque, is_opaque},
    syntax_facts::pure_literal,
};
use crate::syntax::{children, field, first, unwrap_expr};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

const BINARY_OPERATORS: [&str; 17] = [
    "+", "-", "*", "/", "%", "&&", "||", "??", "in", "===", "!==", "==", "!=", ">", ">=", "<", "<=",
];

/// The operation behind a global function that converts its argument.
pub(super) fn conversion_builtin(name: &str) -> Option<&'static str> {
    Some(match name {
        "Boolean" => "boolean",
        "Number" => "number",
        "String" => "string",
        "encodeURIComponent" => "encodeURIComponent",
        _ => return None,
    })
}

impl<'a> Compiler<'a> {
    pub(super) fn expression(&mut self, scope: Scope<'_>, node: Ast<'_>) -> m::Expr {
        let node = unwrap_expr(node);
        let within_budget = scope.depth < MAX_DEPTH && self.spend();
        within_budget
            .then(|| self.proven_expression(scope, node))
            .flatten()
            .unwrap_or_else(|| self.opaque_expr(scope, node))
    }

    /// Lower a part of the expression at `scope`, one level deeper.
    pub(super) fn operand(&mut self, scope: Scope<'_>, node: Ast<'_>) -> m::Expr {
        self.expression(scope.deeper(), node)
    }

    fn operand_field(&mut self, scope: Scope<'_>, node: Ast<'_>, name: &str) -> m::Expr {
        self.operand(scope, field(node, name).unwrap_or(node))
    }

    /// Lower an array element or call argument that may be a spread. Function-call spread uses
    /// the same bounded iterable evidence as array spread; expansion flattens only proven
    /// arrays and keeps others unknown.
    /// https://tc39.es/ecma262/#sec-argumentlistevaluation
    pub(super) fn spreadable(&mut self, scope: Scope<'_>, node: Ast<'_>) -> m::Expr {
        if node.kind() == "spread_element"
            && let Some(value) = first(node)
        {
            return builtin("spread", vec![self.operand(scope, value)]);
        }
        self.operand(scope, node)
    }

    /// `None` means the expression is outside the supported subset.
    fn proven_expression(&mut self, scope: Scope<'_>, node: Ast<'_>) -> Option<m::Expr> {
        let file = scope.file;
        if let Some(value) = pure_literal(file, node) {
            return Some(m::Expr::Literal { value });
        }
        if let Some(environment) = self.environment_expression(scope, node) {
            return Some(environment);
        }
        match node.kind() {
            "undefined" => Some(m::Expr::Undefined),
            "identifier" | "shorthand_property_identifier" => self.name_expression(scope, node),
            "array" => self.array_literal(scope, node),
            "object" => self.object_literal(scope, node),
            "template_string" => self.template_string(scope, node),
            "ternary_expression" => Some(conditional(
                self.operand_field(scope, node, "condition"),
                self.operand_field(scope, node, "consequence"),
                self.operand_field(scope, node, "alternative"),
            )),
            "unary_expression" => self.unary_expression(scope, node),
            "binary_expression" => {
                let operator = binary_operator(scope, node)?;
                let left = self.operand_field(scope, node, "left");
                let right = self.operand_field(scope, node, "right");
                Some(binary(operator, left, right))
            }
            "member_expression" => self.member_expression(scope, node),
            "subscript_expression" => {
                let object = self.operand_field(scope, node, "object");
                if is_opaque(&object) {
                    return None;
                }
                let key = self.operand_field(scope, node, "index");
                Some(index(object, key, field(node, "optional_chain").is_some()))
            }
            "new_expression" => self.new_expression(scope, node),
            "arrow_function" | "function_expression" => self.function_node(scope.deeper(), node),
            "call_expression" => self.call_expression(scope.deeper(), node),
            _ => None,
        }
    }

    fn name_expression(&mut self, scope: Scope<'_>, node: Ast<'_>) -> Option<m::Expr> {
        let name = scope.file.text(node);
        match name {
            "undefined" => return Some(m::Expr::Undefined),
            "document" if self.static_html.is_some() && self.is_global(scope, name) => {
                return Some(m::Expr::Object {
                    properties: BTreeMap::new(),
                });
            }
            "NaN" if self.is_global(scope, name) => return Some(builtin("nan", vec![])),
            "Infinity" if self.is_global(scope, name) => return Some(builtin("infinity", vec![])),
            _ => {}
        }
        if scope.lexical.contains(name) {
            return Some(binding(name));
        }
        if let Some(value) = self.host_value(scope, name) {
            return Some(value);
        }
        if let Some(conversion) = conversion_builtin(name)
            && self.is_global(scope, name)
        {
            return Some(m::Expr::Function {
                parameters: vec![m::BindingPattern::Identifier {
                    name: "value".into(),
                }],
                body: Box::new(builtin(conversion, vec![binding("value")])),
            });
        }
        self.symbol_expression(scope.file, name, scope.depth + 1)
    }

    fn template_string(&mut self, scope: Scope<'_>, node: Ast<'_>) -> Option<m::Expr> {
        let parts = children(node);
        if parts.len() > 32
            || !parts
                .iter()
                .all(|part| matches!(part.kind(), "string_fragment" | "template_substitution"))
        {
            return None;
        }
        let mut text = literal("");
        for part in parts {
            let piece = if part.kind() == "string_fragment" {
                literal(scope.file.text(part))
            } else if let Some(value) = first(part) {
                self.operand(scope, value)
            } else {
                continue;
            };
            text = binary("+", text, piece);
        }
        Some(text)
    }

    fn unary_expression(&mut self, scope: Scope<'_>, node: Ast<'_>) -> Option<m::Expr> {
        match scope.file.name(node, "operator")? {
            "void" => {
                let value = self.operand_field(scope, node, "argument");
                (!has_opaque(&value)).then_some(m::Expr::Undefined)
            }
            operator @ ("!" | "-" | "typeof") => Some(m::Expr::Unary {
                operator: operator.into(),
                value: Box::new(self.operand_field(scope, node, "argument")),
            }),
            _ => None,
        }
    }

    fn member_expression(&mut self, scope: Scope<'_>, node: Ast<'_>) -> Option<m::Expr> {
        let object_node = field(node, "object").unwrap_or(node);
        let optional = field(node, "optional_chain").is_some();
        // tree-sitter-typescript currently gives a postfix non-null assertion on the
        // right operand of a binary expression wider scope than TypeScript does:
        // `a - b!.x` is shaped as `(a - b)!.x`. Reassociate only the direct,
        // unparenthesized binary shape; a parenthesized `(a - b)!.x` keeps the
        // non-null expression node below the member object and follows the generic path.
        if !optional
            && object_node.kind() == "non_null_expression"
            && let Some(operation) = first(object_node)
            && operation.kind() == "binary_expression"
        {
            let operator = binary_operator(scope, operation)?;
            let property = scope.file.name(node, "property")?;
            let object = self.operand_field(scope, operation, "right");
            let left = self.operand_field(scope, operation, "left");
            let right = index(object, literal(property), false);
            return Some(binary(operator, left, right));
        }
        let object = self.operand(scope, object_node);
        if is_opaque(&object) {
            return None;
        }
        let property = scope.file.name(node, "property")?;
        Some(index(object, literal(property), optional))
    }

    fn new_expression(&mut self, scope: Scope<'_>, node: Ast<'_>) -> Option<m::Expr> {
        let constructor = field(node, "constructor").map(unwrap_expr)?;
        let name = scope.file.text(constructor);
        if constructor.kind() != "identifier" || !self.is_global(scope, name) {
            return None;
        }
        let arguments: Vec<_> = field(node, "arguments")
            .map(children)
            .unwrap_or_default()
            .into_iter()
            .map(|argument| self.operand(scope, argument))
            .collect();
        let operation = match (name, arguments.len()) {
            ("URL", 1 | 2) => "url.create",
            ("URLSearchParams", 0 | 1) => "urlSearchParams",
            ("Set", 0 | 1) => "set",
            ("Map", 0 | 1) => "map.create",
            _ => return None,
        };
        Some(builtin(operation, arguments))
    }
}

fn binary_operator<'f>(scope: Scope<'f>, node: Ast<'_>) -> Option<&'f str> {
    scope
        .file
        .name(node, "operator")
        .filter(|operator| BINARY_OPERATORS.contains(operator))
}
