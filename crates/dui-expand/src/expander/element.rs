//! One source element expanded with its props, class, style and children.

use super::inline_style::ElementStyle;
use super::state::{ElementInput, Expander};
use crate::dom_facts::DomFacts;
use crate::runtime::js_value::runtime_string;
use crate::runtime::value::{Eval, RuntimeValue, Scope};
use dui_core::source_model as sm;
use serde_json::Value;
use std::collections::BTreeMap;
use std::rc::Rc;

impl<'a> Expander<'a> {
    pub(crate) fn expand_element_like(
        &mut self,
        input: ElementInput<'_>,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        let ElementInput {
            id,
            tag,
            role,
            role_provenance,
            module,
            package,
            prop_sources,
            props,
            class_evidence: input_class_evidence,
            style,
            unresolved_style,
            unmodeled_style,
            children,
            shadow_root,
            drawing,
            location,
        } = input;
        if Self::is_route_outlet_element(role, children)
            && let Some(route_outlet) = &scope.route_outlet
        {
            self.report.expanded_outlets += 1;
            route_outlet.consumed.set(true);
            return self.expand_layout_chain(
                &route_outlet.chain,
                scope.contexts.clone(),
                route_outlet.viewport,
                &route_outlet.target_location,
            );
        }
        let (mut resolved, attrs_closed) = self.evaluate_element_props(props, prop_sources, scope);
        let instance_id = self.new_dom_instance(id, &resolved, attrs_closed);
        let class_text = self.eval_ordered_element_class_text(props, prop_sources, scope);
        if let Some(text) = &class_text
            && let Some(exact) = text.exact()
        {
            resolved.insert("className".to_owned(), RuntimeValue::String(exact));
        }
        let class_evidence = input_class_evidence.cloned().or_else(|| {
            class_text.as_ref().and_then(|text| {
                let evidence = text.evidence();
                (!evidence.closed || !evidence.classes.is_empty()).then_some(evidence)
            })
        });
        let expanded_children = resolved
            .get("children")
            .cloned()
            .and_then(|content| self.children_content(&content, id, location, &scope.contexts))
            .unwrap_or_else(|| self.expand_nodes(children, scope, stack));
        let mut resolved_style = self.rewrite_declarations(style, scope);
        let mut unresolved_style = unresolved_style.to_vec();
        let mut unmodeled_style = unmodeled_style.to_vec();
        if class_text.as_ref().and_then(|text| text.exact()).is_some() {
            unresolved_style.retain(|item| item.syntax != sm::StyleSyntax::Class);
        }
        self.apply_inline_style(
            ElementStyle {
                style: &mut resolved_style,
                unresolved: &mut unresolved_style,
                unmodeled: &mut unmodeled_style,
                location,
            },
            &resolved,
        );
        let expanded_shadow_root = shadow_root.map(|root| {
            Box::new(sm::ShadowRoot {
                children: root
                    .children
                    .as_ref()
                    .map(|children| self.expand_nodes(children, scope, stack)),
                ..root.clone()
            })
        });
        vec![sm::Node::Element(sm::Element {
            prop_sources: vec![],
            id: instance_id,
            tag: tag.to_owned(),
            role,
            role_provenance: role_provenance.cloned().map(Box::new),
            module,
            package,
            props: Self::props_model(resolved),
            class_evidence,
            style: resolved_style,
            unresolved_style,
            unmodeled_style,
            generated_text: None,
            generated_boxes: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            drawing: drawing.cloned().map(Box::new),
            control: None,
            symbol: None,
            particles: None,
            embedded_document: None,
            children: expanded_children,
            shadow_root: expanded_shadow_root,
            location: location.clone(),
        })]
    }

    fn new_dom_instance(
        &mut self,
        id: &str,
        resolved: &BTreeMap<String, RuntimeValue>,
        attrs_closed: bool,
    ) -> String {
        let instance_id = format!("__dui-dom-instance/{}#{id}", self.next_dom_instance);
        self.next_dom_instance += 1;
        self.dom_facts.insert(
            instance_id.clone(),
            DomFacts {
                attrs_closed,
                style_complete: attrs_closed
                    && match resolved.get("style") {
                        None => true,
                        Some(RuntimeValue::Object(object)) => Self::complete_scalar_style(object),
                        _ => false,
                    },
                host: None,
            },
        );
        self.dom_instance_source_ids
            .insert(instance_id.clone(), id.to_owned());
        instance_id
    }

    /// The nodes a `children` property stands for, or `None` when its value draws nothing known.
    pub(crate) fn children_content(
        &mut self,
        content: &RuntimeValue,
        id: &str,
        location: &sm::Location,
        contexts: &Option<Rc<BTreeMap<String, Eval>>>,
    ) -> Option<Vec<sm::Node>> {
        let text = match content {
            RuntimeValue::NodeContent(content) => {
                return Some(self.expand_content(content, contexts));
            }
            RuntimeValue::String(text) => text.clone(),
            RuntimeValue::Number(_) => runtime_string(content).unwrap_or_default(),
            _ => return None,
        };
        Some(vec![sm::Node::Text(sm::Text {
            id: format!("{id}/children"),
            parts: vec![sm::Expr::Literal {
                value: Value::String(text),
            }],
            location: location.clone(),
        })])
    }

    fn apply_inline_style(
        &mut self,
        target: ElementStyle<'_>,
        resolved: &BTreeMap<String, RuntimeValue>,
    ) {
        let Some(RuntimeValue::Object(object)) = resolved.get("style") else {
            return;
        };
        let inline_css = match resolved.get("data-dui-execution-inline-style") {
            Some(RuntimeValue::String(css)) => Some(dui_css::syntax::strip_css_comments(css)),
            _ => None,
        };
        self.apply_runtime_style_object(target, object, inline_css.as_deref());
    }
}
