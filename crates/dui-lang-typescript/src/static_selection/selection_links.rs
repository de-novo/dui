//! Links manifests and selected rows to the props they are passed to.

use super::{
    super::{
        symbols::Files,
        syntax::{File, children, unwrap_expr},
    },
    json_fetch::direct_json_url,
    manifests::{Manifest, load_url, manifest_expr, record_source_file},
    selections::{Binding, Default, Selection, binding_loc, walk_program},
    static_calls::{StaticValue, eval_static_value, static_json},
    syntax_queries::tree_uses_ident,
};
use crate::syntax::{field, first};
use dui_core::source_model as m;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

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

#[derive(Clone, Copy)]
pub(super) struct SelectionEnv<'a> {
    pub(super) project: &'a Path,
    pub(super) file: &'a File,
    pub(super) files: &'a Files,
    pub(super) html: &'a str,
    pub(super) bindings: &'a BTreeMap<String, Binding<'a>>,
}

type RowJsonBinding = (String, m::Expr, Vec<(String, String)>);

pub(super) fn link_props(
    env: SelectionEnv<'_>,
    model: &mut m::SourceModel,
    binding_name: &str,
    selection: &Selection,
    array: &[Value],
    default_row: Option<Value>,
    manifest: &Manifest,
) -> bool {
    let SelectionEnv { file, bindings, .. } = env;
    let passes = program_jsx_passes(file);
    let mut targets: BTreeSet<String> = BTreeSet::new();
    for (tag, _prop, ident) in &passes {
        if (ident == binding_name || ident == &selection.collection)
            && let Some(id) = component_id(file, tag)
            && model.components.iter().any(|component| component.id == id)
        {
            targets.insert(id);
        }
    }
    let mut linked_components = Vec::new();
    let mut ambiguous = false;
    let mut row_files_to_record = Vec::new();
    for target_id in targets {
        let Some(component) = model
            .components
            .iter_mut()
            .find(|component| component.id == target_id)
        else {
            continue;
        };
        let query_id = format!("{}.search.{}", component.id, selection.query);
        if component.slots.iter().any(|slot| slot.id == query_id) {
            continue;
        }
        if component
            .slots
            .iter()
            .any(|slot| slot.name == format!("search.{}", selection.query))
        {
            continue;
        }
        let location = bindings
            .get(binding_name)
            .map(|binding| binding.file.loc(binding.value))
            .unwrap_or_else(|| component.location.clone());
        let collection_expr = manifest_expr(manifest);
        let selected_expr = selected_expr(
            &query_id,
            &selection.key_field,
            array,
            default_row.clone(),
            &collection_expr,
            manifest.inline,
            matches!(selection.default, Default::IndexZero),
        );
        let mut linked = false;
        let mut props_for: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (tag, prop, ident) in &passes {
            if component_id(file, tag).as_deref() == Some(component.id.as_str()) {
                props_for
                    .entry(prop.clone())
                    .or_default()
                    .insert(ident.clone());
            }
        }
        for (variable, expr) in [
            (binding_name, selected_expr),
            (selection.collection.as_str(), collection_expr),
        ] {
            let mut chosen: Option<String> = None;
            for (prop, idents) in &props_for {
                if idents.len() != 1 || !idents.contains(variable) {
                    if idents.contains(variable) {
                        ambiguous = true;
                    }
                    continue;
                }
                if component
                    .slots
                    .iter()
                    .any(|slot| slot.name == *prop && slot.initial.is_none())
                {
                    chosen = Some(prop.clone());
                    break;
                }
            }
            if let Some(prop) = chosen
                && let Some(slot) = component.slots.iter_mut().find(|slot| slot.name == prop)
                && slot.initial.is_none()
            {
                slot.initial = Some(expr);
                linked = true;
            }
        }
        // A row-dependent JSON read is a finite local input keyed by the same manifest rows.
        // Link it only when the binding is the fetched JSON value itself. A value passed
        // through application code stays unresolved because the extractor does not execute or
        // reproduce application transformations.
        if let Some((json_prop, json_expr, json_files)) = row_json_expr(
            env,
            binding_name,
            &props_for,
            array,
            selection,
            &component.id,
        ) {
            if let Some(slot) = component
                .slots
                .iter_mut()
                .find(|slot| slot.name == json_prop && slot.initial.is_none())
            {
                slot.initial = Some(json_expr);
                linked = true;
            }
            row_files_to_record.extend(json_files);
        }
        if !linked {
            continue;
        }
        let screen_id = component.id.clone();
        let screen_name = component.name.clone();
        let screen_location = component.location.clone();
        component.slots.insert(
            0,
            m::Slot {
                id: query_id,
                name: format!("search.{}", selection.query),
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
        linked_components.push((screen_id, screen_name, screen_location));
    }
    for (path, sha256) in row_files_to_record {
        record_source_file(
            model,
            &file.path,
            &Manifest {
                path,
                bytes: Vec::new(),
                value: Value::Null,
                sha256,
                imported: false,
                inline: false,
            },
        );
    }
    if ambiguous {
        model.diagnostics.push(m::Diagnostic {
            code: "static-manifest-ambiguous".into(),
            message: format!(
                "static manifest {} is not applied because {} is passed to the same prop from unrelated roots",
                manifest.path, binding_name
            ),
            location: Some(binding_loc(file, binding_name, bindings)),
        });
    }
    let linked = !linked_components.is_empty();
    for (screen_id, screen_name, screen_location) in linked_components {
        if !model
            .screens
            .iter()
            .any(|screen| screen.component == screen_id || screen.id == screen_id)
        {
            model.screens.push(m::Screen {
                id: screen_id.clone(),
                name: screen_name,
                route: None,
                route_template: None,
                component: screen_id,
                layout_chain: Vec::new(),
                origin: m::Origin::Syntax,
                location: screen_location.clone(),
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
            location: Some(screen_location),
        });
    }
    linked
}

fn row_json_expr(
    env: SelectionEnv<'_>,
    run_binding: &str,
    props_for: &BTreeMap<String, BTreeSet<String>>,
    rows: &[Value],
    selection: &Selection,
    component_id: &str,
) -> Option<RowJsonBinding> {
    let SelectionEnv {
        project,
        file,
        files,
        html,
        bindings,
    } = env;
    let (json_prop, _, binding) = props_for.iter().find_map(|(prop, idents)| {
        if idents.len() != 1 {
            return None;
        }
        let ident = idents.iter().next()?;
        let binding = bindings.get(ident)?;
        (tree_uses_ident(file, binding.value, run_binding)
            && direct_json_url(files, file, binding.value, run_binding).is_some())
        .then(|| (prop.clone(), ident.clone(), binding))
    })?;
    let run_props = props_for.iter().find_map(|(prop, idents)| {
        (idents.len() == 1 && idents.contains(run_binding)).then_some(prop.clone())
    })?;
    let url_argument = direct_json_url(files, file, binding.value, run_binding)?;
    let mut pairs = Vec::new();
    let mut json_files = Vec::new();
    for row in rows {
        let key = row.get(&selection.key_field).and_then(Value::as_str)?;
        if key.is_empty() || key.contains('/') || key.contains('\\') || key.contains("..") {
            return None;
        }
        let mut environment = BTreeMap::new();
        environment.insert(run_binding.to_owned(), static_json(row));
        let StaticValue::Str(url) =
            eval_static_value(files, file, url_argument, &environment, html, 0)?
        else {
            return None;
        };
        let asset = load_url(project, &url)?;
        let value = if asset.bytes.len() <= 64 * 1024 {
            m::Expr::Literal {
                value: asset.value.clone(),
            }
        } else {
            m::Expr::StaticAsset {
                path: asset.path.clone(),
                sha256: asset.sha256.clone(),
            }
        };
        json_files.push((asset.path.clone(), asset.sha256.clone()));
        pairs.push(m::Expr::Array {
            items: vec![m::Expr::Literal { value: key.into() }, value],
        });
    }
    if pairs.is_empty() {
        return None;
    }
    let run_slot = m::Expr::Slot {
        slot: format!("{component_id}.{run_props}"),
        path: vec![],
    };
    let selected_key = m::Expr::Index {
        object: Box::new(run_slot.clone()),
        key: Box::new(m::Expr::Literal {
            value: selection.key_field.clone().into(),
        }),
    };
    let indexed = m::Expr::Index {
        object: Box::new(m::Expr::Entries {
            source: Box::new(m::Expr::Array { items: pairs }),
        }),
        key: Box::new(selected_key),
    };
    let expr = m::Expr::Conditional {
        condition: Box::new(run_slot),
        consequent: Box::new(indexed),
        alternate: Box::new(m::Expr::Undefined),
    };
    Some((json_prop, expr, json_files))
}

fn describe_default(selection: &Selection) -> String {
    match &selection.default {
        Default::IndexZero => "index 0".into(),
        Default::Key(key) => format!("key {key}"),
    }
}

fn selected_expr(
    query_id: &str,
    key_field: &str,
    rows: &[Value],
    default_row: Option<Value>,
    collection_expr: &m::Expr,
    inline: bool,
    default_is_index_zero: bool,
) -> m::Expr {
    let query = m::Expr::Slot {
        slot: query_id.into(),
        path: vec![],
    };
    let consequent = if inline {
        match default_row {
            Some(row) => m::Expr::Literal { value: row },
            None => m::Expr::Index {
                object: Box::new(m::Expr::Object {
                    properties: BTreeMap::new(),
                }),
                key: Box::new(m::Expr::Literal {
                    value: "missing".into(),
                }),
            },
        }
    } else {
        match default_row {
            Some(_) if default_is_index_zero => m::Expr::Index {
                object: Box::new(collection_expr.clone()),
                key: Box::new(m::Expr::Literal { value: 0.into() }),
            },
            Some(row) => row
                .get(key_field)
                .cloned()
                .map(|key| m::Expr::SelectRows {
                    source: Box::new(collection_expr.clone()),
                    field: key_field.into(),
                    equals: Box::new(m::Expr::Literal { value: key }),
                    first: true,
                })
                .unwrap_or_else(|| m::Expr::Index {
                    object: Box::new(m::Expr::Object {
                        properties: BTreeMap::new(),
                    }),
                    key: Box::new(m::Expr::Literal {
                        value: "missing".into(),
                    }),
                }),
            None => m::Expr::Index {
                object: Box::new(m::Expr::Object {
                    properties: BTreeMap::new(),
                }),
                key: Box::new(m::Expr::Literal {
                    value: "missing".into(),
                }),
            },
        }
    };
    let keys_are_strings = rows.iter().all(|row| {
        row.get(key_field)
            .and_then(Value::as_str)
            .is_some_and(|key| !key.is_empty())
    });
    let source = if inline {
        m::Expr::Literal {
            value: Value::Array(rows.to_vec()),
        }
    } else {
        collection_expr.clone()
    };
    let alternate = if keys_are_strings {
        m::Expr::Index {
            object: Box::new(m::Expr::Entries {
                source: Box::new(m::Expr::Project {
                    source: Box::new(source),
                    parameter: "row".into(),
                    body: Box::new(m::Expr::Array {
                        items: vec![
                            m::Expr::Index {
                                object: Box::new(m::Expr::Binding {
                                    name: "row".into(),
                                    path: vec![],
                                }),
                                key: Box::new(m::Expr::Literal {
                                    value: key_field.into(),
                                }),
                            },
                            m::Expr::Binding {
                                name: "row".into(),
                                path: vec![],
                            },
                        ],
                    }),
                }),
            }),
            key: Box::new(query.clone()),
        }
    } else {
        m::Expr::Index {
            object: Box::new(m::Expr::Object {
                properties: BTreeMap::new(),
            }),
            key: Box::new(query.clone()),
        }
    };
    m::Expr::Conditional {
        condition: Box::new(m::Expr::Binary {
            operator: "===".into(),
            left: Box::new(query),
            right: Box::new(m::Expr::Literal { value: Value::Null }),
        }),
        consequent: Box::new(consequent),
        alternate: Box::new(alternate),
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
