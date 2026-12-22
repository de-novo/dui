//! Table instances: rows, columns and cell renderers.

use super::state::{Expander, TableRuntime};
use crate::runtime::js_value::{object_get, runtime_number, runtime_string};
use crate::runtime::json::lookup_path;
use crate::runtime::value::{Eval, RuntimeObject, RuntimeValue};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

impl<'a> Expander<'a> {
    pub(crate) fn table_runtime(&self, value: &RuntimeValue) -> Option<TableRuntime> {
        let RuntimeValue::Object(source) = value else {
            return None;
        };
        if !matches!(source.fields.get("$duiTable"), Some(RuntimeValue::Number(v)) if *v == 1.0) {
            return None;
        }
        let Some(RuntimeValue::Array(data)) = source.fields.get("data") else {
            return None;
        };
        let Some(RuntimeValue::Array(columns_value)) = source.fields.get("columns") else {
            return None;
        };
        let mut columns = Vec::new();
        for column in columns_value {
            let RuntimeValue::Object(column_object) = column else {
                continue;
            };
            if matches!(
                column_object.fields.get("id"),
                Some(RuntimeValue::String(_))
            ) {
                columns.push(column.clone());
            }
        }
        let state = source
            .fields
            .get("state")
            .cloned()
            .unwrap_or(RuntimeValue::Object(Rc::new(RuntimeObject {
                excluded_keys: BTreeSet::new(),
                fields: BTreeMap::new(),
                closed: false,
            })));
        let visibility = object_get(&state, "columnVisibility").cloned();
        let visible_columns: Vec<_> = columns
            .iter()
            .filter(|column| {
                let Some(RuntimeValue::String(id)) = object_get(column, "id") else {
                    return false;
                };
                !matches!(
                    object_get(&visibility.clone().unwrap_or(RuntimeValue::Null), id),
                    Some(RuntimeValue::Bool(false))
                )
            })
            .cloned()
            .collect();
        let accessor = |row: &RuntimeValue, column: &RuntimeValue| -> RuntimeValue {
            let key = object_get(column, "accessorKey")
                .and_then(runtime_string)
                .or_else(|| object_get(column, "id").and_then(runtime_string));
            let Some(key) = key else {
                return RuntimeValue::Undefined;
            };
            object_get(row, &key)
                .cloned()
                .unwrap_or(RuntimeValue::Undefined)
        };
        let mut rows = data.clone();
        if let Some(RuntimeValue::Array(sorting)) = object_get(&state, "sorting") {
            for sort in sorting.iter().rev() {
                let Some(RuntimeValue::String(id)) = object_get(sort, "id") else {
                    continue;
                };
                let direction =
                    if matches!(object_get(sort, "desc"), Some(RuntimeValue::Bool(true))) {
                        -1.0
                    } else {
                        1.0
                    };
                let Some(column) = columns.iter().find(|column| matches!(object_get(column, "id"), Some(RuntimeValue::String(found)) if found == id)) else {
                    continue;
                };
                rows.sort_by(|a, b| {
                    let av = accessor(a, column);
                    let bv = accessor(b, column);
                    let order = match (&av, &bv) {
                        (RuntimeValue::Number(a), RuntimeValue::Number(b)) => {
                            a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)
                        }
                        (RuntimeValue::String(a), RuntimeValue::String(b)) => a.cmp(b),
                        _ => std::cmp::Ordering::Equal,
                    };
                    if direction < 0.0 {
                        order.reverse()
                    } else {
                        order
                    }
                });
            }
        }
        let pagination = object_get(&state, "pagination")
            .cloned()
            .unwrap_or(RuntimeValue::Null);
        let page_size = object_get(&pagination, "pageSize")
            .and_then(runtime_number)
            .filter(|v| *v > 0.0)
            .map(|v| v.floor() as usize)
            .unwrap_or(rows.len().max(1));
        let page_count = rows.len().div_ceil(page_size).max(1);
        let page_index = object_get(&pagination, "pageIndex")
            .and_then(runtime_number)
            .map(|v| v.floor() as isize)
            .unwrap_or(0)
            .clamp(0, page_count as isize - 1) as usize;
        let start = page_index * page_size;
        let count = page_size.min(rows.len().saturating_sub(start));
        let row_id_path = source
            .fields
            .get("rowIdPath")
            .and_then(|value| match value {
                RuntimeValue::Array(items) => Some(
                    items
                        .iter()
                        .filter_map(|item| match item {
                            RuntimeValue::String(item) => Some(item.clone()),
                            _ => None,
                        })
                        .collect::<Vec<_>>(),
                ),
                _ => None,
            })
            .unwrap_or_default();
        let column_context = |column: &RuntimeValue| {
            let mut fields = BTreeMap::new();
            if let Some(id) = object_get(column, "id") {
                fields.insert("id".to_owned(), id.clone());
            }
            fields.insert("columnDef".to_owned(), column.clone());
            let can_sort = !matches!(
                object_get(column, "enableSorting"),
                Some(RuntimeValue::Bool(false))
            ) && object_get(column, "accessorKey").is_some();
            fields.insert("canSort".to_owned(), RuntimeValue::Bool(can_sort));
            RuntimeValue::Object(Rc::new(RuntimeObject {
                excluded_keys: BTreeSet::new(),
                fields,
                closed: false,
            }))
        };
        let mut materialized = Vec::new();
        for index in 0..count {
            let original = rows
                .get(start + index)
                .cloned()
                .unwrap_or(RuntimeValue::Undefined);
            let mut keyed = original.clone();
            for key in &row_id_path {
                keyed = object_get(&keyed, key)
                    .cloned()
                    .unwrap_or(RuntimeValue::Undefined);
            }
            let id = runtime_string(&keyed).unwrap_or_else(|| index.to_string());
            let mut values = BTreeMap::new();
            for column in &columns {
                if object_get(column, "accessorKey").is_some()
                    && let Some(RuntimeValue::String(column_id)) = object_get(column, "id")
                {
                    values.insert(column_id.clone(), accessor(&original, column));
                }
            }
            let row_object = RuntimeValue::Object(Rc::new(RuntimeObject {
                excluded_keys: BTreeSet::new(),
                fields: [
                    ("id".to_owned(), RuntimeValue::String(id.clone())),
                    ("index".to_owned(), RuntimeValue::Number(index as f64)),
                    ("original".to_owned(), original.clone()),
                    (
                        "values".to_owned(),
                        RuntimeValue::Object(Rc::new(RuntimeObject {
                            excluded_keys: BTreeSet::new(),
                            fields: values,
                            closed: false,
                        })),
                    ),
                ]
                .into_iter()
                .collect(),
                closed: false,
            }));
            let mut visible_cells = Vec::new();
            for column in &visible_columns {
                let Some(RuntimeValue::String(column_id)) = object_get(column, "id") else {
                    continue;
                };
                let mut cell = BTreeMap::new();
                cell.insert(
                    "id".to_owned(),
                    RuntimeValue::String(format!("{id}_{column_id}")),
                );
                cell.insert("column".to_owned(), column_context(column));
                cell.insert(
                    "columnId".to_owned(),
                    RuntimeValue::String(column_id.clone()),
                );
                cell.insert("row".to_owned(), row_object.clone());
                cell.insert("rowId".to_owned(), RuntimeValue::String(id.clone()));
                if let Some(node) = object_get(column, "cellNode") {
                    cell.insert("cellNode".to_owned(), node.clone());
                }
                visible_cells.push(RuntimeValue::Object(Rc::new(RuntimeObject {
                    excluded_keys: BTreeSet::new(),
                    fields: cell,
                    closed: false,
                })));
            }
            let mut row = BTreeMap::new();
            row.insert("id".to_owned(), RuntimeValue::String(id));
            row.insert("index".to_owned(), RuntimeValue::Number(index as f64));
            row.insert("original".to_owned(), original);
            row.insert(
                "visibleCells".to_owned(),
                RuntimeValue::Array(visible_cells),
            );
            materialized.push(RuntimeValue::Object(Rc::new(RuntimeObject {
                excluded_keys: BTreeSet::new(),
                fields: row,
                closed: false,
            })));
        }
        let headers: Vec<_> = visible_columns
            .iter()
            .filter_map(|column| {
                let RuntimeValue::String(column_id) = object_get(column, "id")? else {
                    return None;
                };
                let mut header = BTreeMap::new();
                header.insert("id".to_owned(), RuntimeValue::String(column_id.clone()));
                header.insert("column".to_owned(), column_context(column));
                header.insert(
                    "columnId".to_owned(),
                    RuntimeValue::String(column_id.clone()),
                );
                header.insert("isPlaceholder".to_owned(), RuntimeValue::Bool(false));
                if let Some(node) = object_get(column, "headerNode") {
                    header.insert("headerNode".to_owned(), node.clone());
                }
                Some(RuntimeValue::Object(Rc::new(RuntimeObject {
                    excluded_keys: BTreeSet::new(),
                    fields: header,
                    closed: false,
                })))
            })
            .collect();
        let header_group = RuntimeValue::Object(Rc::new(RuntimeObject {
            excluded_keys: BTreeSet::new(),
            fields: [
                ("id".to_owned(), RuntimeValue::String("0".to_owned())),
                ("headers".to_owned(), RuntimeValue::Array(headers)),
            ]
            .into_iter()
            .collect(),
            closed: false,
        }));
        let metadata = RuntimeValue::Object(Rc::new(RuntimeObject {
            excluded_keys: BTreeSet::new(),
            fields: [
                (
                    "headerGroups".to_owned(),
                    RuntimeValue::Array(vec![header_group]),
                ),
                (
                    "pageCount".to_owned(),
                    RuntimeValue::Number(page_count as f64),
                ),
                (
                    "canPreviousPage".to_owned(),
                    RuntimeValue::Bool(page_index > 0),
                ),
                (
                    "canNextPage".to_owned(),
                    RuntimeValue::Bool(page_index + 1 < page_count),
                ),
                ("columns".to_owned(), RuntimeValue::Array(columns)),
                (
                    "visibleColumns".to_owned(),
                    RuntimeValue::Array(visible_columns.iter().map(column_context).collect()),
                ),
                ("state".to_owned(), state),
            ]
            .into_iter()
            .collect(),
            closed: false,
        }));
        Some(TableRuntime {
            count,
            rows: materialized,
            metadata,
        })
    }

    pub(crate) fn table_lookup(
        &self,
        value: &RuntimeValue,
        path: &[String],
        limit: Option<usize>,
    ) -> Option<Eval> {
        if path.is_empty() {
            return None;
        }
        let runtime = self.table_runtime(value)?;
        if path[0] == "rowModel" && path.get(1).is_some_and(|part| part == "rows") {
            if path.len() == 2 {
                let count = limit.unwrap_or(runtime.count).min(runtime.count);
                return Some(Eval::known(RuntimeValue::Array(
                    runtime.rows.iter().take(count).cloned().collect(),
                )));
            }
            if path[2] == "length" {
                return Some(lookup_path(
                    &RuntimeValue::Number(runtime.count as f64),
                    &path[3..],
                ));
            }
            let Ok(index) = path[2].parse::<usize>() else {
                return Some(Eval::unknown());
            };
            if index >= runtime.count {
                return Some(Eval::unknown());
            }
            return runtime
                .rows
                .get(index)
                .map(|row| lookup_path(row, &path[3..]));
        }
        if path[0] == "rowModel" && path.len() == 1 {
            return Some(Eval::known(RuntimeValue::Object(Rc::new(RuntimeObject {
                excluded_keys: BTreeSet::new(),
                fields: [("rows".to_owned(), RuntimeValue::Array(runtime.rows.clone()))]
                    .into_iter()
                    .collect(),
                closed: false,
            }))));
        }
        object_get(&runtime.metadata, &path[0])?;
        Some(lookup_path(&runtime.metadata, path))
    }
}
