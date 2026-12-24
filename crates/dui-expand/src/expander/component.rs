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

/// The object of a `...rest` parameter: every given prop the component does not name.
fn rest_props(
    component: &sm::Component,
    props: &BTreeMap<String, RuntimeValue>,
    open_props: bool,
) -> RuntimeObject {
    let named = |slot: &&sm::Slot| !slot.name.starts_with("...");
    let ordinary: BTreeSet<&str> = component
        .slots
        .iter()
        .filter(named)
        .map(|slot| slot.name.as_str())
        .collect();
    let fields: BTreeMap<String, RuntimeValue> = props
        .iter()
        .filter(|(key, _)| !ordinary.contains(key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    RuntimeObject {
        excluded_keys: component
            .slots
            .iter()
            .filter(named)
            .filter(|slot| slot.kind == sm::SlotKind::Prop)
            .map(|slot| slot.name.clone())
            .collect(),
        closed: !open_props && !fields.keys().any(|key| key.starts_with("...")),
        fields,
    }
}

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
            embedded_document: None,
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
        let rest_props = Rc::new(rest_props(component, &props.values, context.open_props));
        let mut scope = Scope {
            viewport: context.viewport,
            contexts: context.contexts,
            route_outlet: context.route_outlet,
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
            let initial = self.initial_slot_value(slot, &props.values, &rest_props, &scope);
            if !initial.known || matches!(initial.value, RuntimeValue::Unknown) {
                let detail = props
                    .unproven
                    .get(&slot.name)
                    .cloned()
                    .unwrap_or_else(|| Self::slot_declaration_detail(slot));
                scope.unproven_slots.insert(slot.id.clone(), detail);
            }
            if initial.known {
                scope.slots.insert(slot.id.clone(), initial.value);
            }
        }
        self.apply_first_visits(component, &props.values, &mut scope);
        for slot in &component.slots {
            if let Some(class_value) = props.class_values.get(&slot.name) {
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

    /// A slot's value at the first render: its prop, the selected state, or its initial value.
    fn initial_slot_value(
        &mut self,
        slot: &sm::Slot,
        props: &BTreeMap<String, RuntimeValue>,
        rest_props: &Rc<RuntimeObject>,
        scope: &Scope,
    ) -> Eval {
        if slot.name.starts_with("...") {
            return Eval::known(RuntimeValue::Object(rest_props.clone()));
        }
        if let Some(value) = props.get(&slot.name) {
            return Eval::known(value.clone());
        }
        if let Some(value) = self.values.slots.get(&slot.id) {
            let exact = self.values.exact_slots.get(&slot.id);
            return Eval::known(input_json_runtime(value, exact, false));
        }
        let Some(initial) = &slot.initial else {
            return Eval {
                known: !scope.stack.is_empty()
                    && rest_props.closed
                    && slot.kind == sm::SlotKind::Prop
                    && (slot.optional || class_expr::is_class_prop(&slot.name)),
                value: RuntimeValue::Undefined,
            };
        };
        let mut budget = 262_144;
        let evaluated = self.eval_expr(initial, scope, None, &mut budget);
        if evaluated.known
            && expr_has_viewport_read(initial)
            && let Some(value) = runtime_json(&evaluated.value)
        {
            let size = scope.viewport.map_or(String::new(), |viewport| {
                let height = viewport
                    .height
                    .map_or_else(|| "unproven-height".into(), |height| height.to_string());
                format!(" {}x{height}", viewport.width)
            });
            self.viewport_values.push(sm::MockValue {
                slot: Some(slot.id.clone()),
                expression: None,
                value,
                provenance: format!(
                    "viewport: exact expansion viewport{size} at {}:{}",
                    slot.location.file, slot.location.line
                ),
            });
        }
        evaluated
    }

    /// Additive first-visit overlays are evaluated only after every first-render
    /// slot is in scope. Input states and props remain exact overrides; an unknown
    /// asynchronous edge deliberately leaves the first-render value in place.
    fn apply_first_visits(
        &mut self,
        component: &sm::Component,
        props: &BTreeMap<String, RuntimeValue>,
        scope: &mut Scope,
    ) {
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
                let evaluated = self.eval_expr(first_visit, scope, None, &mut budget);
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
    }

    pub(crate) fn expand_instance(
        &mut self,
        instance: &sm::Instance,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        self.report.expanded_instances += 1;
        let target = self.components.get(instance.component.as_str()).copied();
        let mut props = ComponentProps {
            values: BTreeMap::new(),
            unproven: BTreeMap::new(),
            class_values: BTreeMap::new(),
        };
        let mut open_props = false;
        for source in &instance.prop_sources {
            open_props |= self.spread_into_props(source, instance, target, scope, &mut props);
        }
        for (key, expr) in &instance.props {
            self.set_instance_prop(key, expr, instance, scope, &mut props);
        }
        let Some(target) = target else {
            return vec![self.placeholder_with_subject(
                "Unresolved component",
                "component",
                &instance.location,
            )];
        };
        let accepts_children = target
            .slots
            .iter()
            .any(|slot| slot.name == "children" || slot.name.starts_with("..."));
        if accepts_children && !instance.children.is_empty() {
            props.values.insert(
                "children".to_owned(),
                Self::instance_children(instance, scope, stack),
            );
        }
        self.expand_component(
            &instance.component,
            props,
            stack,
            ComponentExpansionContext {
                contexts: scope.contexts.clone(),
                open_props,
                viewport: scope.viewport,
                route_outlet: scope.route_outlet.clone(),
            },
        )
    }

    /// Add the fields of a spread source. Says whether the source may hold further properties,
    /// which leaves every property before it unknown.
    fn spread_into_props(
        &mut self,
        source: &sm::Expr,
        instance: &sm::Instance,
        target: Option<&sm::Component>,
        scope: &Scope,
        props: &mut ComponentProps,
    ) -> bool {
        let mut budget = 262_144;
        let record = self.eval_expr(source, scope, None, &mut budget);
        if record.known
            && let RuntimeValue::Object(object) = &record.value
        {
            let entries = Self::object_entries(&record.value).unwrap_or_default();
            self.note_ordered_class_source(source, scope, instance, &mut props.class_values);
            Self::note_runtime_class_entries(&entries, instance, &mut props.class_values);
            Self::note_open_object_class_keys(object, &mut props.class_values);
            for (key, field) in entries {
                props.values.insert(key, field);
            }
            return false;
        }
        if let Some(fields) = self.unresolved_spread_fields(source, scope, &mut budget) {
            self.note_ordered_class_source(source, scope, instance, &mut props.class_values);
            for (key, field) in fields {
                let value = if field.known {
                    field.value
                } else {
                    RuntimeValue::Unknown
                };
                props.values.insert(key, value);
            }
            return false;
        }
        for value in props.values.values_mut() {
            *value = RuntimeValue::Unknown;
        }
        for class_value in props.class_values.values_mut() {
            class_value.required.clear();
            class_value.open = true;
        }
        for slot in target.iter().flat_map(|target| &target.slots) {
            if slot.kind == sm::SlotKind::Prop && !slot.name.starts_with("...") {
                props
                    .values
                    .insert(slot.name.clone(), RuntimeValue::Unknown);
            }
        }
        true
    }

    fn set_instance_prop(
        &mut self,
        key: &str,
        expr: &sm::Expr,
        instance: &sm::Instance,
        scope: &Scope,
        props: &mut ComponentProps,
    ) {
        let mut budget = 262_144;
        let value = self.eval_expr(expr, scope, None, &mut budget);
        if !value.known {
            props
                .unproven
                .insert(key.to_owned(), self.unproven_detail(expr, scope, 0));
        }
        if class_expr::is_class_prop(key) {
            let mut class_budget = 1_024;
            let mut class_value = self.eval_class_text(expr, scope, true, &mut class_budget);
            class_value.add_source(sm::CallerClassSource {
                instance: instance.id.clone(),
                prop: key.to_owned(),
                location: instance.location.clone(),
            });
            props.class_values.insert(key.to_owned(), class_value);
        }
        props.values.insert(
            key.to_owned(),
            if value.known {
                value.value
            } else {
                RuntimeValue::Unknown
            },
        );
    }

    /// What `children` is inside the component: a function when that is its only child.
    fn instance_children(instance: &sm::Instance, scope: &Scope, stack: &[String]) -> RuntimeValue {
        if let [sm::Node::RenderFunction(function)] = instance.children.as_slice() {
            return RuntimeValue::FunctionContent(Rc::new(FunctionContent {
                parameters: function.parameters.clone(),
                nodes: function.children.clone(),
                scope: scope.clone(),
            }));
        }
        RuntimeValue::NodeContent(Rc::new(NodeContent {
            nodes: instance.children.clone(),
            scope: scope.clone(),
            declaration_stack: stack.to_vec(),
            route_outlet: None,
        }))
    }
}
