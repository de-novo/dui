//! Component instances inlined with their props bound.

use super::state::{ComponentExpansionContext, ComponentProps, Expander};
use crate::class_expr;
use crate::runtime::json::{input_json_runtime, runtime_json};
use crate::runtime::value::{
    Eval, FunctionContent, NodeContent, RuntimeObject, RuntimeValue, Scope,
};
use crate::viewport_reads::expr_has_viewport_read;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

impl<'a> Expander<'a> {
    pub(crate) fn expand_content(
        &mut self,
        content: &NodeContent,
        contexts: &Option<Rc<BTreeMap<String, Eval>>>,
    ) -> Vec<sm::Node> {
        if let Some(route_outlet) = &content.route_outlet {
            route_outlet.consumed.set(true);
            return self.expand_layout_chain(
                &route_outlet.chain,
                contexts.clone(),
                route_outlet.viewport,
                &route_outlet.target_location,
            );
        }
        let mut scope = content.scope.clone();
        scope.contexts = contexts.clone();
        self.expand_nodes(&content.nodes, &scope, &content.declaration_stack)
    }

    pub(crate) fn single_child(
        &mut self,
        mut children: Vec<sm::Node>,
        location: &sm::Location,
    ) -> sm::Node {
        if children.len() == 1 {
            return children.remove(0);
        }
        if children.is_empty() {
            return self.placeholder_with_subject("empty expansion", "empty", location);
        }
        sm::Node::Element(sm::Element {
            prop_sources: vec![],
            id: "dui-expand-group".to_owned(),
            tag: "div".to_owned(),
            role: Some(sm::ElementRole::Container),
            role_provenance: None,
            module: None,
            package: None,
            props: BTreeMap::new(),
            class_evidence: None,
            style: Vec::new(),
            unresolved_style: Vec::new(),
            unmodeled_style: Vec::new(),
            generated_text: None,
            generated_boxes: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            drawing: None,
            control: None,
            symbol: None,
            particles: None,
            children,
            shadow_root: None,
            location: location.clone(),
        })
    }

    pub(crate) fn expand_component(
        &mut self,
        id: &str,
        props: ComponentProps,
        stack: &[String],
        context: ComponentExpansionContext,
    ) -> Vec<sm::Node> {
        let ComponentExpansionContext {
            contexts,
            open_props,
            viewport,
            route_outlet,
        } = context;
        let ComponentProps {
            values: props,
            unproven: prop_unproven,
            class_values,
        } = props;
        let Some(component) = self.components.get(id).copied() else {
            return vec![sm::Node::Placeholder(sm::Placeholder {
                id: "dui-expand-missing-component".to_owned(),
                reason: "Unresolved component".to_owned(),
                subject: Some("component".to_owned()),
                location: sm::Location {
                    file: String::new(),
                    line: 0,
                    column: 0,
                    start: 0,
                    end: 0,
                },
            })];
        };
        if stack.iter().any(|entry| entry == id) || stack.len() >= 64 {
            return vec![self.placeholder_with_subject(
                "Unresolved component",
                "component",
                &component.location,
            )];
        }
        let ordinary: BTreeSet<_> = component
            .slots
            .iter()
            .filter(|slot| !slot.name.starts_with("..."))
            .map(|slot| slot.name.clone())
            .collect();
        let rest: BTreeMap<String, RuntimeValue> = props
            .iter()
            .filter(|(key, _)| !ordinary.contains(*key))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        let closed = !open_props && !rest.keys().any(|key| key.starts_with("..."));
        let excluded_keys = component
            .slots
            .iter()
            .filter(|slot| slot.kind == sm::SlotKind::Prop && !slot.name.starts_with("..."))
            .map(|slot| slot.name.clone())
            .collect();
        let rest_props = RuntimeValue::Object(Rc::new(RuntimeObject {
            excluded_keys,
            fields: rest,
            closed,
        }));
        let mut scope = Scope {
            viewport,
            contexts,
            route_outlet,
            slots: BTreeMap::new(),
            unproven_slots: BTreeMap::new(),
            items: BTreeMap::new(),
            bindings: BTreeMap::new(),
            class_slots: BTreeMap::new(),
            expressions: Rc::new(self.values.expressions.clone()),
            stack: stack.to_vec(),
            pure_depth: 0,
            pure_parameters: BTreeSet::new(),
            runtime_location: None,
        };
        for slot in &component.slots {
            let initial = if slot.name.starts_with("...") {
                Eval::known(rest_props.clone())
            } else if let Some(value) = props.get(&slot.name) {
                Eval::known(value.clone())
            } else if let Some(value) = self.values.slots.get(&slot.id) {
                Eval::known(input_json_runtime(
                    value,
                    self.values.exact_slots.get(&slot.id),
                    false,
                ))
            } else if let Some(initial) = &slot.initial {
                let mut budget = 262_144;
                let evaluated = self.eval_expr(initial, &scope, None, &mut budget);
                if evaluated.known
                    && expr_has_viewport_read(initial)
                    && let Some(value) = runtime_json(&evaluated.value)
                {
                    let size = scope.viewport.map(|viewport| {
                        format!(
                            "{}x{}",
                            viewport.width,
                            viewport
                                .height
                                .map(|height| height.to_string())
                                .unwrap_or_else(|| "unproven-height".into())
                        )
                    });
                    self.viewport_values.push(sm::MockValue {
                        slot: Some(slot.id.clone()),
                        expression: None,
                        value,
                        provenance: format!(
                            "viewport: exact expansion viewport{} at {}:{}",
                            size.map(|size| format!(" {size}")).unwrap_or_default(),
                            slot.location.file,
                            slot.location.line
                        ),
                    });
                }
                evaluated
            } else {
                Eval {
                    known: !stack.is_empty()
                        && closed
                        && slot.kind == sm::SlotKind::Prop
                        && (slot.optional || class_expr::is_class_prop(&slot.name)),
                    value: RuntimeValue::Undefined,
                }
            };
            let unproven = !initial.known || matches!(initial.value, RuntimeValue::Unknown);
            if initial.known {
                scope.slots.insert(slot.id.clone(), initial.value);
            }
            if unproven {
                let detail = prop_unproven
                    .get(&slot.name)
                    .cloned()
                    .unwrap_or_else(|| Self::slot_declaration_detail(slot));
                scope.unproven_slots.insert(slot.id.clone(), detail);
            }
        }
        // Additive first-visit overlays are evaluated only after every first-render
        // slot is in scope. Input states and props remain exact overrides; an unknown
        // asynchronous edge deliberately leaves the first-render value in place.
        for _ in 0..4 {
            let mut changed = false;
            for slot in &component.slots {
                if props.contains_key(&slot.name) || self.values.slots.contains_key(&slot.id) {
                    continue;
                }
                let Some(first_visit) = &slot.first_visit else {
                    continue;
                };
                let mut budget = 65_536;
                let evaluated = self.eval_expr(first_visit, &scope, None, &mut budget);
                if !evaluated.known || matches!(evaluated.value, RuntimeValue::Unknown) {
                    continue;
                }
                let before = scope.slots.get(&slot.id).and_then(runtime_json);
                let after = runtime_json(&evaluated.value);
                if before != after {
                    scope.slots.insert(slot.id.clone(), evaluated.value);
                    scope.unproven_slots.remove(&slot.id);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        for slot in &component.slots {
            if let Some(class_value) = class_values.get(&slot.name) {
                scope
                    .class_slots
                    .insert(slot.id.clone(), class_value.clone());
            } else if class_expr::is_class_prop(&slot.name)
                && let Some(RuntimeValue::String(text)) = scope.slots.get(&slot.id)
            {
                scope.class_slots.insert(
                    slot.id.clone(),
                    crate::runtime::value::ClassText::literal(text),
                );
            }
        }
        let mut nested_stack = stack.to_vec();
        nested_stack.push(id.to_owned());
        scope.stack = nested_stack.clone();
        self.expand_nodes(std::slice::from_ref(&component.root), &scope, &nested_stack)
    }

    pub(crate) fn expand_instance(
        &mut self,
        instance: &sm::Instance,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        self.report.expanded_instances += 1;
        let target = self.components.get(instance.component.as_str()).copied();
        let mut props: BTreeMap<String, RuntimeValue> = BTreeMap::new();
        let mut prop_unproven: BTreeMap<String, String> = BTreeMap::new();
        let mut class_values: BTreeMap<String, crate::runtime::value::ClassText> = BTreeMap::new();
        let mut open_props = false;
        for source in &instance.prop_sources {
            let mut budget = 262_144;
            let record = self.eval_expr(source, scope, None, &mut budget);
            if record.known
                && let RuntimeValue::Object(object) = &record.value
            {
                let entries = Self::object_entries(&record.value).unwrap_or_default();
                self.note_ordered_class_source(source, scope, instance, &mut class_values);
                Self::note_runtime_class_entries(&entries, instance, &mut class_values);
                Self::note_open_object_class_keys(object, &mut class_values);
                for (key, field) in entries {
                    props.insert(key, field);
                }
                continue;
            }
            if let Some(fields) = self.unresolved_spread_fields(source, scope, &mut budget) {
                self.note_ordered_class_source(source, scope, instance, &mut class_values);
                for (key, field) in fields {
                    props.insert(
                        key,
                        if field.known {
                            field.value
                        } else {
                            RuntimeValue::Unknown
                        },
                    );
                }
            } else {
                open_props = true;
                for key in props.keys().cloned().collect::<Vec<_>>() {
                    props.insert(key, RuntimeValue::Unknown);
                }
                for class_value in class_values.values_mut() {
                    class_value.required.clear();
                    class_value.open = true;
                }
                if let Some(target) = target {
                    for slot in &target.slots {
                        if slot.kind == sm::SlotKind::Prop && !slot.name.starts_with("...") {
                            props.insert(slot.name.clone(), RuntimeValue::Unknown);
                        }
                    }
                }
            }
        }
        for (key, expr) in &instance.props {
            let mut budget = 262_144;
            let value = self.eval_expr(expr, scope, None, &mut budget);
            if !value.known {
                prop_unproven.insert(key.clone(), self.unproven_detail(expr, scope, 0));
            }
            if class_expr::is_class_prop(key) {
                let mut class_budget = 1_024;
                let mut class_value = self.eval_class_text(expr, scope, true, &mut class_budget);
                class_value.add_source(sm::CallerClassSource {
                    instance: instance.id.clone(),
                    prop: key.clone(),
                    location: instance.location.clone(),
                });
                class_values.insert(key.clone(), class_value);
            }
            props.insert(
                key.clone(),
                if value.known {
                    value.value
                } else {
                    RuntimeValue::Unknown
                },
            );
        }
        if let Some(target) = target
            && !instance.children.is_empty()
        {
            let function_child = if instance.children.len() == 1 {
                match &instance.children[0] {
                    sm::Node::RenderFunction(function) => Some(function),
                    _ => None,
                }
            } else {
                None
            };
            let content = if let Some(function) = function_child {
                RuntimeValue::FunctionContent(Rc::new(FunctionContent {
                    parameters: function.parameters.clone(),
                    nodes: function.children.clone(),
                    scope: scope.clone(),
                }))
            } else {
                RuntimeValue::NodeContent(Rc::new(NodeContent {
                    nodes: instance.children.clone(),
                    scope: scope.clone(),
                    declaration_stack: stack.to_vec(),
                    route_outlet: None,
                }))
            };
            let accepts_children = target
                .slots
                .iter()
                .any(|slot| slot.name == "children" || slot.name.starts_with("..."));
            if accepts_children {
                props.insert("children".to_owned(), content);
            }
        }
        if target.is_none() {
            return vec![self.placeholder_with_subject(
                "Unresolved component",
                "component",
                &instance.location,
            )];
        }
        self.expand_component(
            &instance.component,
            ComponentProps {
                values: props,
                unproven: prop_unproven,
                class_values,
            },
            stack,
            ComponentExpansionContext {
                contexts: scope.contexts.clone(),
                open_props,
                viewport: scope.viewport,
                route_outlet: scope.route_outlet.clone(),
            },
        )
    }
}
