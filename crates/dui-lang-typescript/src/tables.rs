//! Owns drawing table templates with the rows their column definitions declare.

use super::{
    diagnostics::push_unique_diagnostics,
    render,
    render_scope::RenderScope,
    symbols::{
        binding_names, find_value_declarator, literal, object_property_nodes, static_value_node,
    },
    syntax::{File, children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use serde_json::Value;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

const STATE_KEYS: [&str; 5] = [
    "sorting",
    "columnFilters",
    "columnVisibility",
    "rowSelection",
    "pagination",
];

/// Why a table stays without rows or columns.
struct TableGap {
    code: &'static str,
    message: &'static str,
}

const UNKNOWN_DATA: TableGap = TableGap {
    code: "unknown-table-data",
    message: "table rows use an opaque data expression; rows stay unknown unless explicit source input supplies them",
};

impl TableGap {
    fn factory(message: &'static str) -> Self {
        Self {
            code: "unsupported-table-factory",
            message,
        }
    }

    fn input(message: &'static str) -> Self {
        Self {
            code: "missing-table-input",
            message,
        }
    }

    fn columns(message: &'static str) -> Self {
        Self {
            code: "unknown-table-columns",
            message,
        }
    }

    fn report(&self, model: &mut m::SourceModel, location: &m::Location) {
        let diagnostic = m::Diagnostic {
            code: self.code.into(),
            message: self.message.into(),
            location: Some(location.clone()),
        };
        if !model.diagnostics.contains(&diagnostic) {
            model.diagnostics.push(diagnostic);
        }
    }
}

/// A slot of `component` that holds the result of a table factory call.
struct TableSlot<'a> {
    file: &'a File,
    component: &'a m::Component,
    slot: &'a m::Slot,
}

/// Give table slots their rows, columns and state. `lexical_signatures` holds the slots of
/// components whose body names a prop differently from its callers.
pub(crate) fn materialize_tanstack_tables(
    scope: RenderScope<'_>,
    lexical_signatures: &BTreeMap<String, Vec<m::Slot>>,
    model: &mut m::SourceModel,
) {
    for component_index in 0..model.components.len() {
        let component = model.components[component_index].clone();
        let component_slots = lexical_signatures
            .get(&component.id)
            .unwrap_or(&component.slots);
        for (slot_index, slot) in component.slots.iter().enumerate() {
            if !holds_table(slot) {
                continue;
            }
            let Some(file) = scope.files.get(&slot.location.file) else {
                continue;
            };
            let table = TableSlot {
                file,
                component: &component,
                slot,
            };
            match table.initial(scope, component_slots, model) {
                Ok(Some(properties)) => {
                    model.components[component_index].slots[slot_index].initial =
                        Some(m::Expr::Object { properties });
                }
                Ok(None) => {}
                Err(gap) => gap.report(model, &slot.location),
            }
        }
    }
}

fn holds_table(slot: &m::Slot) -> bool {
    matches!(slot.kind, m::SlotKind::Local | m::SlotKind::External)
        && slot
            .source
            .as_deref()
            .is_some_and(|source| source.contains("useTable") || source.contains("useReactTable"))
}

impl TableSlot<'_> {
    fn initial(
        &self,
        scope: RenderScope<'_>,
        component_slots: &[m::Slot],
        model: &mut m::SourceModel,
    ) -> Result<Option<BTreeMap<String, m::Expr>>, TableGap> {
        let file = self.file;
        let options = self.options()?;
        let data_node = *options.get("data").ok_or(TableGap::input(
            "table factory options are missing data; rows stay unknown",
        ))?;
        let columns_node = *options.get("columns").ok_or(TableGap::input(
            "table factory options are missing columns; headers and cells stay unknown",
        ))?;
        let Some((_, function)) = file
            .functions()
            .into_iter()
            .find(|(name, _)| *name == self.component.name)
        else {
            return Ok(None);
        };
        let owner = scope.component_context(file, function, component_slots, model);
        let data = owner.expr(data_node);
        let unknown_data = matches!(data, m::Expr::Opaque { .. });
        let state = table_state(&owner, &options);
        let mut table = BTreeMap::from([
            ("$duiTable".into(), m::Expr::Literal { value: 1.into() }),
            ("data".into(), data),
            ("state".into(), m::Expr::Object { properties: state }),
        ]);
        if self.columns_are_projected(columns_node) {
            table.insert("columns".into(), owner.expr(columns_node));
            return Ok(Some(table));
        }
        let columns = self.columns(scope, columns_node, model)?;
        table.insert(
            "columns".into(),
            m::Expr::Literal {
                value: columns.into(),
            },
        );
        if let Some(path) = options
            .get("getRowId")
            .and_then(|node| row_id_path(file, *node))
        {
            table.insert("rowIdPath".into(), m::Expr::Literal { value: path.into() });
        }
        if unknown_data {
            UNKNOWN_DATA.report(model, &self.slot.location);
        }
        Ok(Some(table))
    }

    fn options(&self) -> Result<BTreeMap<String, Ast<'_>>, TableGap> {
        let file = self.file;
        let declarator = find_value_declarator(file, file.tree.root_node(), &self.slot.name)
            .ok_or(TableGap::factory(
                "table factory binding could not be reread; table data remains unknown",
            ))?;
        let call = field(declarator, "value")
            .map(unwrap_expr)
            .ok_or(TableGap::factory(
                "table factory binding has no readable call; table data remains unknown",
            ))?;
        if call.kind() != "call_expression" {
            return Err(TableGap::factory(
                "table factory binding is not a call; table data remains unknown",
            ));
        }
        let options = field(call, "arguments")
            .and_then(first)
            .map(unwrap_expr)
            .ok_or(TableGap::input(
                "table factory call is missing its options object; table data remains unknown",
            ))?;
        if options.kind() != "object" {
            return Err(TableGap::input(
                "table factory options are not a static object; table data remains unknown",
            ));
        }
        Ok(object_property_nodes(file, options).into_iter().collect())
    }

    /// A projected column array stays bound to its input slot rather than
    /// being replaced with synthetic static columns.
    fn columns_are_projected(&self, columns: Ast<'_>) -> bool {
        columns.kind() == "identifier"
            && self
                .component
                .slots
                .iter()
                .find(|slot| slot.name == self.file.text(columns))
                .is_some_and(|slot| matches!(slot.initial, Some(m::Expr::Project { .. })))
    }

    fn columns(
        &self,
        scope: RenderScope<'_>,
        columns: Ast<'_>,
        model: &mut m::SourceModel,
    ) -> Result<Vec<Value>, TableGap> {
        let (file, array) =
            static_value_node(scope.files, self.file, columns, 0).ok_or(TableGap::columns(
                "table columns are not statically readable; headers and cells stay unknown",
            ))?;
        let array = unwrap_expr(array);
        if array.kind() != "array" {
            return Err(TableGap::columns(
                "table columns are not an array; headers and cells stay unknown",
            ));
        }
        let columns: Vec<_> = children(array)
            .into_iter()
            .map(unwrap_expr)
            .enumerate()
            .filter(|(_, column)| column.kind() == "object")
            .map(|(index, column)| {
                let reader = ColumnReader {
                    scope,
                    file,
                    column,
                    slot_id: &self.slot.id,
                };
                reader.read(index, model)
            })
            .collect();
        if columns.is_empty() {
            return Err(TableGap {
                code: "missing-table-columns",
                message: "table columns are empty; headers and cells stay unknown",
            });
        }
        Ok(columns)
    }
}

fn table_state(
    owner: &render::Context<'_>,
    options: &BTreeMap<String, Ast<'_>>,
) -> BTreeMap<String, m::Expr> {
    let declared = |source: &str, key: &str| {
        object_property_nodes(owner.file, *options.get(source)?)
            .into_iter()
            .find(|(name, _)| name == key)
            .map(|(_, node)| node)
    };
    STATE_KEYS
        .into_iter()
        .filter_map(|key| {
            let node = declared("state", key).or_else(|| declared("initialState", key))?;
            Some((key.into(), owner.expr(node)))
        })
        .collect()
}

fn row_id_path(file: &File, get_row_id: Ast<'_>) -> Option<Vec<String>> {
    let body = file
        .text(get_row_id)
        .rsplit("=>")
        .next()?
        .trim()
        .trim_start_matches("row.")
        .trim();
    (!body.is_empty()
        && body
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '.'))
    .then(|| body.split('.').map(str::to_owned).collect())
}

/// Reads one column definition of a table.
struct ColumnReader<'a> {
    scope: RenderScope<'a>,
    file: &'a File,
    column: Ast<'a>,
    slot_id: &'a str,
}

impl ColumnReader<'_> {
    fn read(&self, index: usize, model: &mut m::SourceModel) -> Value {
        let properties: BTreeMap<_, _> = object_property_nodes(self.file, self.column)
            .into_iter()
            .collect();
        let accessor_key = properties
            .get("accessorKey")
            .and_then(|node| self.literal_text(*node));
        let id = properties
            .get("id")
            .and_then(|node| self.literal_text(*node))
            .or_else(|| accessor_key.clone())
            .unwrap_or_else(|| index.to_string());
        let mut column = serde_json::Map::new();
        column.insert("id".into(), id.clone().into());
        if let Some(accessor) = &accessor_key {
            column.insert("accessorKey".into(), accessor.clone().into());
        }
        if let Some(value) = properties
            .get("enableSorting")
            .and_then(|node| literal(self.file, *node))
        {
            column.insert("enableSorting".into(), value);
        }
        for (property, target) in [("header", "headerNode"), ("cell", "cellNode")] {
            let Some(node) = properties.get(property).copied().map(unwrap_expr) else {
                continue;
            };
            let template_id = format!("{}.{id}.{property}", self.slot_id);
            let template = if let Some(text) = self.literal_text(node) {
                column.insert(property.into(), text.clone().into());
                self.text_template(template_id, vec![], text_literal(text), node)
            } else if matches!(node.kind(), "arrow_function" | "function_expression") {
                self.function_template(node, template_id, model)
            } else {
                None
            };
            if let Some(template) = template {
                column.insert(target.into(), template);
            }
        }
        if !column.contains_key("cellNode")
            && let Some(accessor) = accessor_key
            && let Some(template) = self.accessor_template(&id, &accessor)
        {
            column.insert("cellNode".into(), template);
        }
        Value::Object(column)
    }

    fn literal_text(&self, node: Ast<'_>) -> Option<String> {
        literal(self.file, unwrap_expr(node))?
            .as_str()
            .map(str::to_owned)
    }

    fn text_template(
        &self,
        id: String,
        parameters: Vec<m::BindingPattern>,
        text: m::Expr,
        source: Ast<'_>,
    ) -> Option<Value> {
        let location = self.file.loc(source);
        serde_json::to_value(m::Node::RenderFunction(m::RenderFunction {
            children: vec![m::Node::Text(m::Text {
                id: format!("{id}.0"),
                parts: vec![text],
                location: location.clone(),
            })],
            id,
            parameters,
            location,
        }))
        .ok()
    }

    /// Without a cell template, a column shows the row value its accessor key names.
    fn accessor_template(&self, id: &str, accessor: &str) -> Option<Value> {
        let row = m::BindingPattern::Object {
            properties: BTreeMap::from([("row".into(), "row".into())]),
            rest: None,
            defaults: BTreeMap::new(),
            unsupported_defaults: Default::default(),
        };
        let path = std::iter::once("original")
            .chain(accessor.split('.'))
            .map(str::to_owned)
            .collect();
        let value = m::Expr::Binding {
            name: "row".into(),
            path,
        };
        self.text_template(
            format!("{}.{id}.cell", self.slot_id),
            vec![row],
            value,
            self.column,
        )
    }

    fn function_template(
        &self,
        function: Ast<'_>,
        id: String,
        model: &mut m::SourceModel,
    ) -> Option<Value> {
        let parameter = field(function, "parameter").or_else(|| field(function, "parameters"));
        let mut cx = render::Context {
            component: Some(function),
            table_template: true,
            bindings: vec![binding_names(self.file, parameter)],
            ..self.scope.context(self.file, function, model)
        };
        let rendered = serde_json::to_value(cx.render_function(function, id)).ok();
        let pending = cx.pending_diagnostics.into_inner();
        push_unique_diagnostics(&mut model.diagnostics, pending);
        rendered
    }
}

fn text_literal(text: String) -> m::Expr {
    m::Expr::Literal { value: text.into() }
}
