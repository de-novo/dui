//! Table instances: rows, columns and cell renderers.

use super::state::{Expander, TableRuntime};
use crate::runtime::js_value::{object_get, runtime_number, runtime_string};
use crate::runtime::json::lookup_path;
use crate::runtime::value::{Eval, RuntimeObject, RuntimeValue};
use std::cmp::Ordering;
use std::collections::BTreeMap;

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
        let Some(RuntimeValue::Array(columns)) = source.fields.get("columns") else {
            return None;
        };
        let columns: Vec<_> = columns
            .iter()
            .filter(|column| text_field(column, "id").is_some())
            .cloned()
            .collect();
        let state = source
            .fields
            .get("state")
            .cloned()
            .unwrap_or_else(|| RuntimeValue::open_object(BTreeMap::new()));
        let visibility = object_get(&state, "columnVisibility");
        let visible_columns: Vec<_> = columns
            .iter()
            .filter(|column| {
                let visible = text_field(column, "id")
                    .and_then(|id| visibility.and_then(|visibility| object_get(visibility, id)));
                !matches!(visible, Some(RuntimeValue::Bool(false)))
            })
            .cloned()
            .collect();
        let mut rows = data.clone();
        sort_rows(&mut rows, &columns, &state);
        let page = Page::of(&state, rows.len());
        let row_id_path = row_id_path(source);
        let rows = (0..page.row_count)
            .map(|index| {
                let row = TableRow::new(index, &rows[page.start + index], &row_id_path);
                row.with_visible_cells(&columns, &visible_columns)
            })
            .collect();
        Some(TableRuntime {
            count: page.row_count,
            rows,
            metadata: table_metadata(columns, &visible_columns, state, &page),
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
            return Some(Eval::known(open_object([(
                "rows",
                RuntimeValue::Array(runtime.rows.clone()),
            )])));
        }
        object_get(&runtime.metadata, &path[0])?;
        Some(lookup_path(&runtime.metadata, path))
    }
}

fn text_field<'v>(value: &'v RuntimeValue, key: &str) -> Option<&'v String> {
    match object_get(value, key) {
        Some(RuntimeValue::String(text)) => Some(text),
        _ => None,
    }
}

fn open_object<const N: usize>(fields: [(&str, RuntimeValue); N]) -> RuntimeValue {
    RuntimeValue::open_object(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

fn cell_value(row: &RuntimeValue, column: &RuntimeValue) -> RuntimeValue {
    object_get(column, "accessorKey")
        .and_then(runtime_string)
        .or_else(|| object_get(column, "id").and_then(runtime_string))
        .and_then(|key| object_get(row, &key).cloned())
        .unwrap_or(RuntimeValue::Undefined)
}

fn compare_cells(left: &RuntimeValue, right: &RuntimeValue) -> Ordering {
    match (left, right) {
        (RuntimeValue::Number(left), RuntimeValue::Number(right)) => {
            left.partial_cmp(right).unwrap_or(Ordering::Equal)
        }
        (RuntimeValue::String(left), RuntimeValue::String(right)) => left.cmp(right),
        _ => Ordering::Equal,
    }
}

/// Sorts by the last key first, so that the first key decides.
fn sort_rows(rows: &mut [RuntimeValue], columns: &[RuntimeValue], state: &RuntimeValue) {
    let Some(RuntimeValue::Array(sorting)) = object_get(state, "sorting") else {
        return;
    };
    for sort in sorting.iter().rev() {
        let Some(id) = text_field(sort, "id") else {
            continue;
        };
        let Some(column) = columns
            .iter()
            .find(|column| text_field(column, "id") == Some(id))
        else {
            continue;
        };
        let descending = matches!(object_get(sort, "desc"), Some(RuntimeValue::Bool(true)));
        rows.sort_by(|left, right| {
            let order = compare_cells(&cell_value(left, column), &cell_value(right, column));
            if descending { order.reverse() } else { order }
        });
    }
}

/// The page of rows the table shows.
struct Page {
    index: usize,
    count: usize,
    start: usize,
    row_count: usize,
}

impl Page {
    fn of(state: &RuntimeValue, rows: usize) -> Self {
        let number = |key: &str| {
            object_get(state, "pagination")
                .and_then(|pagination| object_get(pagination, key))
                .and_then(runtime_number)
        };
        let size = number("pageSize")
            .filter(|v| *v >= 1.0)
            .map(|v| v.floor() as usize)
            .unwrap_or(rows.max(1));
        let count = rows.div_ceil(size).max(1);
        let index = number("pageIndex")
            .map(|v| v.floor() as isize)
            .unwrap_or(0)
            .clamp(0, count as isize - 1) as usize;
        let start = index * size;
        Self {
            index,
            count,
            start,
            row_count: size.min(rows.saturating_sub(start)),
        }
    }
}

fn row_id_path(source: &RuntimeObject) -> Vec<String> {
    let Some(RuntimeValue::Array(items)) = source.fields.get("rowIdPath") else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| match item {
            RuntimeValue::String(item) => Some(item.clone()),
            _ => None,
        })
        .collect()
}

fn column_context(column: &RuntimeValue) -> RuntimeValue {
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
    RuntimeValue::open_object(fields)
}

struct TableRow<'r> {
    index: usize,
    id: String,
    original: &'r RuntimeValue,
}

impl<'r> TableRow<'r> {
    fn new(index: usize, original: &'r RuntimeValue, id_path: &[String]) -> Self {
        let id = id_path
            .iter()
            .try_fold(original, |value, key| object_get(value, key))
            .and_then(runtime_string)
            .unwrap_or_else(|| index.to_string());
        Self {
            index,
            id,
            original,
        }
    }

    fn with_visible_cells(
        self,
        columns: &[RuntimeValue],
        visible_columns: &[RuntimeValue],
    ) -> RuntimeValue {
        let values = columns
            .iter()
            .filter(|column| object_get(column, "accessorKey").is_some())
            .filter_map(|column| {
                let id = text_field(column, "id")?;
                Some((id.clone(), cell_value(self.original, column)))
            })
            .collect();
        let row = open_object([
            ("id", RuntimeValue::String(self.id.clone())),
            ("index", RuntimeValue::Number(self.index as f64)),
            ("original", self.original.clone()),
            ("values", RuntimeValue::open_object(values)),
        ]);
        let visible_cells = visible_columns
            .iter()
            .filter_map(|column| self.cell(column, &row))
            .collect();
        open_object([
            ("id", RuntimeValue::String(self.id)),
            ("index", RuntimeValue::Number(self.index as f64)),
            ("original", self.original.clone()),
            ("visibleCells", RuntimeValue::Array(visible_cells)),
        ])
    }

    fn cell(&self, column: &RuntimeValue, row: &RuntimeValue) -> Option<RuntimeValue> {
        let column_id = text_field(column, "id")?;
        let mut cell: BTreeMap<_, _> = [
            (
                "id",
                RuntimeValue::String(format!("{}_{column_id}", self.id)),
            ),
            ("column", column_context(column)),
            ("columnId", RuntimeValue::String(column_id.clone())),
            ("row", row.clone()),
            ("rowId", RuntimeValue::String(self.id.clone())),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect();
        if let Some(node) = object_get(column, "cellNode") {
            cell.insert("cellNode".to_owned(), node.clone());
        }
        Some(RuntimeValue::open_object(cell))
    }
}

fn header(column: &RuntimeValue) -> Option<RuntimeValue> {
    let column_id = text_field(column, "id")?;
    let mut header: BTreeMap<_, _> = [
        ("id", RuntimeValue::String(column_id.clone())),
        ("column", column_context(column)),
        ("columnId", RuntimeValue::String(column_id.clone())),
        ("isPlaceholder", RuntimeValue::Bool(false)),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_owned(), value))
    .collect();
    if let Some(node) = object_get(column, "headerNode") {
        header.insert("headerNode".to_owned(), node.clone());
    }
    Some(RuntimeValue::open_object(header))
}

fn table_metadata(
    columns: Vec<RuntimeValue>,
    visible_columns: &[RuntimeValue],
    state: RuntimeValue,
    page: &Page,
) -> RuntimeValue {
    let header_group = open_object([
        ("id", RuntimeValue::String("0".to_owned())),
        (
            "headers",
            RuntimeValue::Array(visible_columns.iter().filter_map(header).collect()),
        ),
    ]);
    open_object([
        ("headerGroups", RuntimeValue::Array(vec![header_group])),
        ("pageCount", RuntimeValue::Number(page.count as f64)),
        ("canPreviousPage", RuntimeValue::Bool(page.index > 0)),
        (
            "canNextPage",
            RuntimeValue::Bool(page.index + 1 < page.count),
        ),
        ("columns", RuntimeValue::Array(columns)),
        (
            "visibleColumns",
            RuntimeValue::Array(visible_columns.iter().map(column_context).collect()),
        ),
        ("state", state),
    ])
}
