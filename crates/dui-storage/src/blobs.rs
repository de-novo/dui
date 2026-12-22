//! Owns image files by content hash, and the evidence stored beside them.

use super::{
    SqliteStore,
    query::{column, db_err, json_column, optional_row, rows},
};
use dui_core::{
    model::{BlobId, Evidence, EvidenceId, ImageBlob},
    storage::{ArtifactStore, StoreError, StoreResult},
};
use rusqlite::params;
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

impl SqliteStore {
    pub fn blob_path(&self, id: &BlobId) -> PathBuf {
        self.blobs_dir.join(format!("{}.png", id.as_str()))
    }

    pub fn link_or_copy_blob(&self, id: &BlobId, target: &Path) -> StoreResult<()> {
        let source = self.blob_path(id);
        if target.exists() {
            let _ = fs::remove_file(target);
        }
        match fs::hard_link(&source, target) {
            Ok(()) => Ok(()),
            Err(_) => {
                fs::copy(&source, target).map_err(db_err)?;
                Ok(())
            }
        }
    }
}

impl ArtifactStore for SqliteStore {
    fn put_blob(&mut self, blob: &ImageBlob, bytes: &[u8]) -> StoreResult<()> {
        if BlobId::from_image_bytes(bytes) != *blob.id() {
            return Err(StoreError::Conflict(
                "blob bytes do not match content hash".into(),
            ));
        }
        let target = self.blob_path(blob.id());
        if !target.exists() {
            let staged = tempfile::NamedTempFile::new_in(&self.blobs_dir).map_err(db_err)?;
            fs::write(staged.path(), bytes).map_err(db_err)?;
            match staged.persist_noclobber(&target) {
                Ok(_) => {}
                Err(err) if err.error.kind() == ErrorKind::AlreadyExists => {}
                Err(err) => return Err(db_err(err)),
            }
        }
        self.conn
            .execute(
                "INSERT OR IGNORE INTO image_blobs (id, media_type, byte_len, width_px, height_px)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    blob.id().as_str(),
                    blob.media_type(),
                    blob.byte_len() as i64,
                    i64::from(blob.width_px()),
                    i64::from(blob.height_px()),
                ],
            )
            .map_err(db_err)?;
        Ok(())
    }

    fn get_blob(&self, id: &BlobId) -> StoreResult<Option<(ImageBlob, Vec<u8>)>> {
        let blob = optional_row(
            &self.conn,
            "SELECT media_type, byte_len, width_px, height_px FROM image_blobs WHERE id = ?1",
            params![id.as_str()],
            |row| {
                ImageBlob::metadata(
                    id.clone(),
                    column::<String>(row, 0)?,
                    column::<i64>(row, 1)? as u64,
                    column::<i64>(row, 2)? as u32,
                    column::<i64>(row, 3)? as u32,
                )
                .map_err(db_err)
            },
        )?;
        let Some(blob) = blob else {
            return Ok(None);
        };
        let bytes = fs::read(self.blob_path(id)).map_err(db_err)?;
        Ok(Some((blob, bytes)))
    }

    fn put_evidence(&mut self, evidence: &Evidence) -> StoreResult<()> {
        let payload = serde_json::to_string(evidence).map_err(db_err)?;
        self.conn
            .execute(
                "INSERT OR IGNORE INTO evidence (id, payload_json) VALUES (?1, ?2)",
                params![evidence.id().as_str(), payload],
            )
            .map_err(db_err)?;
        Ok(())
    }

    fn get_evidence(&self, id: &EvidenceId) -> StoreResult<Option<Evidence>> {
        optional_row(
            &self.conn,
            "SELECT payload_json FROM evidence WHERE id = ?1",
            params![id.as_str()],
            |row| json_column(row, 0),
        )
    }

    fn unreferenced_blobs(&self) -> StoreResult<Vec<BlobId>> {
        rows(
            &self.conn,
            "SELECT id FROM image_blobs
             WHERE id NOT IN (SELECT image_blob_id FROM cells WHERE image_blob_id IS NOT NULL)
               AND id NOT IN (SELECT image_blob_id FROM cache_entries WHERE image_blob_id IS NOT NULL)
             ORDER BY id",
            [],
            |row| BlobId::parse(column::<String>(row, 0)?).map_err(db_err),
        )
    }

    fn delete_blob(&mut self, id: &BlobId) -> StoreResult<()> {
        self.conn
            .execute(
                "DELETE FROM image_blobs WHERE id = ?1",
                params![id.as_str()],
            )
            .map_err(db_err)?;
        match fs::remove_file(self.blob_path(id)) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
            Err(err) => Err(db_err(err)),
        }
    }
}
