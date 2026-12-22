//! Element and component props evaluated in their scope.

use super::state::Expander;
use crate::dom_facts::DomFacts;
use crate::runtime::js_value::runtime_string;
use crate::runtime::json::exact_json_runtime;
use crate::runtime::value::{Eval, RuntimeObject, RuntimeValue, Scope};
use dui_core::source_model as sm;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

impl<'a> Expander<'a> {
    pub(crate) fn evaluate_element_props(
        &mut self,
        props: &BTreeMap<String, sm::Expr>,
        prop_sources: &[sm::Expr],
        scope: &Scope,
    ) -> (BTreeMap<String, RuntimeValue>, bool) {
        let mut out: BTreeMap<String, RuntimeValue> = BTreeMap::new();
        let mut attrs_closed = true;
        for source in prop_sources {
            let mut budget = 262_144;
            let value = self.eval_expr(source, scope, None, &mut budget);
            if value.known
                && let Some(entries) = Self::object_entries(&value.value)
            {
                if let RuntimeValue::Object(object) = &value.value
                    && !object.closed
                {
                    attrs_closed = false;
                    for key in out.keys().cloned().collect::<Vec<_>>() {
                        if !object.excluded_keys.contains(&key) {
                            out.insert(key, RuntimeValue::Unknown);
                        }
                    }
                }
                for (key, value) in entries {
                    out.insert(key, value);
                }
                continue;
            }
            if let Some(fields) = self.unresolved_spread_fields(source, scope, &mut budget) {
                for (key, field) in fields {
                    out.insert(
                        key,
                        if field.known {
                            field.value
                        } else {
                            RuntimeValue::Unknown
                        },
                    );
                }
            } else {
                attrs_closed = false;
                for key in out.keys().cloned().collect::<Vec<_>>() {
                    out.insert(key, RuntimeValue::Unknown);
                }
            }
        }
        for (name, expr) in props {
            let mut budget = 262_144;
            let value = self.eval_expr(expr, scope, None, &mut budget);
            if !value.known {
                if name.starts_with("...") {
                    attrs_closed = false;
                } else {
                    out.insert(name.clone(), RuntimeValue::Unknown);
                }
                continue;
            }
            if matches!(value.value, RuntimeValue::Undefined | RuntimeValue::Null) {
                out.remove(name);
                continue;
            }
            if name.starts_with("...") {
                if let RuntimeValue::Object(object) = &value.value {
                    if !object.closed {
                        attrs_closed = false;
                    }
                    for (key, value) in object.fields.iter() {
                        out.insert(key.clone(), value.clone());
                    }
                } else {
                    attrs_closed = false;
                }
            } else {
                out.insert(name.clone(), value.value);
            }
        }
        (out, attrs_closed)
    }

    pub(crate) fn expr_runtime(expr: &sm::Expr) -> Option<RuntimeValue> {
        match expr {
            sm::Expr::Literal { value } => Some(exact_json_runtime(value)),
            _ => None,
        }
    }

    pub(crate) fn merge_delegated_node(
        &mut self,
        node: sm::Node,
        delegated: &BTreeMap<String, RuntimeValue>,
        contexts: &Option<Rc<BTreeMap<String, Eval>>>,
        class_unproven: bool,
        delegated_attrs_closed: bool,
    ) -> sm::Node {
        match node {
            sm::Node::Element(mut element) => {
                // A later delegation may change even a previously proven host.
                if let Some(facts) = self.dom_facts.get_mut(&element.id) {
                    facts.host = None;
                }
                if !delegated_attrs_closed {
                    self.dom_facts
                        .insert(element.id.clone(), DomFacts::default());
                }
                let render_class = element.props.get("className").and_then(Self::expr_runtime);
                if let Some(internal_class) = delegated.get("className") {
                    let merged = match (render_class, internal_class.clone()) {
                        (Some(render), internal) => RuntimeValue::Array(vec![render, internal]),
                        (None, internal) => internal,
                    };
                    if let Some(expr) = Self::literal_expr(&merged) {
                        element.props.insert("className".into(), expr);
                    }
                    if element.module.is_none() {
                        element.unresolved_style.push(sm::UnresolvedStyle {
                            css_property: None,
                            syntax: sm::StyleSyntax::Class,
                            text: "useRender merged className".into(),
                            reason: "Delegated classes were not part of the source element cascade"
                                .into(),
                            location: element.location.clone(),
                        });
                    }
                }
                if class_unproven {
                    element.unresolved_style.push(sm::UnresolvedStyle {
                        css_property: None,
                        syntax: sm::StyleSyntax::Class,
                        text: "useRender delegated className".into(),
                        reason: "Delegated className expression could not be proven".into(),
                        location: element.location.clone(),
                    });
                }
                match (delegated.get("style"), element.props.get("style").cloned()) {
                    (Some(internal), Some(render_expr)) => {
                        let render = Self::expr_runtime(&render_expr);
                        let merged = match (internal, render) {
                            (
                                RuntimeValue::Object(internal),
                                Some(RuntimeValue::Object(render)),
                            ) => {
                                let mut fields = internal.fields.clone();
                                fields.extend(render.fields.clone());
                                RuntimeValue::Object(Rc::new(RuntimeObject {
                                    excluded_keys: BTreeSet::new(),
                                    fields,
                                    closed: internal.closed && render.closed,
                                }))
                            }
                            (internal, _) => internal.clone(),
                        };
                        if let Some(expr) = Self::literal_expr(&merged) {
                            element.props.insert("style".into(), expr);
                        }
                    }
                    (Some(internal), None) => {
                        if let Some(expr) = Self::literal_expr(internal) {
                            element.props.insert("style".into(), expr);
                        }
                    }
                    _ => {}
                }
                for (key, value) in delegated {
                    if matches!(key.as_str(), "className" | "style" | "children" | "ref")
                        || key.starts_with("...")
                        || (key.starts_with("on")
                            && key.chars().nth(2).is_some_and(|c| c.is_uppercase()))
                    {
                        continue;
                    }
                    if element.props.contains_key(key) {
                        continue;
                    }
                    if let Some(expr) = Self::literal_expr(value) {
                        element.props.insert(key.clone(), expr);
                    }
                }
                if element.children.is_empty()
                    && let Some(children) = delegated.get("children")
                {
                    match children {
                        RuntimeValue::NodeContent(content) => {
                            element.children = self.expand_content(content, contexts);
                        }
                        RuntimeValue::String(text) => {
                            element.children = vec![sm::Node::Text(sm::Text {
                                id: format!("{}/children", element.id),
                                parts: vec![sm::Expr::Literal {
                                    value: Value::String(text.clone()),
                                }],
                                location: element.location.clone(),
                            })];
                        }
                        RuntimeValue::Number(number) => {
                            element.children = vec![sm::Node::Text(sm::Text {
                                id: format!("{}/children", element.id),
                                parts: vec![sm::Expr::Literal {
                                    value: Value::String(
                                        runtime_string(&RuntimeValue::Number(*number))
                                            .unwrap_or_default(),
                                    ),
                                }],
                                location: element.location.clone(),
                            })];
                        }
                        _ => {}
                    }
                }
                sm::Node::Element(element)
            }
            sm::Node::Fragment(mut fragment) => {
                fragment.children = fragment
                    .children
                    .into_iter()
                    .map(|child| {
                        self.merge_delegated_node(
                            child,
                            delegated,
                            contexts,
                            class_unproven,
                            delegated_attrs_closed,
                        )
                    })
                    .collect();
                sm::Node::Fragment(fragment)
            }
            other => other,
        }
    }

    pub(crate) fn props_model(
        values: BTreeMap<String, RuntimeValue>,
    ) -> BTreeMap<String, sm::Expr> {
        values
            .into_iter()
            .filter(|(name, value)| {
                name != "children"
                    && !matches!(
                        value,
                        RuntimeValue::Undefined
                            | RuntimeValue::Null
                            | RuntimeValue::NodeContent(_)
                            | RuntimeValue::FunctionContent(_)
                    )
            })
            .filter_map(|(name, value)| {
                if matches!(value, RuntimeValue::Unknown) {
                    return Some((
                        name,
                        sm::Expr::Opaque {
                            text: "unproven runtime value".into(),
                            reads: vec![],
                        },
                    ));
                }
                Self::literal_expr(&value).map(|expr| (name, expr))
            })
            .collect()
    }
}
