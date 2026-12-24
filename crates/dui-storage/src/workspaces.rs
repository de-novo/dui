//! Owns the projects, worktrees and commits a run belongs to.

use super::{
    SqliteStore,
    query::{column, db_err, id_column, optional_row},
};
use dui_core::{
    model::{Commit, CommitId, ContentHash, Project, ProjectId, Worktree, WorktreeId},
    storage::{StoreResult, WorkspaceRepository},
};
use rusqlite::params;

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
        optional_row(
            &self.conn,
            "SELECT id, display_name, primary_root FROM projects WHERE id = ?1",
            params![id.as_str()],
            |row| {
                let id = ProjectId::parse(column::<String>(row, 0)?).map_err(db_err)?;
                let name: String = column(row, 1)?;
                let root: String = column(row, 2)?;
                Project::with_id(id, root, name).map_err(db_err)
            },
        )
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
        optional_row(
            &self.conn,
            "SELECT project_id, path, app_relative, branch FROM worktrees WHERE id = ?1",
            params![id.as_str()],
            |row| {
                Worktree::new(
                    ProjectId::parse(column::<String>(row, 0)?).map_err(db_err)?,
                    column::<String>(row, 1)?,
                    column::<String>(row, 2)?,
                    column(row, 3)?,
                )
                .map_err(db_err)
            },
        )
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
        optional_row(
            &self.conn,
            "SELECT project_id, git_sha, dirty, tree_digest FROM commits WHERE id = ?1",
            params![id.as_str()],
            |row| {
                Ok(Commit::new(
                    ProjectId::parse(column::<String>(row, 0)?).map_err(db_err)?,
                    column(row, 1)?,
                    column::<i64>(row, 2)? != 0,
                    id_column(row, 3, ContentHash::parse)?,
                ))
            },
        )
    }
}
