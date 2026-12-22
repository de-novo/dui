//! The state of one expansion and the inputs of its elements.

use crate::dom_facts::DomFacts;
use crate::options::{ExpandOptions, ExpandReport, InputValues, Viewport};
use crate::runtime::value::{Eval, RouteOutlet, RuntimeValue};
use dui_core::source_model as sm;
use serde_json::Value;
use std::collections::BTreeMap;
use std::rc::Rc;

pub(crate) struct ComponentProps {
    pub(crate) values: BTreeMap<String, RuntimeValue>,
    pub(crate) unproven: BTreeMap<String, String>,
    pub(crate) class_values: BTreeMap<String, crate::runtime::value::ClassText>,
}

pub(crate) struct ComponentExpansionContext {
    pub(crate) contexts: Option<Rc<BTreeMap<String, Eval>>>,
    pub(crate) open_props: bool,
    pub(crate) viewport: Option<Viewport>,
    pub(crate) route_outlet: Option<Rc<RouteOutlet>>,
}

pub(crate) struct ElementInput<'a> {
    pub(crate) id: &'a str,
    pub(crate) tag: &'a str,
    pub(crate) role: Option<sm::ElementRole>,
    pub(crate) role_provenance: Option<&'a sm::ElementRoleProvenance>,
    pub(crate) module: Option<String>,
    pub(crate) package: Option<String>,
    pub(crate) prop_sources: &'a [sm::Expr],
    pub(crate) props: &'a BTreeMap<String, sm::Expr>,
    pub(crate) class_evidence: Option<&'a sm::ElementClassEvidence>,
    pub(crate) style: &'a [sm::StyleDeclaration],
    pub(crate) unresolved_style: &'a [sm::UnresolvedStyle],
    pub(crate) unmodeled_style: &'a [sm::UnmodeledStyle],
    pub(crate) children: &'a [sm::Node],
    pub(crate) shadow_root: Option<&'a sm::ShadowRoot>,
    pub(crate) drawing: Option<&'a sm::Drawing>,
    pub(crate) location: &'a sm::Location,
}

pub(crate) struct Expander<'a> {
    pub(crate) static_expansion: bool,
    pub(crate) selection: Option<super::state::Selection>,
    pub(crate) executed_document: bool,
    pub(crate) components: BTreeMap<String, &'a sm::Component>,
    pub(crate) slot_declarations: BTreeMap<String, &'a sm::Slot>,
    pub(crate) edge_ids_by_from: BTreeMap<String, Vec<String>>,
    pub(crate) edge_targets_by_id: BTreeMap<String, &'a sm::Expr>,
    pub(crate) edge_target_values: BTreeMap<String, Vec<Option<Value>>>,
    pub(crate) values: &'a InputValues,
    pub(crate) report: ExpandReport,
    pub(crate) viewport_values: Vec<sm::MockValue>,
    pub(crate) dom_facts: BTreeMap<String, DomFacts>,
    pub(crate) dom_instance_source_ids: BTreeMap<String, String>,
    pub(crate) next_dom_instance: usize,
    pub(crate) runtime_elements: usize,
}

pub(crate) struct TableRuntime {
    pub(crate) count: usize,
    pub(crate) rows: Vec<RuntimeValue>,
    pub(crate) metadata: RuntimeValue,
}

impl<'a> Expander<'a> {
    pub(crate) fn new(model: &'a sm::SourceModel, options: &'a ExpandOptions) -> Self {
        Self {
            components: model
                .components
                .iter()
                .map(|component| (component.id.clone(), component))
                .collect(),
            slot_declarations: model
                .components
                .iter()
                .flat_map(|component| {
                    component
                        .slots
                        .iter()
                        .map(|slot| (slot.id.clone(), slot))
                        .collect::<Vec<_>>()
                })
                .collect(),
            edge_ids_by_from: model.edges.iter().fold(
                BTreeMap::new(),
                |mut grouped: BTreeMap<String, Vec<String>>, edge| {
                    grouped
                        .entry(edge.from.clone())
                        .or_default()
                        .push(edge.id.clone());
                    grouped
                },
            ),
            edge_targets_by_id: model
                .edges
                .iter()
                .filter_map(|edge| match &edge.to {
                    sm::EdgeTarget::Opaque { expr } => Some((edge.id.clone(), expr)),
                    sm::EdgeTarget::Screen { .. } | sm::EdgeTarget::Route { .. } => None,
                })
                .collect(),
            edge_target_values: BTreeMap::new(),
            values: &options.values,
            viewport_values: Vec::new(),
            dom_facts: BTreeMap::new(),
            dom_instance_source_ids: BTreeMap::new(),
            executed_document: model.executed_document.is_some(),
            next_dom_instance: 0,
            static_expansion: !options.settled_execution && model.executed_document.is_none(),
            selection: None,
            runtime_elements: 0,
            report: ExpandReport {
                component: options.component.clone(),
                ..ExpandReport::default()
            },
        }
    }
}

pub(crate) struct Selection {
    pub(crate) rule: String,
    pub(crate) selected: Eval,
    pub(crate) matching: bool,
    pub(crate) matches: usize,
    pub(crate) unknown_item: bool,
    pub(crate) labels: Vec<String>,
    pub(crate) displays: Vec<String>,
}
