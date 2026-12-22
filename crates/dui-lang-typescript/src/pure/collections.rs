//! Owns lowering array and object literals.

use super::{Compiler, lexical::Scope, model_values::builtin};
use crate::render::object_key;
use crate::syntax::{File, children, field, first};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

/// An object literal as fragments that are merged in order.
#[derive(Default)]
struct ObjectParts {
    fragments: Vec<m::Expr>,
    /// Properties since the last fragment.
    properties: BTreeMap<String, m::Expr>,
}

impl ObjectParts {
    fn close_properties(&mut self) {
        if !self.properties.is_empty() {
            self.fragments.push(m::Expr::Object {
                properties: std::mem::take(&mut self.properties),
            });
        }
    }

    fn into_expr(mut self) -> m::Expr {
        if self.fragments.is_empty() {
            return m::Expr::Object {
                properties: self.properties,
            };
        }
        self.close_properties();
        builtin("object", self.fragments)
    }
}

fn is_named_property(file: &File, part: Ast<'_>) -> bool {
    match part.kind() {
        "pair" => {
            field(part, "key").is_some_and(|key| object_key(file, key).is_some())
                && field(part, "value").is_some()
        }
        "shorthand_property_identifier" => true,
        _ => false,
    }
}

impl<'a> Compiler<'a> {
    pub(super) fn array_literal(&mut self, scope: Scope<'_>, node: Ast<'_>) -> Option<m::Expr> {
        let parts = children(node);
        let has_spread = parts.iter().any(|part| part.kind() == "spread_element");
        let mut items = Vec::new();
        for part in parts {
            if part.kind() == "spread_element" {
                first(part)?;
            }
            items.push(self.spreadable(scope, part));
        }
        Some(if has_spread {
            builtin("array", items)
        } else {
            m::Expr::Array { items }
        })
    }

    pub(super) fn object_literal(&mut self, scope: Scope<'_>, node: Ast<'_>) -> Option<m::Expr> {
        let parts = children(node);
        if let [spread, named @ ..] = parts.as_slice()
            && spread.kind() == "spread_element"
            && named
                .iter()
                .all(|part| is_named_property(scope.file, *part))
        {
            let base = Some(Box::new(self.operand(scope, first(*spread)?)));
            let mut fields = BTreeMap::new();
            for part in named {
                let (key, value) = self.named_property(scope, *part)?;
                fields.insert(key, value);
            }
            return Some(m::Expr::Record { base, fields });
        }
        let mut object = ObjectParts::default();
        for part in parts {
            if part.kind() == "spread_element" {
                object.close_properties();
                let value = self.operand(scope, first(part)?);
                object.fragments.push(value);
            } else if part.kind() == "pair"
                && let Some(key) =
                    field(part, "key").filter(|key| key.kind() == "computed_property_name")
            {
                let value = field(part, "value")?;
                let key = first(key)?;
                object.close_properties();
                // Computed object-literal keys are evaluated before the object is
                // created (ECMA-262 ObjectLiteral evaluation). Keep string/number
                // keys bounded in the objectEntry runtime instead of guessing names.
                // https://tc39.es/ecma262/#sec-object-initializer-runtime-semantics-evaluation
                let entry = vec![self.operand(scope, key), self.operand(scope, value)];
                object.fragments.push(builtin("objectEntry", entry));
            } else {
                let (key, value) = self.named_property(scope, part)?;
                object.properties.insert(key, value);
            }
        }
        Some(object.into_expr())
    }

    fn named_property(&mut self, scope: Scope<'_>, part: Ast<'_>) -> Option<(String, m::Expr)> {
        let (key, value) = match part.kind() {
            "pair" => {
                let value = field(part, "value")?;
                let key = field(part, "key").unwrap_or(part);
                (object_key(scope.file, key)?, value)
            }
            "shorthand_property_identifier" => (scope.file.text(part).to_owned(), part),
            _ => return None,
        };
        Some((key, self.operand(scope, value)))
    }
}
