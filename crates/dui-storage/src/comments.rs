//! Owns review comments.

use super::{
    SqliteStore,
    query::{column, db_err, json_column, optional_row, rows},
};
use dui_core::{
    model::{Comment, CommentId, CommentStatus, ProjectId, RunId},
    storage::{CommentRepository, StoreResult},
};
use rusqlite::{Params, Row, params};

/// The columns `decode_comment` reads, in its order.
const COLUMNS: &str =
    "project_id, run_id, target_json, author, body, status, created_at_ms, updated_at_ms";

impl SqliteStore {
    pub fn list_comments_by_project(&self, project_id: &ProjectId) -> StoreResult<Vec<Comment>> {
        self.comments_oldest_first("WHERE project_id = ?1", params![project_id.as_str()])
    }

    pub fn list_all_comments(&self) -> StoreResult<Vec<Comment>> {
        self.comments_oldest_first("", [])
    }

    fn comments_oldest_first(
        &self,
        condition: &str,
        params: impl Params,
    ) -> StoreResult<Vec<Comment>> {
        rows(
            &self.conn,
            &format!(
                "SELECT {COLUMNS} FROM comments {condition} ORDER BY created_at_ms ASC, id ASC"
            ),
            params,
            decode_comment,
        )
    }
}

impl CommentRepository for SqliteStore {
    fn upsert_comment(&mut self, comment: &Comment) -> StoreResult<()> {
        let target_json = serde_json::to_string(comment.target()).map_err(db_err)?;
        let status = match comment.status() {
            CommentStatus::Open => "open",
            CommentStatus::Resolved => "resolved",
        };
        self.conn
            .execute(
                "INSERT INTO comments (id, project_id, run_id, target_json, author, body, status, created_at_ms, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(id) DO UPDATE SET
                   body = excluded.body,
                   status = excluded.status,
                   updated_at_ms = excluded.updated_at_ms",
                params![
                    comment.id().as_str(),
                    comment.project_id().as_str(),
                    comment.run_id().as_str(),
                    target_json,
                    comment.author(),
                    comment.body(),
                    status,
                    comment.created_at_ms(),
                    comment.updated_at_ms(),
                ],
            )
            .map_err(db_err)?;
        Ok(())
    }

    fn get_comment(&self, id: &CommentId) -> StoreResult<Option<Comment>> {
        optional_row(
            &self.conn,
            &format!("SELECT {COLUMNS} FROM comments WHERE id = ?1"),
            params![id.as_str()],
            decode_comment,
        )
    }

    fn list_comments(&self, run_id: &RunId) -> StoreResult<Vec<Comment>> {
        self.comments_oldest_first("WHERE run_id = ?1", params![run_id.as_str()])
    }
}

fn decode_comment(row: &Row<'_>) -> StoreResult<Comment> {
    let status: String = column(row, 5)?;
    let created_at_ms: i64 = column(row, 6)?;
    let updated_at_ms: i64 = column(row, 7)?;
    let mut comment = Comment::open(
        ProjectId::parse(column::<String>(row, 0)?).map_err(db_err)?,
        RunId::parse(column::<String>(row, 1)?).map_err(db_err)?,
        json_column(row, 2)?,
        column::<String>(row, 3)?,
        column::<String>(row, 4)?,
        created_at_ms,
    )
    .map_err(db_err)?;
    if status == "resolved" {
        comment.resolve(updated_at_ms).map_err(db_err)?;
    } else if updated_at_ms > created_at_ms {
        comment.resolve(updated_at_ms).map_err(db_err)?;
        comment.reopen(updated_at_ms).map_err(db_err)?;
    }
    Ok(comment)
}
