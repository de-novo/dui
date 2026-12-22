//! Owns running queries and turning database failures into store errors.

use dui_core::storage::{StoreError, StoreResult};
use rusqlite::{Connection, Params, Row, types::FromSql};
use serde::de::DeserializeOwned;

pub(crate) fn db_err(error: impl std::fmt::Display) -> StoreError {
    StoreError::Backend(error.to_string())
}

/// Reads every row of a query.
pub(crate) fn rows<T>(
    conn: &Connection,
    sql: &str,
    params: impl Params,
    mut read: impl FnMut(&Row<'_>) -> StoreResult<T>,
) -> StoreResult<Vec<T>> {
    let mut statement = conn.prepare(sql).map_err(db_err)?;
    let mut found = statement.query(params).map_err(db_err)?;
    let mut out = Vec::new();
    while let Some(row) = found.next().map_err(db_err)? {
        out.push(read(row)?);
    }
    Ok(out)
}

/// Reads the first row of a query, if there is one.
pub(crate) fn optional_row<T>(
    conn: &Connection,
    sql: &str,
    params: impl Params,
    read: impl FnOnce(&Row<'_>) -> StoreResult<T>,
) -> StoreResult<Option<T>> {
    let mut statement = conn.prepare(sql).map_err(db_err)?;
    let mut found = statement.query(params).map_err(db_err)?;
    found.next().map_err(db_err)?.map(read).transpose()
}

/// Whether a query finds any row.
pub(crate) fn exists(conn: &Connection, sql: &str, params: impl Params) -> StoreResult<bool> {
    Ok(optional_row(conn, sql, params, |_| Ok(()))?.is_some())
}

pub(crate) fn column<T: FromSql>(row: &Row<'_>, index: usize) -> StoreResult<T> {
    row.get(index).map_err(db_err)
}

/// Reads a column that holds a JSON document.
pub(crate) fn json_column<T: DeserializeOwned>(row: &Row<'_>, index: usize) -> StoreResult<T> {
    serde_json::from_str(&column::<String>(row, index)?).map_err(db_err)
}

/// Reads a nullable column that holds an identifier.
pub(crate) fn id_column<T, E: std::fmt::Display>(
    row: &Row<'_>,
    index: usize,
    parse: impl FnOnce(String) -> Result<T, E>,
) -> StoreResult<Option<T>> {
    column::<Option<String>>(row, index)?
        .map(parse)
        .transpose()
        .map_err(db_err)
}
