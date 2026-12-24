//! Owns the cached result of a cell by its inputs.

use super::{
    SqliteStore,
    query::{column, db_err, id_column, json_column, optional_row},
};
use dui_core::{
    model::{BlobId, CacheEntry, CacheInputs, CacheKey, EvidenceId, StateId, Width},
    storage::{CacheRepository, StoreResult},
};
use rusqlite::{Row, params};

impl SqliteStore {
    /// Finds the most recently hit cached inputs for the same logical cell slot
    /// (`state_id`, `width`, `locale`) so `evaluate_cache` can report exact changed inputs on a miss.
    pub fn find_previous_cache_inputs(
        &self,
        state_id: &StateId,
        width: Width,
        locale: Option<&str>,
    ) -> StoreResult<Option<CacheInputs>> {
        let mut stmt = self
            .conn
            .prepare("SELECT inputs_json FROM cache_entries ORDER BY last_hit_at_ms DESC")
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(db_err)?;
        for row in rows {
            let raw = row.map_err(db_err)?;
            let Ok(inputs) = serde_json::from_str::<CacheInputs>(&raw) else {
                continue;
            };
            if inputs.state_id == *state_id
                && inputs.width == width
                && inputs.locale.as_deref() == locale
            {
                return Ok(Some(inputs));
            }
        }
        Ok(None)
    }
}

impl CacheRepository for SqliteStore {
    fn get_cache(&self, key: &CacheKey) -> StoreResult<Option<CacheEntry>> {
        optional_row(
            &self.conn,
            "SELECT inputs_json, status_json, image_blob_id, evidence_id, created_at_ms, last_hit_at_ms
             FROM cache_entries WHERE cache_key = ?1",
            params![key.as_str()],
            decode_entry,
        )
    }

    fn put_cache(&mut self, entry: &CacheEntry) -> StoreResult<()> {
        let inputs_json = serde_json::to_string(entry.inputs()).map_err(db_err)?;
        let status_json = serde_json::to_string(entry.status()).map_err(db_err)?;
        self.conn
            .execute(
                "INSERT INTO cache_entries (cache_key, inputs_json, status_json, image_blob_id, evidence_id, created_at_ms, last_hit_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(cache_key) DO UPDATE SET
                   status_json = excluded.status_json,
                   image_blob_id = excluded.image_blob_id,
                   evidence_id = excluded.evidence_id,
                   last_hit_at_ms = excluded.last_hit_at_ms",
                params![
                    entry.key().as_str(),
                    inputs_json,
                    status_json,
                    entry.image_blob().map(BlobId::as_str),
                    entry.evidence_id().map(EvidenceId::as_str),
                    entry.created_at_ms(),
                    entry.last_hit_at_ms(),
                ],
            )
            .map_err(db_err)?;
        Ok(())
    }
}

fn decode_entry(row: &Row<'_>) -> StoreResult<CacheEntry> {
    let created_at_ms: i64 = column(row, 4)?;
    let last_hit_at_ms: i64 = column(row, 5)?;
    let mut entry = CacheEntry::new(
        json_column(row, 0)?,
        json_column(row, 1)?,
        id_column(row, 2, BlobId::parse)?,
        id_column(row, 3, EvidenceId::parse)?,
        created_at_ms,
    )
    .map_err(db_err)?;
    if last_hit_at_ms > created_at_ms {
        entry.record_hit(last_hit_at_ms).map_err(db_err)?;
    }
    Ok(entry)
}
