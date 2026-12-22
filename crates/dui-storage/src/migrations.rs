//! Owns the database schema and bringing an existing database up to it.

use super::query::db_err;
use dui_core::storage::StoreResult;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::time::{SystemTime, UNIX_EPOCH};

const MIGRATIONS: &[(&str, &str)] = &[
    (
        "0001_initial",
        include_str!("../../../packages/db/migrations/0001_initial.sql"),
    ),
    (
        "0002_run_branch",
        include_str!("../../../packages/db/migrations/0002_run_branch.sql"),
    ),
];

fn now_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub(crate) fn apply_migrations(conn: &mut Connection) -> StoreResult<Vec<String>> {
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_err)?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS dui_migrations (
           tag TEXT PRIMARY KEY NOT NULL,
           applied_at_ms INTEGER NOT NULL
         );",
    )
    .map_err(db_err)?;

    let mut applied = Vec::new();
    for &(tag, sql) in MIGRATIONS {
        let already: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM dui_migrations WHERE tag = ?1",
                params![tag],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_err)?;
        if already.is_some() {
            continue;
        }
        tx.execute_batch(sql).map_err(db_err)?;
        tx.execute(
            "INSERT INTO dui_migrations (tag, applied_at_ms) VALUES (?1, ?2)",
            params![tag, now_epoch_ms()],
        )
        .map_err(db_err)?;
        applied.push(tag.to_owned());
    }
    tx.commit().map_err(db_err)?;
    Ok(applied)
}

#[cfg(test)]
mod tests {
    use crate::SqliteStore;

    #[test]
    fn fresh_install_migrates_once_and_second_start_applies_none() {
        let tmp = tempfile::tempdir().unwrap();
        let (_first, applied_first) = SqliteStore::open(tmp.path()).unwrap();
        assert_eq!(applied_first, vec!["0001_initial", "0002_run_branch"]);
        let (_second, applied_second) = SqliteStore::open(tmp.path()).unwrap();
        assert!(applied_second.is_empty());
    }
}
