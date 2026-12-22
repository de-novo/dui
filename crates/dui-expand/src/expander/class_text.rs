//! Class and text expressions evaluated in source order.

use super::state::Expander;
use crate::class_expr;
use crate::expr_label::expr_label;
use crate::runtime::js_value::runtime_string;
use crate::runtime::value::{RuntimeValue, Scope};
use dui_core::source_model as sm;
use serde_json::Value;
use std::collections::BTreeMap;

impl<'a> Expander<'a> {
    pub(crate) fn class_exprs_in_ordered_source(expr: &sm::Expr) -> Vec<(String, sm::Expr)> {
        fn visit(expr: &sm::Expr, out: &mut Vec<(String, sm::Expr)>) {
            match expr {
                sm::Expr::Object { properties } => {
                    for (key, value) in properties {
                        if class_expr::is_class_prop(key) {
                            out.retain(|(existing, _)| existing != key);
                            out.push((key.clone(), value.clone()));
                        }
                    }
                }
                sm::Expr::Record { base, fields } => {
                    if let Some(base) = base {
                        visit(base, out);
                    }
                    for (key, value) in fields {
                        if class_expr::is_class_prop(key) {
                            out.retain(|(existing, _)| existing != key);
                            out.push((key.clone(), value.clone()));
                        }
                    }
                }
                sm::Expr::Literal {
                    value: Value::Object(fields),
                } => {
                    for (key, value) in fields {
                        if class_expr::is_class_prop(key) {
                            out.retain(|(existing, _)| existing != key);
                            out.push((
                                key.clone(),
                                sm::Expr::Literal {
                                    value: value.clone(),
                                },
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        visit(expr, &mut out);
        out
    }

    pub(crate) fn note_ordered_class_source(
        &mut self,
        source: &sm::Expr,
        scope: &Scope,
        instance: &sm::Instance,
        class_values: &mut BTreeMap<String, crate::runtime::value::ClassText>,
    ) {
        for (key, expr) in Self::class_exprs_in_ordered_source(source) {
            let mut class_budget = 1_024;
            let mut class_value = self.eval_class_text(&expr, scope, true, &mut class_budget);
            class_value.add_source(sm::CallerClassSource {
                instance: instance.id.clone(),
                prop: key.clone(),
                location: instance.location.clone(),
            });
            class_values.insert(key, class_value);
        }
    }

    pub(crate) fn note_runtime_class_entries(
        entries: &[(String, RuntimeValue)],
        instance: &sm::Instance,
        class_values: &mut BTreeMap<String, crate::runtime::value::ClassText>,
    ) {
        for (key, field) in entries {
            if !class_expr::is_class_prop(key) {
                continue;
            }
            match field {
                RuntimeValue::String(text) => {
                    let mut class_value = crate::runtime::value::ClassText::literal(text);
                    class_value.add_source(sm::CallerClassSource {
                        instance: instance.id.clone(),
                        prop: key.clone(),
                        location: instance.location.clone(),
                    });
                    class_values.insert(key.clone(), class_value);
                }
                RuntimeValue::Null | RuntimeValue::Undefined => {
                    class_values.remove(key);
                }
                _ => {
                    let mut class_value = crate::runtime::value::ClassText::unknown();
                    class_value.add_source(sm::CallerClassSource {
                        instance: instance.id.clone(),
                        prop: key.clone(),
                        location: instance.location.clone(),
                    });
                    class_values.insert(key.clone(), class_value);
                }
            }
        }
    }

    pub(crate) fn expand_text(&mut self, text: &sm::Text, scope: &Scope) -> Vec<sm::Node> {
        let mut out = Vec::new();
        let mut parts: Vec<sm::Expr> = Vec::new();
        let flush = |out: &mut Vec<sm::Node>, parts: &mut Vec<sm::Expr>| {
            if !parts.is_empty() {
                out.push(sm::Node::Text(sm::Text {
                    id: text.id.clone(),
                    parts: std::mem::take(parts),
                    location: text.location.clone(),
                }));
            }
        };
        for expr in &text.parts {
            let mut budget = 262_144;
            let value = self.eval_expr(expr, scope, None, &mut budget);
            if value.known {
                match &value.value {
                    RuntimeValue::String(text_value) => {
                        parts.push(sm::Expr::Literal {
                            value: Value::String(text_value.clone()),
                        });
                        continue;
                    }
                    RuntimeValue::Number(number) => {
                        parts.push(sm::Expr::Literal {
                            value: Value::String(
                                runtime_string(&RuntimeValue::Number(*number)).unwrap_or_default(),
                            ),
                        });
                        continue;
                    }
                    RuntimeValue::NodeContent(content) => {
                        flush(&mut out, &mut parts);
                        out.extend(self.expand_content(content, &scope.contexts));
                        continue;
                    }
                    RuntimeValue::Bool(_) | RuntimeValue::Null | RuntimeValue::Undefined => {
                        continue;
                    }
                    RuntimeValue::Array(_)
                    | RuntimeValue::LocalArray(_)
                    | RuntimeValue::LocalMap(_)
                    | RuntimeValue::Object(_)
                    | RuntimeValue::FunctionContent(_)
                    | RuntimeValue::PureFunction(_) => {}
                    RuntimeValue::Unknown => {}
                }
            }
            if !value.known
                || matches!(
                    value.value,
                    RuntimeValue::Array(_)
                        | RuntimeValue::LocalArray(_)
                        | RuntimeValue::LocalMap(_)
                        | RuntimeValue::Object(_)
                )
            {
                flush(&mut out, &mut parts);
                let reason = if !value.known {
                    self.unproven_expr_reason(expr, scope)
                } else {
                    format!(
                        "{} - not drawable as text: evaluates to a composite value",
                        expr_label(expr)
                    )
                };
                out.push(self.placeholder_for_expr(reason, expr, &text.location));
            }
        }
        flush(&mut out, &mut parts);
        out
    }

    pub(crate) fn eval_ordered_element_class_text(
        &mut self,
        props: &BTreeMap<String, sm::Expr>,
        prop_sources: &[sm::Expr],
        scope: &Scope,
    ) -> Option<crate::runtime::value::ClassText> {
        let mut values: BTreeMap<String, crate::runtime::value::ClassText> = BTreeMap::new();
        for source in prop_sources {
            let extracted = Self::class_exprs_in_ordered_source(source);
            if extracted.is_empty() {
                let mut budget = 65_536;
                let value = self.eval_expr(source, scope, None, &mut budget);
                if value.known
                    && let RuntimeValue::Object(object) = &value.value
                {
                    for (key, field) in &object.fields {
                        if !class_expr::is_class_prop(key) {
                            continue;
                        }
                        match field {
                            RuntimeValue::String(text) => {
                                values.insert(
                                    key.clone(),
                                    crate::runtime::value::ClassText::literal(text),
                                );
                            }
                            RuntimeValue::Null | RuntimeValue::Undefined => {
                                values.remove(key);
                            }
                            _ => {
                                values.insert(
                                    key.clone(),
                                    crate::runtime::value::ClassText::unknown(),
                                );
                            }
                        }
                    }
                    let key = "className";
                    if !object.fields.contains_key(key) && Self::object_can_carry_key(object, key) {
                        values.insert(key.to_owned(), crate::runtime::value::ClassText::unknown());
                    }
                } else if !value.known || matches!(value.value, RuntimeValue::Unknown) {
                    for class_value in values.values_mut() {
                        class_value.required.clear();
                        class_value.open = true;
                    }
                }
                continue;
            }
            for (key, expr) in extracted {
                let mut class_budget = 1_024;
                let value = self.eval_class_text(&expr, scope, true, &mut class_budget);
                values.insert(key, value);
            }
        }
        for name in ["className", "class"] {
            if let Some(expr) = props.get(name) {
                let mut budget = 1_024;
                let value = self.eval_class_text(expr, scope, true, &mut budget);
                values.insert(name.to_owned(), value);
            }
        }
        let mut class_text: Option<crate::runtime::value::ClassText> = None;
        for name in ["className", "class"] {
            if let Some(value) = values.get(name) {
                class_text = Some(match class_text {
                    None => value.clone(),
                    Some(previous) => previous
                        .concat(&crate::runtime::value::ClassText::literal(" "))
                        .concat(value),
                });
            }
        }
        class_text
    }
}
