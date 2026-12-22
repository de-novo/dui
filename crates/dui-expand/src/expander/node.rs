//! Expands any node of the source model.

use super::state::{ElementInput, Expander};
use crate::expr_label::expr_label;
use crate::runtime::js_value::{array_items, same_json, truthy};
use crate::runtime::json::{json_runtime, runtime_json};
use crate::runtime::value::{RuntimeValue, Scope};
use dui_core::source_model as sm;
use std::rc::Rc;

/// The most items of a list that are expanded.
const MAX_LIST_ITEMS: usize = 200;

impl<'a> Expander<'a> {
    pub(crate) fn expand_nodes(
        &mut self,
        nodes: &[sm::Node],
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        let mut out = Vec::new();
        for node in nodes {
            out.extend(self.expand_node(node, scope, stack));
        }
        out
    }

    pub(crate) fn record_edge_targets(&mut self, from: &str, scope: &Scope) {
        let Some(edge_ids) = self.edge_ids_by_from.get(from).cloned() else {
            return;
        };
        for edge_id in edge_ids {
            let Some(expr) = self.edge_targets_by_id.get(&edge_id).copied() else {
                continue;
            };
            let mut budget = 262_144;
            let value = self.eval_expr(expr, scope, None, &mut budget);
            let value = if value.known {
                runtime_json(&value.value)
            } else {
                None
            };
            self.edge_target_values
                .entry(edge_id)
                .or_default()
                .push(value);
        }
    }

    pub(crate) fn expand_node(
        &mut self,
        node: &sm::Node,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        self.record_edge_targets(node.id(), scope);
        match node {
            sm::Node::Fragment(fragment) => self.expand_fragment(fragment, scope, stack),
            sm::Node::Element(element) => self.expand_element(element, scope, stack),
            sm::Node::Layer(layer) => {
                let children = self.expand_nodes(&layer.children, scope, stack);
                let child = self.single_child(children, &layer.location);
                vec![sm::Node::Layer(sm::Layer {
                    id: layer.id.clone(),
                    style: self.rewrite_declarations(&layer.style, scope),
                    from: layer.from.clone(),
                    children: vec![child],
                    location: layer.location.clone(),
                })]
            }
            sm::Node::Instance(instance) => self.expand_instance(instance, scope, stack),
            sm::Node::Text(text) => self.expand_text(text, scope),
            sm::Node::Branch(branch) => self.expand_branch(branch, scope, stack),
            sm::Node::List(list) => self.expand_list(list, scope, stack),
            sm::Node::Outlet(outlet) => {
                self.report.expanded_outlets += 1;
                match scope.slots.get(&outlet.slot) {
                    Some(RuntimeValue::NodeContent(content)) => {
                        self.expand_content(content, &scope.contexts)
                    }
                    _ => Vec::new(),
                }
            }
            sm::Node::RenderFunction(_) => {
                vec![self.placeholder_with_subject(
                    "render function value",
                    "render",
                    node.location(),
                )]
            }
            sm::Node::Invoke(invoke) => self.expand_invoke(invoke, scope, stack),
            sm::Node::CreateElement(create) => self.expand_create_element(create, scope, stack),
            sm::Node::Placeholder(placeholder) => {
                self.count_placeholder(&placeholder.reason);
                let mut placeholder = placeholder.clone();
                if placeholder.subject.is_none() {
                    placeholder.subject = Some("placeholder".to_owned());
                }
                vec![sm::Node::Placeholder(placeholder)]
            }
        }
    }

    fn expand_fragment(
        &mut self,
        fragment: &sm::Fragment,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        let Some(provides) = &fragment.provides else {
            return self.expand_nodes(&fragment.children, scope, stack);
        };
        if self.static_expansion {
            if let Some((host, _)) = provides
                .context
                .strip_prefix("default-host:")
                .and_then(|s| s.split_once(':'))
                && let sm::Expr::Object { properties } = &provides.value
                && let [sm::Node::Element(source)] = fragment.children.as_slice()
                && source.module.is_some()
            {
                let nodes = self.expand_nodes(&fragment.children, scope, stack);
                if let [sm::Node::Element(element)] = nodes.as_slice()
                    && !properties.is_empty()
                    && properties
                        .values()
                        .all(|expr| self.is_proven_absent(expr, scope))
                    && let Some(facts) = self.dom_facts.get_mut(&element.id)
                    && facts.attrs_closed
                {
                    facts.host = Some(host.to_owned());
                }
                return nodes;
            }
            if let Some((part, rule)) = provides
                .context
                .strip_prefix("selection:")
                .and_then(|name| name.split_once(':'))
            {
                return self.expand_selection(part, rule, fragment, scope, stack);
            }
        }
        let mut budget = 262_144;
        let value = self.eval_expr(&provides.value, scope, None, &mut budget);
        let mut contexts = scope.contexts.as_deref().cloned().unwrap_or_default();
        contexts.insert(provides.context.clone(), value);
        let mut inner = scope.clone();
        inner.contexts = Some(Rc::new(contexts));
        self.expand_nodes(&fragment.children, &inner, stack)
    }

    fn is_proven_absent(&mut self, expr: &sm::Expr, scope: &Scope) -> bool {
        let value = self.eval_expr(expr, scope, None, &mut 262_144);
        value.known
            && matches!(
                value.value,
                RuntimeValue::Undefined | RuntimeValue::Bool(false)
            )
    }

    fn expand_element(
        &mut self,
        element: &sm::Element,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        let mut nodes = self.expand_element_like(
            ElementInput {
                id: &element.id,
                tag: &element.tag,
                role: element.role,
                role_provenance: element.role_provenance.as_deref(),
                module: element.module.clone(),
                package: element.package.clone(),
                prop_sources: &element.prop_sources,
                props: &element.props,
                class_evidence: element.class_evidence.as_ref(),
                style: &element.style,
                unresolved_style: &element.unresolved_style,
                unmodeled_style: &element.unmodeled_style,
                // The content of a control is expanded with its slots.
                children: match element.control {
                    Some(_) => &[],
                    None => &element.children,
                },
                shadow_root: element.shadow_root.as_deref(),
                drawing: element.drawing.as_deref(),
                location: &element.location,
            },
            scope,
            stack,
        );
        self.carry_native_facts(element, &mut nodes, scope, stack);
        nodes
    }

    fn expand_branch(
        &mut self,
        branch: &sm::Branch,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        self.report.expanded_branches += 1;
        let mut budget = 262_144;
        let value = self.eval_expr(&branch.on, scope, None, &mut budget);
        if !value.known {
            let reason = self.unproven_expr_reason(&branch.on, scope);
            return vec![self.placeholder_for_expr(reason, &branch.on, &branch.location)];
        }
        let arm_index = branch.arms.iter().position(|arm| match &arm.when {
            sm::Match::Otherwise => true,
            sm::Match::Equals(expected) => same_json(&value.value, &json_runtime(expected)),
            sm::Match::Truthy(expected) => truthy(&value.value) == *expected,
        });
        let result = arm_index
            .map(|index| self.expand_nodes(&branch.arms[index].children, scope, stack))
            .unwrap_or_default();
        if let Some(route_outlet) = &scope.route_outlet
            && !route_outlet.consumed.get()
            && branch.arms.iter().enumerate().any(|(index, arm)| {
                Some(index) != arm_index
                    && self.nodes_contain_route_outlet(&arm.children, scope, route_outlet)
            })
        {
            route_outlet.skipped_by_branch.set(true);
        }
        result
    }

    fn expand_list(&mut self, list: &sm::List, scope: &Scope, stack: &[String]) -> Vec<sm::Node> {
        self.report.expanded_lists += 1;
        let mut budget = 262_144;
        let value = self.eval_expr(&list.source, scope, Some(MAX_LIST_ITEMS), &mut budget);
        if !value.known {
            let reason = self.unproven_expr_reason(&list.source, scope);
            return vec![self.placeholder_for_expr(reason, &list.source, &list.location)];
        }
        let Some(items) = array_items(&value.value) else {
            let reason = format!(
                "{} - not expandable as a list: evaluates to a non-array value",
                expr_label(&list.source)
            );
            return vec![self.placeholder_for_expr(reason, &list.source, &list.location)];
        };
        let mut out = Vec::new();
        for item in items.iter().take(MAX_LIST_ITEMS) {
            let mut nested = scope.clone();
            nested.items.insert(list.id.clone(), item.clone());
            out.extend(self.expand_nodes(&list.children, &nested, stack));
        }
        out
    }
}
