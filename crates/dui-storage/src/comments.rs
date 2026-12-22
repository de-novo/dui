//! Owns review comments.

use super::{SqliteStore, query::db_err};
use dui_core::{
    model::{Comment, CommentId, ProjectId, RunId},
    storage::{CommentRepository, StoreResult},
};
use rusqlite::{OptionalExtension, params};

impl SqliteStore {
    pub fn list_comments_by_project(&self, project_id: &ProjectId) -> StoreResult<Vec<Comment>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT project_id, run_id, target_json, author, body, status, created_at_ms, updated_at_ms
                 FROM comments WHERE project_id = ?1 ORDER BY created_at_ms ASC, id ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![project_id.as_str()], |r| {
                Ok(CommentRow {
                    pid: r.get(0)?,
                    rid: r.get(1)?,
                    target_json: r.get(2)?,
                    author: r.get(3)?,
                    body: r.get(4)?,
                    status: r.get(5)?,
                    created_at_ms: r.get(6)?,
                    updated_at_ms: r.get(7)?,
                })
            })
            .map_err(db_err)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(decode_comment(row.map_err(db_err)?)?);
        }
        Ok(out)
    }

    pub fn list_all_comments(&self) -> StoreResult<Vec<Comment>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT project_id, run_id, target_json, author, body, status, created_at_ms, updated_at_ms
                 FROM comments ORDER BY created_at_ms ASC, id ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(CommentRow {
                    pid: r.get(0)?,
                    rid: r.get(1)?,
                    target_json: r.get(2)?,
                    author: r.get(3)?,
                    body: r.get(4)?,
                    status: r.get(5)?,
                    created_at_ms: r.get(6)?,
                    updated_at_ms: r.get(7)?,
                })
            })
            .map_err(db_err)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(decode_comment(row.map_err(db_err)?)?);
        }
        Ok(out)
    }
}

struct CommentRow {
    pid: String,
    rid: String,
    target_json: String,
    author: String,
    body: String,
    status: String,
    created_at_ms: i64,
    updated_at_ms: i64,
}

impl CommentRepository for SqliteStore {
    fn upsert_comment(&mut self, comment: &Comment) -> StoreResult<()> {
        let target_json = serde_json::to_string(comment.target()).map_err(db_err)?;
        let status = match comment.status() {
            dui_core::model::CommentStatus::Open => "open",
            dui_core::model::CommentStatus::Resolved => "resolved",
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
        let row = self
            .conn
            .query_row(
                "SELECT project_id, run_id, target_json, author, body, status, created_at_ms, updated_at_ms
                 FROM comments WHERE id = ?1",
                params![id.as_str()],
                |r| {
                    Ok(CommentRow {
                        pid: r.get(0)?,
                        rid: r.get(1)?,
                        target_json: r.get(2)?,
                        author: r.get(3)?,
                        body: r.get(4)?,
                        status: r.get(5)?,
                        created_at_ms: r.get(6)?,
                        updated_at_ms: r.get(7)?,
                    })
                },
            )
            .optional()
            .map_err(db_err)?;
        row.map(decode_comment).transpose()
    }

    fn list_comments(&self, run_id: &RunId) -> StoreResult<Vec<Comment>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT project_id, run_id, target_json, author, body, status, created_at_ms, updated_at_ms
                 FROM comments WHERE run_id = ?1 ORDER BY created_at_ms ASC, id ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![run_id.as_str()], |r| {
                Ok(CommentRow {
                    pid: r.get(0)?,
                    rid: r.get(1)?,
                    target_json: r.get(2)?,
                    author: r.get(3)?,
                    body: r.get(4)?,
                    status: r.get(5)?,
                    created_at_ms: r.get(6)?,
                    updated_at_ms: r.get(7)?,
                })
            })
            .map_err(db_err)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(decode_comment(row.map_err(db_err)?)?);
        }
        Ok(out)
    }
}

fn decode_comment(row: CommentRow) -> StoreResult<Comment> {
    let mut comment = Comment::open(
        ProjectId::parse(row.pid).map_err(db_err)?,
        RunId::parse(row.rid).map_err(db_err)?,
        serde_json::from_str(&row.target_json).map_err(db_err)?,
        row.author,
        row.body,
        row.created_at_ms,
    )
    .map_err(db_err)?;
    if row.status == "resolved" {
        comment.resolve(row.updated_at_ms).map_err(db_err)?;
    } else if row.updated_at_ms > row.created_at_ms {
        comment.resolve(row.updated_at_ms).map_err(db_err)?;
        comment.reopen(row.updated_at_ms).map_err(db_err)?;
    }
    Ok(comment)
}
