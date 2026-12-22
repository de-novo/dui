//! Owns drawing table templates with the rows their column definitions declare.

use super::{
    constants::constant_env,
    diagnostics::push_unique_diagnostics,
    render,
    slots::props_object_name,
    style,
    symbols::{
        Files, binding_names, find_value_declarator, literal, object_property_nodes,
        static_value_node,
    },
    syntax::{File, children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use serde_json::Value;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

#[derive(Clone, Copy)]
pub(crate) struct TableStyleInputs<'a> {
    pub(crate) modules: &'a style::modules::Modules,
    pub(crate) stylesheet_needs_build: bool,
    pub(crate) built: Option<&'a style::built::Sheet<'a>>,
    pub(crate) sources: &'a [style::built::Sheet<'a>],
}

fn lower_table_template(
    files: &Files,
    file: &File,
    function: Ast<'_>,
    id: String,
    signatures: &BTreeMap<String, Vec<m::Slot>>,
    styles: TableStyleInputs<'_>,
    model: &mut m::SourceModel,
) -> Option<Value> {
    let parameter = field(function, "parameter").or_else(|| field(function, "parameters"));
    let mut cx = render::Context {
        catalog_preview: None,
        message_catalog: None,
        file,
        component: Some(function),
        files,
        slots: &[],
        props_object: None,
        class_render: false,
        stylesheet_needs_build: styles.stylesheet_needs_build,
        built: styles.built,
        sources: styles.sources,
        modules: styles.modules.bindings(file, function),
        signatures,
        items: vec![],
        item_types: BTreeMap::new(),
        table_template: true,
        bindings: vec![binding_names(file, parameter)],
        constants: BTreeMap::new(),
        jsx_const_uses: Vec::new(),
        model,
        pending_diagnostics: std::cell::RefCell::new(Vec::new()),
        registry: None,
        use_render_rule: None,
    };
    let rendered = serde_json::to_value(cx.render_function(function, id)).ok();
    let pending = cx.pending_diagnostics.into_inner();
    push_unique_diagnostics(&mut model.diagnostics, pending);
    rendered
}

fn table_diagnostic(model: &mut m::SourceModel, code: &str, message: &str, location: m::Location) {
    let diagnostic = m::Diagnostic {
        code: code.into(),
        message: message.into(),
        location: Some(location),
    };
    if !model.diagnostics.contains(&diagnostic) {
        model.diagnostics.push(diagnostic);
    }
}

pub(crate) fn materialize_tanstack_tables(
    files: &Files,
    model: &mut m::SourceModel,
    signatures: &BTreeMap<String, Vec<m::Slot>>,
    binding_signatures: &BTreeMap<String, Vec<m::Slot>>,
    styles: TableStyleInputs<'_>,
) {
    let TableStyleInputs {
        modules,
        stylesheet_needs_build,
        built,
        sources,
    } = styles;
    for component_index in 0..model.components.len() {
        let component = model.components[component_index].clone();
        for slot_index in 0..component.slots.len() {
            let slot = component.slots[slot_index].clone();
            if !matches!(slot.kind, m::SlotKind::Local | m::SlotKind::External)
                || !slot.source.as_deref().is_some_and(|source| {
                    source.contains("useTable") || source.contains("useReactTable")
                })
            {
                continue;
            }
            let Some(file) = files.get(&slot.location.file) else {
                continue;
            };
            let Some(declarator) = find_value_declarator(file, file.tree.root_node(), &slot.name)
            else {
                table_diagnostic(
                    model,
                    "unsupported-table-factory",
                    "table factory binding could not be reread; table data remains unknown",
                    slot.location.clone(),
                );
                continue;
            };
            let Some(call) = field(declarator, "value").map(unwrap_expr) else {
                table_diagnostic(
                    model,
                    "unsupported-table-factory",
                    "table factory binding has no readable call; table data remains unknown",
                    slot.location.clone(),
                );
                continue;
            };
            if call.kind() != "call_expression" {
                table_diagnostic(
                    model,
                    "unsupported-table-factory",
                    "table factory binding is not a call; table data remains unknown",
                    slot.location.clone(),
                );
                continue;
            }
            let Some(options) = field(call, "arguments").and_then(first).map(unwrap_expr) else {
                table_diagnostic(
                    model,
                    "missing-table-input",
                    "table factory call is missing its options object; table data remains unknown",
                    slot.location.clone(),
                );
                continue;
            };
            if options.kind() != "object" {
                table_diagnostic(
                    model,
                    "missing-table-input",
                    "table factory options are not a static object; table data remains unknown",
                    slot.location.clone(),
                );
                continue;
            }
            let properties = object_property_nodes(file, options)
                .into_iter()
                .collect::<BTreeMap<_, _>>();
            let Some(data_node) = properties.get("data").copied() else {
                table_diagnostic(
                    model,
                    "missing-table-input",
                    "table factory options are missing data; rows stay unknown",
                    slot.location.clone(),
                );
                continue;
            };
            let Some(columns_node) = properties.get("columns").copied() else {
                table_diagnostic(
                    model,
                    "missing-table-input",
                    "table factory options are missing columns; headers and cells stay unknown",
                    slot.location.clone(),
                );
                continue;
            };
            let component_function = file
                .functions()
                .into_iter()
                .find(|(name, _)| *name == component.name)
                .map(|(_, function)| function);
            let Some(component_function) = component_function else {
                continue;
            };
            let local_slots = binding_signatures
                .get(&component.id)
                .unwrap_or(&component.slots);
            let owner = render::Context {
                catalog_preview: None,
                message_catalog: None,
                file,
                component: Some(component_function),
                files,
                slots: local_slots,
                props_object: props_object_name(file, component_function),
                class_render: component_function.kind() == "method_definition",
                stylesheet_needs_build,
                built,
                sources,
                modules: modules.bindings(file, component_function),
                signatures,
                items: vec![],
                item_types: BTreeMap::new(),
                table_template: false,
                bindings: vec![],
                constants: constant_env(file, component_function, local_slots),
                jsx_const_uses: Vec::new(),
                model,
                pending_diagnostics: std::cell::RefCell::new(Vec::new()),
                registry: None,
                use_render_rule: None,
            };
            let data = owner.expr(data_node);
            let unknown_data = matches!(data, m::Expr::Opaque { .. });
            let mut state = BTreeMap::new();
            for key in [
                "sorting",
                "columnFilters",
                "columnVisibility",
                "rowSelection",
                "pagination",
            ] {
                if let Some(node) = properties
                    .get("state")
                    .and_then(|v| {
                        object_property_nodes(file, *v)
                            .into_iter()
                            .find(|(name, _)| name == key)
                    })
                    .map(|(_, node)| node)
                    .or_else(|| {
                        properties
                            .get("initialState")
                            .and_then(|v| {
                                object_property_nodes(file, *v)
                                    .into_iter()
                                    .find(|(name, _)| name == key)
                            })
                            .map(|(_, node)| node)
                    })
                {
                    state.insert(key.into(), owner.expr(node));
                }
            }
            let row_id_path = properties.get("getRowId").and_then(|node| {
                let text = file.text(*node);
                let body = text
                    .rsplit("=>")
                    .next()?
                    .trim()
                    .trim_start_matches("row.")
                    .trim();
                (!body.is_empty()
                    && body
                        .chars()
                        .all(|c| c.is_alphanumeric() || c == '_' || c == '.'))
                .then(|| body.split('.').map(str::to_owned).collect::<Vec<_>>())
            });
            // A projected column array stays bound to its input slot rather than
            // being replaced with synthetic static columns.
            if columns_node.kind() == "identifier"
                && let Some(columns) = component
                    .slots
                    .iter()
                    .find(|s| s.name == file.text(columns_node))
                && matches!(columns.initial, Some(m::Expr::Project { .. }))
            {
                let table = BTreeMap::from([
                    ("$duiTable".into(), m::Expr::Literal { value: 1.into() }),
                    ("data".into(), data),
                    ("columns".into(), owner.expr(columns_node)),
                    ("state".into(), m::Expr::Object { properties: state }),
                ]);
                model.components[component_index].slots[slot_index].initial =
                    Some(m::Expr::Object { properties: table });
                continue;
            }
            let Some((columns_file, columns_array)) =
                static_value_node(files, file, columns_node, 0)
            else {
                table_diagnostic(
                    model,
                    "unknown-table-columns",
                    "table columns are not statically readable; headers and cells stay unknown",
                    slot.location.clone(),
                );
                continue;
            };
            if unwrap_expr(columns_array).kind() != "array" {
                table_diagnostic(
                    model,
                    "unknown-table-columns",
                    "table columns are not an array; headers and cells stay unknown",
                    slot.location.clone(),
                );
                continue;
            }
            let mut columns = Vec::new();
            for (column_index, column_node) in
                children(unwrap_expr(columns_array)).into_iter().enumerate()
            {
                if unwrap_expr(column_node).kind() != "object" {
                    continue;
                }
                let column_properties =
                    object_property_nodes(columns_file, unwrap_expr(column_node))
                        .into_iter()
                        .collect::<BTreeMap<_, _>>();
                let literal_string = |node: Option<&Ast<'_>>| {
                    node.and_then(|node| literal(columns_file, unwrap_expr(*node)))
                        .and_then(|value| value.as_str().map(str::to_owned))
                };
                let accessor_key = literal_string(column_properties.get("accessorKey"));
                let id = literal_string(column_properties.get("id"))
                    .or_else(|| accessor_key.clone())
                    .unwrap_or_else(|| column_index.to_string());
                let mut column = serde_json::Map::new();
                column.insert("id".into(), id.clone().into());
                if let Some(accessor) = accessor_key.clone() {
                    column.insert("accessorKey".into(), accessor.into());
                }
                if let Some(node) = column_properties.get("enableSorting")
                    && let Some(value) = literal(columns_file, *node)
                {
                    column.insert("enableSorting".into(), value);
                }
                for (property, target) in [("header", "headerNode"), ("cell", "cellNode")] {
                    let Some(node) = column_properties.get(property).copied() else {
                        continue;
                    };
                    let node = unwrap_expr(node);
                    if let Some(value) = literal(columns_file, node)
                        .and_then(|value| value.as_str().map(str::to_owned))
                    {
                        column.insert(property.into(), value.clone().into());
                        let location = columns_file.loc(node);
                        let template = m::Node::RenderFunction(m::RenderFunction {
                            id: format!("{}.{}.{}", slot.id, id, property),
                            parameters: vec![],
                            children: vec![m::Node::Text(m::Text {
                                id: format!("{}.{}.{}.0", slot.id, id, property),
                                parts: vec![m::Expr::Literal {
                                    value: value.into(),
                                }],
                                location: location.clone(),
                            })],
                            location,
                        });
                        if let Ok(template) = serde_json::to_value(template) {
                            column.insert(target.into(), template);
                        }
                    } else if matches!(node.kind(), "arrow_function" | "function_expression")
                        && let Some(template) = lower_table_template(
                            files,
                            columns_file,
                            node,
                            format!("{}.{}.{}", slot.id, id, property),
                            signatures,
                            styles,
                            owner.model,
                        )
                    {
                        column.insert(target.into(), template);
                    }
                }
                if !column.contains_key("cellNode")
                    && let Some(accessor) = accessor_key
                {
                    let location = columns_file.loc(unwrap_expr(column_node));
                    let mut row_path = vec!["original".into()];
                    row_path.extend(accessor.split('.').map(str::to_owned));
                    let template = m::Node::RenderFunction(m::RenderFunction {
                        id: format!("{}.{}.cell", slot.id, id),
                        parameters: vec![m::BindingPattern::Object {
                            properties: BTreeMap::from([("row".into(), "row".into())]),
                            rest: None,
                            defaults: BTreeMap::new(),
                            unsupported_defaults: Default::default(),
                        }],
                        children: vec![m::Node::Text(m::Text {
                            id: format!("{}.{}.cell.0", slot.id, id),
                            parts: vec![m::Expr::Binding {
                                name: "row".into(),
                                path: row_path,
                            }],
                            location: location.clone(),
                        })],
                        location,
                    });
                    if let Ok(template) = serde_json::to_value(template) {
                        column.insert("cellNode".into(), template);
                    }
                }
                columns.push(Value::Object(column));
            }
            if columns.is_empty() {
                table_diagnostic(
                    model,
                    "missing-table-columns",
                    "table columns are empty; headers and cells stay unknown",
                    slot.location.clone(),
                );
                continue;
            }
            let mut table = BTreeMap::new();
            table.insert("$duiTable".into(), m::Expr::Literal { value: 1.into() });
            table.insert("data".into(), data);
            table.insert(
                "columns".into(),
                m::Expr::Literal {
                    value: columns.into(),
                },
            );
            table.insert("state".into(), m::Expr::Object { properties: state });
            if let Some(path) = row_id_path {
                table.insert("rowIdPath".into(), m::Expr::Literal { value: path.into() });
            }
            if unknown_data {
                table_diagnostic(
                    model,
                    "unknown-table-data",
                    "table rows use an opaque data expression; rows stay unknown unless explicit source input supplies them",
                    slot.location.clone(),
                );
            }
            model.components[component_index].slots[slot_index].initial =
                Some(m::Expr::Object { properties: table });
        }
    }
}
