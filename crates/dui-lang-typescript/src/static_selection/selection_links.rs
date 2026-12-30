//! Links manifests and selected rows to the props they are passed to.

use super::{
    super::syntax::{File, children, unwrap_expr},
    manifests::{Manifest, manifest_expr, record_json_file},
    row_values::{PassedProps, SelectedRows, SelectionEnv, row_json, selected_expr},
    selections::{DefaultRow, Selection, binding_loc, walk_program},
};
use crate::syntax::{field, first};
use dui_core::source_model as m;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Link a JSON value passed directly to a component prop. This is the unselected form of
/// the same evidence: the source proved one project file and the component asked for the
/// decoded JSON value. Small values stay literals; large values are digest references.
pub(super) fn link_direct_props(
    model: &mut m::SourceModel,
    file: &File,
    binding_name: &str,
    manifest: &Manifest,
) -> bool {
    let passes = program_jsx_passes(file);
    let mut props_for: BTreeMap<String, BTreeSet<(String, String)>> = BTreeMap::new();
    for (tag, prop, ident) in &passes {
        if ident != binding_name {
            continue;
        }
        let Some(component) = component_id(file, tag) else {
            continue;
        };
        props_for
            .entry(prop.clone())
            .or_default()
            .insert((component, tag.clone()));
    }
    let mut linked = false;
    for (_prop, uses) in props_for {
        if uses.len() != 1 {
            continue;
        }
        let (target_id, _) = uses.into_iter().next().expect("one use");
        let Some(component) = model
            .components
            .iter_mut()
            .find(|component| component.id == target_id)
        else {
            continue;
        };
        let prop = passes
            .iter()
            .find(|(tag, _, ident)| {
                ident == binding_name
                    && component_id(file, tag).as_deref() == Some(component.id.as_str())
            })
            .map(|(_, prop, _)| prop.clone());
        let Some(prop) = prop else {
            continue;
        };
        if let Some(slot) = component
            .slots
            .iter_mut()
            .find(|slot| slot.name == prop && slot.initial.is_none())
        {
            slot.initial = Some(manifest_expr(manifest));
            linked = true;
        }
    }
    linked
}

/// Links one selection to every component it is passed to, and says whether it reached any.
pub(super) fn link_props(
    env: SelectionEnv<'_>,
    model: &mut m::SourceModel,
    selected: SelectedRows<'_>,
) -> bool {
    let SelectedRows {
        binding_name,
        selection,
        manifest,
        ..
    } = selected;
    let passes = program_jsx_passes(env.file);
    let targets: BTreeSet<String> = passes
        .iter()
        .filter(|(_, _, ident)| ident == binding_name || *ident == selection.collection)
        .filter_map(|(tag, ..)| component_id(env.file, tag))
        .collect();
    let mut links = Links::default();
    for target in targets {
        if let Some(component) = model.components.iter_mut().find(|c| c.id == target) {
            links.link_component(env, component, &passes, selected);
        }
    }
    for (path, sha256) in links.row_files {
        record_json_file(model, &path, &sha256);
    }
    if links.ambiguous {
        model.diagnostics.push(m::Diagnostic {
            code: "static-manifest-ambiguous".into(),
            message: format!(
                "static manifest {} is not applied because {} is passed to the same prop from unrelated roots",
                manifest.path, binding_name
            ),
            location: Some(binding_loc(env.file, binding_name, env.bindings)),
        });
    }
    let linked = !links.components.is_empty();
    for component in links.components {
        if !model
            .screens
            .iter()
            .any(|screen| screen.component == component.id || screen.id == component.id)
        {
            model.screens.push(m::Screen {
                id: component.id.clone(),
                name: component.name,
                route: None,
                route_template: None,
                component: component.id,
                layout_chain: Vec::new(),
                ends_at: None,
                shown_state: None,
                departures: Vec::new(),
                origin: m::Origin::Syntax,
                location: component.location.clone(),
            });
        }
        model.diagnostics.push(m::Diagnostic {
            code: "static-manifest".into(),
            message: format!(
                "static manifest {} sha256 {} bytes {} default {}; provided query {:?} is a separate slot and is not a static answer",
                manifest.path,
                manifest.sha256,
                manifest.bytes.len(),
                describe_default(selection),
                selection.query
            ),
            location: Some(component.location),
        });
    }
    linked
}

struct LinkedComponent {
    id: String,
    name: String,
    location: m::Location,
}

/// What one selection reached.
#[derive(Default)]
struct Links {
    components: Vec<LinkedComponent>,
    /// A prop receives the selection from one place and something else from another.
    ambiguous: bool,
    row_files: Vec<(String, String)>,
}

impl Links {
    fn link_component(
        &mut self,
        env: SelectionEnv<'_>,
        component: &mut m::Component,
        passes: &[(String, String, String)],
        selected: SelectedRows<'_>,
    ) {
        let selection = selected.selection;
        let query_id = format!("{}.search.{}", component.id, selection.query);
        let query_name = format!("search.{}", selection.query);
        if component
            .slots
            .iter()
            .any(|slot| slot.id == query_id || slot.name == query_name)
        {
            return;
        }
        let mut props = PassedProps::new();
        for (tag, prop, ident) in passes {
            if component_id(env.file, tag).as_deref() == Some(component.id.as_str()) {
                props.entry(prop.clone()).or_default().insert(ident.clone());
            }
        }
        let row = selected_expr(&query_id, selected);
        let mut linked = self.link_variable(component, &props, selected.binding_name, row);
        let rows = manifest_expr(selected.manifest);
        linked |= self.link_variable(component, &props, &selection.collection, rows);
        if let Some(json) = row_json(env, selected, &props, &component.id) {
            if let Some(slot) = component
                .slots
                .iter_mut()
                .find(|slot| slot.name == json.prop && slot.initial.is_none())
            {
                slot.initial = Some(json.value);
                linked = true;
            }
            self.row_files.extend(json.files);
        }
        if !linked {
            return;
        }
        let location = env
            .bindings
            .get(selected.binding_name)
            .map(|binding| binding.file.loc(binding.value))
            .unwrap_or_else(|| component.location.clone());
        component.slots.insert(
            0,
            m::Slot {
                id: query_id,
                name: query_name,
                kind: m::SlotKind::Query,
                ty: m::TypeRef::String,
                optional: true,
                initial: Some(m::Expr::Literal { value: Value::Null }),
                first_visit: None,
                measurement: None,
                source: Some(selection.query.clone()),
                origin: m::Origin::Syntax,
                location,
            },
        );
        self.components.push(LinkedComponent {
            id: component.id.clone(),
            name: component.name.clone(),
            location: component.location.clone(),
        });
    }

    /// Gives `value` to the first unset prop that only ever receives `variable`.
    fn link_variable(
        &mut self,
        component: &mut m::Component,
        props: &PassedProps,
        variable: &str,
        value: m::Expr,
    ) -> bool {
        for (prop, idents) in props {
            if !idents.contains(variable) {
                continue;
            }
            if idents.len() != 1 {
                self.ambiguous = true;
                continue;
            }
            if let Some(slot) = component
                .slots
                .iter_mut()
                .find(|slot| slot.name == *prop)
                .filter(|slot| slot.initial.is_none())
            {
                slot.initial = Some(value);
                return true;
            }
        }
        false
    }
}

fn describe_default(selection: &Selection) -> String {
    match &selection.default {
        DefaultRow::IndexZero => "index 0".into(),
        DefaultRow::Key(key) => format!("key {key}"),
    }
}

pub(super) fn component_id(file: &File, tag: &str) -> Option<String> {
    if file.functions().iter().any(|(name, _)| *name == tag) {
        return Some(format!("{}#{tag}", file.path));
    }
    None
}

/// Program-level JSX only. Function bodies are separate scopes and are not mixed in.
fn program_jsx_passes(file: &File) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    walk_program(file.tree.root_node(), &mut |node| {
        if !matches!(node.kind(), "jsx_element" | "jsx_self_closing_element") {
            return;
        }
        let open = if node.kind() == "jsx_self_closing_element" {
            node
        } else {
            let Some(open) = children(node)
                .into_iter()
                .find(|child| child.kind() == "jsx_opening_element")
            else {
                return;
            };
            open
        };
        let Some(tag) = file.name(open, "name") else {
            return;
        };
        if !tag.starts_with(char::is_uppercase) {
            return;
        }
        for attribute in children(open) {
            if attribute.kind() != "jsx_attribute" {
                continue;
            }
            // The attribute name is the first child. This grammar has no `name` field.
            let Some(prop) = first(attribute).map(|name| file.text(name)) else {
                continue;
            };
            let Some(value) =
                field(attribute, "value").or_else(|| children(attribute).get(1).copied())
            else {
                continue;
            };
            let value = unwrap_expr(value);
            if value.kind() == "identifier" {
                out.push((tag.to_owned(), prop.to_owned(), file.text(value).to_owned()));
            }
        }
    });
    out
}
