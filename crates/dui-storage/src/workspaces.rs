//! Owns the projects, worktrees and commits a run belongs to.

use super::{SqliteStore, query::db_err};
use dui_core::{
    model::{Commit, CommitId, ContentHash, Project, ProjectId, Worktree, WorktreeId},
    storage::{StoreResult, WorkspaceRepository},
};
use rusqlite::{OptionalExtension, params};

impl WorkspaceRepository for SqliteStore {
    fn upsert_project(&mut self, project: &Project) -> StoreResult<()> {
        self.conn
            .execute(
                "INSERT INTO projects (id, display_name, primary_root)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET display_name = excluded.display_name",
                params![
                    project.id().as_str(),
                    project.display_name(),
                    project.primary_root(),
                ],
            )
            .map_err(db_err)?;
        Ok(())
    }

    fn get_project(&self, id: &ProjectId) -> StoreResult<Option<Project>> {
        let row: Option<(String, String, String)> = self
            .conn
            .query_row(
                "SELECT id, display_name, primary_root FROM projects WHERE id = ?1",
                params![id.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_err)?;
        row.map(|(id, name, root)| {
            let pid = ProjectId::parse(id).map_err(db_err)?;
            Project::with_id(pid, root, name).map_err(db_err)
        })
        .transpose()
    }

    fn upsert_worktree(&mut self, worktree: &Worktree) -> StoreResult<()> {
        self.conn
            .execute(
                "INSERT INTO worktrees (id, project_id, path, app_relative, branch)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET branch = excluded.branch",
                params![
                    worktree.id().as_str(),
                    worktree.project_id().as_str(),
                    worktree.path(),
                    worktree.app_relative(),
                    worktree.branch(),
                ],
            )
            .map_err(db_err)?;
        Ok(())
    }

    fn get_worktree(&self, id: &WorktreeId) -> StoreResult<Option<Worktree>> {
        let row: Option<(String, String, String, Option<String>)> = self
            .conn
            .query_row(
                "SELECT project_id, path, app_relative, branch FROM worktrees WHERE id = ?1",
                params![id.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(db_err)?;
        row.map(|(pid, path, app_rel, branch)| {
            Worktree::new(
                ProjectId::parse(pid).map_err(db_err)?,
                path,
                app_rel,
                branch,
            )
            .map_err(db_err)
        })
        .transpose()
    }

    fn put_commit(&mut self, commit: &Commit) -> StoreResult<()> {
        self.conn
            .execute(
                "INSERT OR IGNORE INTO commits (id, project_id, git_sha, dirty, tree_digest)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    commit.id().as_str(),
                    commit.project_id().as_str(),
                    commit.git_sha(),
                    i64::from(commit.is_dirty()),
                    commit.tree_digest().map(ContentHash::as_str),
                ],
            )
            .map_err(db_err)?;
        Ok(())
    }

    fn get_commit(&self, id: &CommitId) -> StoreResult<Option<Commit>> {
        let row: Option<(String, Option<String>, i64, Option<String>)> = self
            .conn
            .query_row(
                "SELECT project_id, git_sha, dirty, tree_digest FROM commits WHERE id = ?1",
                params![id.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(db_err)?;
        row.map(|(pid, git_sha, dirty, tree_digest)| {
            let tree = tree_digest
                .map(ContentHash::parse)
                .transpose()
                .map_err(db_err)?;
            Ok(Commit::new(
                ProjectId::parse(pid).map_err(db_err)?,
                git_sha,
                dirty != 0,
                tree,
            ))
        })
        .transpose()
    }
}
