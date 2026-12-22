//! Owns the cached result of a cell by its inputs.

use super::{SqliteStore, query::db_err};
use dui_core::{
    model::{BlobId, CacheEntry, CacheInputs, CacheKey, CellStatus, EvidenceId, StateId, Width},
    storage::{CacheRepository, StoreResult},
};
use rusqlite::{OptionalExtension, params};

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

struct CacheRow {
    inputs_json: String,
    status_json: String,
    blob_id: Option<String>,
    ev_id: Option<String>,
    created_at_ms: i64,
    last_hit_at_ms: i64,
}

impl CacheRepository for SqliteStore {
    fn get_cache(&self, key: &CacheKey) -> StoreResult<Option<CacheEntry>> {
        let row = self
            .conn
            .query_row(
                "SELECT inputs_json, status_json, image_blob_id, evidence_id, created_at_ms, last_hit_at_ms
                 FROM cache_entries WHERE cache_key = ?1",
                params![key.as_str()],
                |r| {
                    Ok(CacheRow {
                        inputs_json: r.get(0)?,
                        status_json: r.get(1)?,
                        blob_id: r.get(2)?,
                        ev_id: r.get(3)?,
                        created_at_ms: r.get(4)?,
                        last_hit_at_ms: r.get(5)?,
                    })
                },
            )
            .optional()
            .map_err(db_err)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let inputs: CacheInputs = serde_json::from_str(&row.inputs_json).map_err(db_err)?;
        let status: CellStatus = serde_json::from_str(&row.status_json).map_err(db_err)?;
        let mut entry = CacheEntry::new(
            inputs,
            status,
            row.blob_id.map(BlobId::parse).transpose().map_err(db_err)?,
            row.ev_id
                .map(EvidenceId::parse)
                .transpose()
                .map_err(db_err)?,
            row.created_at_ms,
        )
        .map_err(db_err)?;
        if row.last_hit_at_ms > row.created_at_ms {
            entry.record_hit(row.last_hit_at_ms).map_err(db_err)?;
        }
        Ok(Some(entry))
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
