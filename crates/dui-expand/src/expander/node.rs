//! Expands any node of the source model.

use super::state::{ElementInput, Expander};
use crate::expr_label::expr_label;
use crate::runtime::element::{as_function_content, as_runtime_element};
use crate::runtime::js_value::{array_items, runtime_string, same_json, truthy};
use crate::runtime::json::{json_runtime, runtime_json};
use crate::runtime::value::{Eval, RuntimeValue, Scope};
use dui_core::source_model as sm;
use std::rc::Rc;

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
            sm::Node::Fragment(fragment) => {
                let mut inner = scope.clone();
                if let Some(provides) = &fragment.provides {
                    if self.static_expansion
                        && let Some((host, _)) = provides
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
                            && properties.values().all(|expr| {
                                let value = self.eval_expr(expr, scope, None, &mut 262_144);
                                value.known
                                    && matches!(
                                        value.value,
                                        RuntimeValue::Undefined | RuntimeValue::Bool(false)
                                    )
                            })
                            && let Some(facts) = self.dom_facts.get_mut(&element.id)
                            && facts.attrs_closed
                        {
                            facts.host = Some(host.to_owned());
                        }
                        return nodes;
                    }
                    if self.static_expansion
                        && let Some((part, rule)) = provides
                            .context
                            .strip_prefix("selection:")
                            .and_then(|name| name.split_once(':'))
                    {
                        return self.expand_selection(part, rule, fragment, scope, stack);
                    }
                    let mut budget = 262_144;
                    let value = self.eval_expr(&provides.value, scope, None, &mut budget);
                    let mut contexts = scope
                        .contexts
                        .as_ref()
                        .map(|values| (**values).clone())
                        .unwrap_or_default();
                    contexts.insert(provides.context.clone(), value);
                    inner.contexts = Some(Rc::new(contexts));
                }
                self.expand_nodes(&fragment.children, &inner, stack)
            }
            sm::Node::Element(element) => {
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
            sm::Node::Branch(branch) => {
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
            sm::Node::List(list) => {
                self.report.expanded_lists += 1;
                let mut budget = 262_144;
                let value = self.eval_expr(&list.source, scope, Some(200), &mut budget);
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
                for item in items.iter().take(200) {
                    let mut nested = scope.clone();
                    nested.items.insert(list.id.clone(), item.clone());
                    out.extend(self.expand_nodes(&list.children, &nested, stack));
                }
                out
            }
            sm::Node::Outlet(outlet) => {
                self.report.expanded_outlets += 1;
                let Some(value) = scope.slots.get(&outlet.slot) else {
                    return Vec::new();
                };
                if let RuntimeValue::NodeContent(content) = value {
                    self.expand_content(content, &scope.contexts)
                } else {
                    Vec::new()
                }
            }
            sm::Node::RenderFunction(_) => {
                vec![self.placeholder_with_subject(
                    "render function value",
                    "render",
                    node.location(),
                )]
            }
            sm::Node::Invoke(invoke) => {
                self.report.expanded_invocations += 1;
                let mut budget = 262_144;
                let callee = self.eval_expr(&invoke.callee, scope, None, &mut budget);
                if callee.known
                    && scope.pure_depth < 24
                    && let RuntimeValue::PureFunction(function) = &callee.value
                {
                    let function = function.clone();
                    let arguments: Vec<_> = invoke
                        .arguments
                        .iter()
                        .map(|argument| self.eval_expr(argument, scope, None, &mut budget))
                        .collect();
                    let mut nested = function.scope.clone();
                    nested.contexts = scope.contexts.clone();
                    nested.viewport = scope.viewport.or(nested.viewport);
                    nested.pure_depth = scope.pure_depth + 1;
                    nested.runtime_location = Some(invoke.location.clone());
                    let arguments: Vec<Option<Eval>> = arguments.into_iter().map(Some).collect();
                    Self::bind_pure_parameters(&mut nested, &function.parameters, &arguments);
                    let result = self.eval_expr(&function.body, &nested, None, &mut budget);
                    if !result.known {
                        return vec![self.placeholder_for_expr(
                            format!(
                                "{} - not expandable: pure function result is unproven",
                                expr_label(&invoke.callee)
                            ),
                            &invoke.callee,
                            &invoke.location,
                        )];
                    }
                    return match &result.value {
                        RuntimeValue::String(_) | RuntimeValue::Number(_) => {
                            let Some(text) = runtime_string(&result.value) else {
                                return Vec::new();
                            };
                            vec![sm::Node::Text(sm::Text {
                                id: format!("{}.0", invoke.id),
                                parts: vec![sm::Expr::Literal { value: text.into() }],
                                location: invoke.location.clone(),
                            })]
                        }
                        RuntimeValue::Null | RuntimeValue::Undefined | RuntimeValue::Bool(_) => {
                            Vec::new()
                        }
                        RuntimeValue::NodeContent(content) => {
                            self.expand_content(content, &scope.contexts)
                        }
                        RuntimeValue::Object(_) if as_runtime_element(&result.value).is_some() => {
                            self.expand_runtime_element(&result.value, &nested, stack)
                        }
                        _ => vec![self.placeholder_for_expr(
                            format!(
                                "{} - not expandable: pure function result is not renderable",
                                expr_label(&invoke.callee)
                            ),
                            &invoke.callee,
                            &invoke.location,
                        )],
                    };
                }
                let callable = if callee.known {
                    match &callee.value {
                        RuntimeValue::FunctionContent(function) => Some((**function).clone()),
                        _ => as_function_content(&callee.value, scope),
                    }
                } else {
                    None
                };
                let Some(callable) = callable else {
                    let reason = if callee.known {
                        format!(
                            "{} - not expandable: evaluates to a non-callable value",
                            expr_label(&invoke.callee)
                        )
                    } else {
                        self.unproven_expr_reason(&invoke.callee, scope)
                    };
                    return vec![self.placeholder_for_expr(
                        reason,
                        &invoke.callee,
                        &invoke.location,
                    )];
                };
                let arguments: Vec<_> = invoke
                    .arguments
                    .iter()
                    .map(|argument| self.eval_expr(argument, scope, None, &mut budget))
                    .collect();
                let mut nested = callable.scope.clone();
                nested.contexts = scope.contexts.clone();
                let arguments: Vec<Option<Eval>> = arguments.into_iter().map(Some).collect();
                Self::bind_pure_parameters(&mut nested, &callable.parameters, &arguments);
                self.expand_nodes(&callable.nodes, &nested, stack)
            }
            sm::Node::CreateElement(create) => {
                let mut budget = 262_144;
                let tag_value = self.eval_expr(&create.tag, scope, None, &mut budget);
                if create.render_delegate {
                    if tag_value.known
                        && let RuntimeValue::NodeContent(content) = &tag_value.value
                    {
                        let (delegated, delegated_attrs_closed) =
                            self.evaluate_element_props(&create.props, &[], scope);
                        let class_unproven = create.props.get("className").is_some_and(|expr| {
                            let mut budget = 262_144;
                            !self.eval_expr(expr, scope, None, &mut budget).known
                        });
                        let content = content.clone();
                        return self
                            .expand_content(&content, &scope.contexts)
                            .into_iter()
                            .map(|node| {
                                self.merge_delegated_node(
                                    node,
                                    &delegated,
                                    &scope.contexts,
                                    class_unproven,
                                    delegated_attrs_closed,
                                )
                            })
                            .collect();
                    }
                    let reason = if tag_value.known {
                        "useRender render value does not evaluate to an element".to_owned()
                    } else {
                        self.unproven_expr_reason(&create.tag, scope)
                    };
                    return vec![self.placeholder_for_expr(reason, &create.tag, &create.location)];
                }
                let tag = if tag_value.known {
                    runtime_string(&tag_value.value)
                } else {
                    None
                };
                let valid = tag.as_deref().is_some_and(|tag| {
                    matches!(
                        tag,
                        "html"
                            | "head"
                            | "body"
                            | "main"
                            | "section"
                            | "article"
                            | "header"
                            | "footer"
                            | "nav"
                            | "aside"
                            | "div"
                            | "span"
                            | "blockquote"
                            | "details"
                            | "summary"
                            | "strong"
                            | "em"
                            | "i"
                            | "time"
                            | "sup"
                            | "sub"
                            | "h1"
                            | "h2"
                            | "h3"
                            | "h4"
                            | "h5"
                            | "h6"
                            | "p"
                            | "code"
                            | "pre"
                            | "a"
                            | "button"
                            | "label"
                            | "input"
                            | "textarea"
                            | "select"
                            | "option"
                            | "progress"
                            | "meter"
                            | "ul"
                            | "ol"
                            | "li"
                            | "dl"
                            | "dt"
                            | "dd"
                            | "small"
                            | "form"
                            | "output"
                            | "dialog"
                            | "table"
                            | "caption"
                            | "thead"
                            | "tbody"
                            | "tfoot"
                            | "tr"
                            | "th"
                            | "td"
                            | "br"
                            | "hr"
                            | "figure"
                            | "figcaption"
                            | "img"
                    )
                });
                let Some(tag) = tag.filter(|_| valid) else {
                    let reason = if tag_value.known {
                        format!(
                            "{} - not expandable: does not evaluate to a supported intrinsic tag",
                            expr_label(&create.tag)
                        )
                    } else {
                        self.unproven_expr_reason(&create.tag, scope)
                    };
                    return vec![self.placeholder_for_expr(reason, &create.tag, &create.location)];
                };
                self.expand_element_like(
                    ElementInput {
                        id: &create.id,
                        tag: &tag,
                        role: None,
                        role_provenance: None,
                        module: None,
                        package: None,
                        prop_sources: &[],
                        props: &create.props,
                        class_evidence: None,
                        style: &[],
                        unresolved_style: &[],
                        unmodeled_style: &[],
                        children: &create.children,
                        shadow_root: None,
                        drawing: None,
                        location: &create.location,
                    },
                    scope,
                    stack,
                )
            }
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
}
