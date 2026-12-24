//! Elements that were created as runtime values, expanded into nodes.

use super::state::{ElementInput, Expander};
use crate::runtime::element::{as_runtime_element, runtime_location};
use crate::runtime::js_value::runtime_string;
use crate::runtime::value::{Eval, PureFunction, RuntimeObject, RuntimeValue, Scope};
use dui_core::source_model as sm;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// The HTML and SVG elements a package component may create.
const RUNTIME_ELEMENTS: [&str; 53] = [
    "div", "span", "svg", "path", "circle", "rect", "line", "polyline", "polygon", "ellipse", "g",
    "defs", "use", "title", "a", "button", "input", "img", "p", "h1", "h2", "h3", "h4", "h5", "h6",
    "ul", "ol", "li", "table", "thead", "tbody", "tr", "th", "td", "form", "label", "select",
    "option", "textarea", "main", "section", "article", "header", "footer", "nav", "aside",
    "small", "strong", "em", "code", "pre", "br", "hr",
];

impl<'a> Expander<'a> {
    pub(crate) fn expand_runtime_children(
        &mut self,
        value: &RuntimeValue,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        match value {
            RuntimeValue::Undefined | RuntimeValue::Null | RuntimeValue::Bool(_) => Vec::new(),
            RuntimeValue::String(text) => vec![sm::Node::Text(sm::Text {
                id: format!("dui-runtime-child-{}", self.runtime_elements),
                parts: vec![sm::Expr::Literal {
                    value: Value::String(text.clone()),
                }],
                location: runtime_location(scope),
            })],
            RuntimeValue::Number(number) => vec![sm::Node::Text(sm::Text {
                id: format!("dui-runtime-child-{}", self.runtime_elements),
                parts: vec![sm::Expr::Literal {
                    value: Value::String(
                        runtime_string(&RuntimeValue::Number(*number)).unwrap_or_default(),
                    ),
                }],
                location: runtime_location(scope),
            })],
            RuntimeValue::Array(items) => {
                let items = items.clone();
                let mut out = Vec::new();
                for item in items {
                    out.extend(self.expand_runtime_children(&item, scope, stack));
                }
                out
            }
            RuntimeValue::LocalArray(items) => {
                let items = items.borrow().clone();
                let mut out = Vec::new();
                for item in items {
                    out.extend(self.expand_runtime_children(&item, scope, stack));
                }
                out
            }
            RuntimeValue::NodeContent(content) => {
                let content = content.clone();
                self.expand_content(&content, &scope.contexts)
            }
            RuntimeValue::Object(_) if as_runtime_element(value).is_some() => {
                self.expand_runtime_element(value, scope, stack)
            }
            _ => Vec::new(),
        }
    }

    pub(crate) fn expand_runtime_value(
        &mut self,
        value: &RuntimeValue,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        if as_runtime_element(value).is_some() {
            return self.expand_runtime_element(value, scope, stack);
        }
        self.expand_runtime_children(value, scope, stack)
    }

    /// Expand a framework element value produced by the bounded createElement/jsx lowering.
    /// Component tags are called as pure functions with `(props, ref)`; intrinsic tags use
    /// the same element pipeline as statically lowered JSX. No package code ever executes.
    pub(crate) fn expand_runtime_element(
        &mut self,
        value: &RuntimeValue,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        let Some((tag, props)) = as_runtime_element(value) else {
            return Vec::new();
        };
        let tag = match tag {
            RuntimeValue::PureFunction(function) => {
                return self.call_runtime_component(function, props, scope, stack);
            }
            RuntimeValue::String(tag) => tag,
            _ => {
                return vec![self.placeholder_with_subject(
                    "element type is unproven",
                    "element",
                    &runtime_location(scope),
                )];
            }
        };
        if !RUNTIME_ELEMENTS.contains(&tag.as_str()) {
            return vec![self.placeholder_with_subject(
                "unsupported intrinsic element",
                tag,
                &runtime_location(scope),
            )];
        }
        self.runtime_elements += 1;
        let id = format!("dui-runtime-element-{}", self.runtime_elements);
        let children = props
            .fields
            .get("children")
            .map(|value| self.expand_runtime_children(value, scope, stack))
            .unwrap_or_default();
        let mut prop_exprs = BTreeMap::new();
        for (key, value) in &props.fields {
            if matches!(key.as_str(), "children" | "ref")
                || matches!(value, RuntimeValue::Undefined | RuntimeValue::Null)
            {
                continue;
            }
            if let Some(expr) = Self::literal_expr(value) {
                prop_exprs.insert(key.clone(), expr);
            }
        }
        self.expand_element_like(
            ElementInput {
                id: &id,
                tag,
                role: None,
                role_provenance: None,
                module: None,
                package: None,
                prop_sources: &[],
                props: &prop_exprs,
                class_evidence: None,
                style: &[],
                unresolved_style: &[],
                unmodeled_style: &[],
                children: &children,
                shadow_root: None,
                drawing: None,
                location: &runtime_location(scope),
            },
            scope,
            stack,
        )
    }

    fn call_runtime_component(
        &mut self,
        function: &PureFunction,
        props: &RuntimeObject,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        if scope.pure_depth >= 24 {
            return vec![self.placeholder_with_subject(
                "component recursion limit",
                "component",
                &runtime_location(scope),
            )];
        }
        let mut fields = props.fields.clone();
        let reference = fields.remove("ref").unwrap_or(RuntimeValue::Undefined);
        let props = RuntimeValue::Object(Rc::new(RuntimeObject {
            excluded_keys: BTreeSet::new(),
            fields,
            closed: props.closed,
        }));
        let mut nested = function.scope.clone();
        nested.contexts = scope.contexts.clone();
        nested.viewport = scope.viewport.or(nested.viewport);
        nested.pure_depth = scope.pure_depth + 1;
        nested.runtime_location = scope.runtime_location.clone();
        let mut arguments = [props, reference].into_iter().map(Eval::known);
        for parameter in &function.parameters {
            Self::bind_pure_parameter(&mut nested, parameter, arguments.next());
        }
        let mut budget = 262_144;
        let result = self.eval_expr(&function.body, &nested, None, &mut budget);
        if !result.known {
            return vec![self.placeholder_with_subject(
                "package component result is unproven",
                "component",
                &runtime_location(scope),
            )];
        }
        self.expand_runtime_value(&result.value, &nested, stack)
    }
}
