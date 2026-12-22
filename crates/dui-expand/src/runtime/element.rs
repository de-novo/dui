//! Elements and functions passed as values.

use super::json::runtime_json;
use super::value::{FunctionContent, RuntimeObject, RuntimeValue, Scope};
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub(crate) fn runtime_element(tag: RuntimeValue, props: RuntimeValue) -> RuntimeValue {
    let mut fields = BTreeMap::new();
    fields.insert("$duiElement".into(), RuntimeValue::Bool(true));
    fields.insert("tag".into(), tag);
    fields.insert("props".into(), props);
    RuntimeValue::Object(Rc::new(RuntimeObject {
        excluded_keys: BTreeSet::new(),
        fields,
        closed: true,
    }))
}

pub(crate) fn as_runtime_element(
    value: &RuntimeValue,
) -> Option<(&RuntimeValue, &Rc<RuntimeObject>)> {
    let RuntimeValue::Object(object) = value else {
        return None;
    };
    if !matches!(
        object.fields.get("$duiElement"),
        Some(RuntimeValue::Bool(true))
    ) {
        return None;
    }
    let tag = object.fields.get("tag")?;
    let Some(RuntimeValue::Object(props)) = object.fields.get("props") else {
        return None;
    };
    Some((tag, props))
}

fn empty_location() -> sm::Location {
    sm::Location {
        file: String::new(),
        line: 0,
        column: 0,
        start: 0,
        end: 0,
    }
}

pub(crate) fn runtime_location(scope: &Scope) -> sm::Location {
    scope
        .runtime_location
        .clone()
        .unwrap_or_else(empty_location)
}

pub(crate) fn as_function_content(value: &RuntimeValue, scope: &Scope) -> Option<FunctionContent> {
    match value {
        RuntimeValue::FunctionContent(function) => Some((**function).clone()),
        RuntimeValue::Object(object) => {
            let kind = object.fields.get("kind")?;
            if !matches!(kind, RuntimeValue::String(kind) if kind == "renderFunction") {
                return None;
            }
            let json = runtime_json(value)?;
            let sm::Node::RenderFunction(node) = serde_json::from_value::<sm::Node>(json).ok()?
            else {
                return None;
            };
            Some(FunctionContent {
                parameters: node.parameters,
                nodes: node.children,
                scope: scope.clone(),
            })
        }
        _ => None,
    }
}

pub(crate) fn function_content_from_node(
    node: &sm::Node,
    scope: &Scope,
) -> Option<FunctionContent> {
    if let sm::Node::RenderFunction(function) = node {
        Some(FunctionContent {
            parameters: function.parameters.clone(),
            nodes: function.children.clone(),
            scope: scope.clone(),
        })
    } else {
        None
    }
}
