//! Conditions of style declarations and the fields of style objects.

use super::state::Expander;
use crate::runtime::value::{RuntimeObject, RuntimeValue, Scope};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

impl<'a> Expander<'a> {
    pub(crate) fn rewrite_declarations(
        &mut self,
        declarations: &[sm::StyleDeclaration],
        scope: &Scope,
    ) -> Vec<sm::StyleDeclaration> {
        declarations
            .iter()
            .filter_map(|declaration| {
                let mut declaration = declaration.clone();
                if let Some(when) = &mut declaration.when
                    && let Some(expr) = &when.expr
                {
                    let rewritten = self.rewrite_expr(expr, scope);
                    when.expr = Some(rewritten);
                }
                if let Some(when) = &mut declaration.when
                    && let (Some(sm::Expr::Literal { value }), Some(equals)) =
                        (&when.expr, &when.equals)
                {
                    if value != equals {
                        return None;
                    }
                    when.expr = None;
                    when.equals = None;
                    if when.min_width.is_none()
                        && when.max_width.is_none()
                        && when.interaction.is_none()
                        && when.color_scheme.is_none()
                        && when.highlight.is_none()
                    {
                        declaration.when = None;
                    }
                }
                Some(declaration)
            })
            .collect()
    }

    pub(crate) fn object_entries(value: &RuntimeValue) -> Option<Vec<(String, RuntimeValue)>> {
        match value {
            RuntimeValue::Object(object) => Some(
                object
                    .fields
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect(),
            ),
            _ => None,
        }
    }

    pub(crate) fn object_can_carry_key(object: &RuntimeObject, key: &str) -> bool {
        object.fields.contains_key(key) || (!object.closed && !object.excluded_keys.contains(key))
    }

    pub(crate) fn note_open_object_class_keys(
        object: &RuntimeObject,
        class_values: &mut BTreeMap<String, crate::runtime::value::ClassText>,
    ) {
        let key = "className";
        if !object.fields.contains_key(key) && Self::object_can_carry_key(object, key) {
            class_values.insert(key.to_owned(), crate::runtime::value::ClassText::unknown());
        }
    }

    pub(crate) fn complete_scalar_style(object: &RuntimeObject) -> bool {
        object.closed
            && object.fields.values().all(|value| {
                matches!(
                    value,
                    RuntimeValue::Undefined
                        | RuntimeValue::Null
                        | RuntimeValue::String(_)
                        | RuntimeValue::Number(_)
                )
            })
    }
}
