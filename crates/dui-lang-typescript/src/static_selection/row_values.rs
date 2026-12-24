//! Builds the values that a selected row and the JSON fetched for it can have.

use super::{
    super::{symbols::Files, syntax::File},
    json_fetch::direct_json_url,
    manifests::{Manifest, fetched_expr, load_url, manifest_expr},
    selections::{Binding, DefaultRow, Selection},
    static_calls::{StaticValue, eval_static_value, static_json},
    syntax_queries::tree_uses_ident,
};
use dui_core::source_model as m;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Clone, Copy)]
pub(super) struct SelectionEnv<'a> {
    pub(super) project: &'a Path,
    pub(super) file: &'a File,
    pub(super) files: &'a Files,
    pub(super) html: &'a str,
    pub(super) bindings: &'a BTreeMap<String, Binding<'a>>,
}

/// One selection in the source with the rows it chooses from.
#[derive(Clone, Copy)]
pub(super) struct SelectedRows<'a> {
    pub(super) binding_name: &'a str,
    pub(super) selection: &'a Selection,
    pub(super) rows: &'a [Value],
    pub(super) default_row: Option<&'a Value>,
    pub(super) manifest: &'a Manifest,
}

/// The names each prop of one component is given, by prop.
pub(super) type PassedProps = BTreeMap<String, BTreeSet<String>>;

/// A prop that receives the JSON fetched for the selected row.
pub(super) struct RowJson {
    pub(super) prop: String,
    pub(super) value: m::Expr,
    /// Path and digest of the file read for each row.
    pub(super) files: Vec<(String, String)>,
}

fn literal(value: impl Into<Value>) -> m::Expr {
    m::Expr::Literal {
        value: value.into(),
    }
}

fn index(object: m::Expr, key: m::Expr) -> m::Expr {
    m::Expr::Index {
        object: Box::new(object),
        key: Box::new(key),
    }
}

fn in_no_row(key: m::Expr) -> m::Expr {
    let empty = m::Expr::Object {
        properties: BTreeMap::new(),
    };
    index(empty, key)
}

fn slot_read(slot: String) -> m::Expr {
    m::Expr::Slot { slot, path: vec![] }
}

/// The default row while the query slot is null, otherwise the row with that key.
pub(super) fn selected_expr(query_id: &str, selected: SelectedRows<'_>) -> m::Expr {
    let query = slot_read(query_id.into());
    m::Expr::Conditional {
        condition: Box::new(m::Expr::Binary {
            operator: "===".into(),
            left: Box::new(query.clone()),
            right: Box::new(literal(Value::Null)),
        }),
        consequent: Box::new(default_row_expr(selected)),
        alternate: Box::new(row_by_key(selected, query)),
    }
}

fn default_row_expr(selected: SelectedRows<'_>) -> m::Expr {
    let missing = || in_no_row(literal("missing"));
    let Some(row) = selected.default_row else {
        return missing();
    };
    if selected.manifest.inline {
        return literal(row.clone());
    }
    let collection = manifest_expr(selected.manifest);
    if matches!(selected.selection.default, DefaultRow::IndexZero) {
        return index(collection, literal(0));
    }
    let key_field = &selected.selection.key_field;
    row.get(key_field)
        .map_or_else(missing, |key| m::Expr::SelectRows {
            source: Box::new(collection),
            field: key_field.clone(),
            equals: Box::new(literal(key.clone())),
            first: true,
        })
}

fn row_by_key(selected: SelectedRows<'_>, key: m::Expr) -> m::Expr {
    let key_field = selected.selection.key_field.as_str();
    let keys_are_strings = selected.rows.iter().all(|row| {
        row.get(key_field)
            .and_then(Value::as_str)
            .is_some_and(|key| !key.is_empty())
    });
    if !keys_are_strings {
        return in_no_row(key);
    }
    let row = || m::Expr::Binding {
        name: "row".into(),
        path: vec![],
    };
    let rows_by_key = m::Expr::Entries {
        source: Box::new(m::Expr::Project {
            source: Box::new(manifest_expr(selected.manifest)),
            parameter: "row".into(),
            body: Box::new(m::Expr::Array {
                items: vec![index(row(), literal(key_field)), row()],
            }),
        }),
    };
    index(rows_by_key, key)
}

/// A row-dependent JSON read is a finite local input keyed by the same manifest rows.
/// It is linked only when the binding is the fetched JSON value itself. A value passed
/// through application code stays unresolved because the extractor does not execute or
/// reproduce application transformations.
pub(super) fn row_json(
    env: SelectionEnv<'_>,
    selected: SelectedRows<'_>,
    props: &PassedProps,
    component_id: &str,
) -> Option<RowJson> {
    let run_binding = selected.binding_name;
    let key_field = &selected.selection.key_field;
    let (prop, url_argument) = props.iter().find_map(|(prop, idents)| {
        let binding = env.bindings.get(sole(idents)?)?;
        if !tree_uses_ident(env.file, binding.value, run_binding) {
            return None;
        }
        let url = direct_json_url(env.files, env.file, binding.value, run_binding)?;
        Some((prop.clone(), url))
    })?;
    let run_prop = props
        .iter()
        .find_map(|(prop, idents)| (sole(idents)? == run_binding).then_some(prop))?;
    let mut pairs = Vec::new();
    let mut files = Vec::new();
    for row in selected.rows {
        let key = row.get(key_field).and_then(Value::as_str)?;
        if key.is_empty() || key.contains('/') || key.contains('\\') || key.contains("..") {
            return None;
        }
        let environment = BTreeMap::from([(run_binding.to_owned(), static_json(row))]);
        let StaticValue::Str(url) =
            eval_static_value(env.files, env.file, url_argument, &environment, env.html, 0)?
        else {
            return None;
        };
        let asset = load_url(env.project, &url)?;
        pairs.push(m::Expr::Array {
            items: vec![literal(key), fetched_expr(&asset)],
        });
        files.push((asset.path, asset.sha256));
    }
    if pairs.is_empty() {
        return None;
    }
    let run = slot_read(format!("{component_id}.{run_prop}"));
    let json_by_key = m::Expr::Entries {
        source: Box::new(m::Expr::Array { items: pairs }),
    };
    let selected_key = index(run.clone(), literal(key_field.clone()));
    Some(RowJson {
        prop,
        value: m::Expr::Conditional {
            condition: Box::new(run),
            consequent: Box::new(index(json_by_key, selected_key)),
            alternate: Box::new(m::Expr::Undefined),
        },
        files,
    })
}

fn sole(idents: &BTreeSet<String>) -> Option<&String> {
    idents.first().filter(|_| idents.len() == 1)
}
