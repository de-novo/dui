//! SQLite + content-addressed blob adapter implementing the five `dui-core::storage`
//! repository ports behind `~/.dui/dui.db` and `~/.dui/blobs/`.

use std::os::unix::fs::DirBuilderExt;
mod archive_import;
mod archived_run;
mod blobs;
mod cache;
mod comment_targets;
mod comments;
mod migrations;
mod opening;
mod prune;
mod query;
mod runs;
#[cfg(test)]
mod test_support;
mod workspaces;

pub use archive_import::{ArchiveImport, UnreadableRun};
use dui_core::{
    model::{
        BlobId, CacheInputs, CellId, Comment, EdgeId, ProjectId, RunId, ScreenId, StateId, Width,
    },
    storage::StoreResult,
};
use opening::open_database;
use query::db_err;
use rusqlite::Connection;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub struct SqliteStore {
    conn: Connection,
    blobs_dir: PathBuf,
    projects_dir: PathBuf,
}

impl SqliteStore {
    pub fn open(dui_home: &Path) -> StoreResult<(Self, Vec<String>)> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dui_home)
            .map_err(db_err)?;
        let blobs_dir = dui_home.join("blobs");
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&blobs_dir)
            .map_err(db_err)?;
        let (conn, applied) = open_database(dui_home)?;
        let projects_dir = dui_home.join("projects");
        let store = Self {
            conn,
            blobs_dir,
            projects_dir,
        };
        Ok((store, applied))
    }
}

impl dui_ports::AppStore for SqliteStore {
    fn blob_path(&self, id: &BlobId) -> PathBuf {
        SqliteStore::blob_path(self, id)
    }

    fn link_or_copy_blob(&self, id: &BlobId, target: &Path) -> StoreResult<()> {
        SqliteStore::link_or_copy_blob(self, id, target)
    }

    fn find_previous_cache_inputs(
        &self,
        state_id: &StateId,
        width: Width,
        locale: Option<&str>,
    ) -> StoreResult<Option<CacheInputs>> {
        SqliteStore::find_previous_cache_inputs(self, state_id, width, locale)
    }

    fn import_run_dir(&mut self, run_dir: &Path) -> StoreResult<bool> {
        SqliteStore::import_run_dir(self, run_dir)
    }

    fn ensure_screen_record(&self, screen_id: &ScreenId, path: &str) -> StoreResult<()> {
        SqliteStore::ensure_screen_record(self, screen_id, path)
    }

    fn ensure_edge_record(
        &self,
        edge_id: &EdgeId,
        run_id: &RunId,
        from_screen_id: &ScreenId,
        to_screen_id: &ScreenId,
    ) -> StoreResult<()> {
        SqliteStore::ensure_edge_record(self, edge_id, run_id, from_screen_id, to_screen_id)
    }

    fn find_cell_id(
        &self,
        run_id: &RunId,
        path: &str,
        state: Option<&str>,
        width: u32,
    ) -> StoreResult<Option<CellId>> {
        SqliteStore::find_cell_id(self, run_id, path, state, width)
    }

    fn describe_comment_target(&self, comment: &Comment) -> Value {
        SqliteStore::describe_comment_target(self, comment)
    }

    fn list_comments_by_project(&self, project_id: &ProjectId) -> StoreResult<Vec<Comment>> {
        SqliteStore::list_comments_by_project(self, project_id)
    }

    fn list_all_comments(&self) -> StoreResult<Vec<Comment>> {
        SqliteStore::list_all_comments(self)
    }
}
// Trial for #3081: a draft that changes one crate.
