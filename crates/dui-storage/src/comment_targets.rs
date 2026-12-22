//! Owns the records a comment can point at, and describing them.

use super::{
    SqliteStore,
    query::{column, db_err, optional_row},
};
use dui_core::{
    model::{CellId, CommentTarget, EdgeEndpoint, EdgeId, RunId, Screen, ScreenId, StateId},
    storage::StoreResult,
};
use rusqlite::{Row, params};
use serde_json::{Value, json};

impl SqliteStore {
    pub fn ensure_screen_record(&self, screen_id: &ScreenId, path: &str) -> StoreResult<()> {
        self.conn
            .execute(
                "INSERT OR IGNORE INTO screens (id, path, origin_json) VALUES (?1, ?2, ?3)",
                params![screen_id.as_str(), path, r#"{"kind":"entry"}"#],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn ensure_edge_record(
        &self,
        edge_id: &EdgeId,
        run_id: &RunId,
        from_screen_id: &ScreenId,
        to_screen_id: &ScreenId,
    ) -> StoreResult<()> {
        let from_json = serde_json::to_string(&EdgeEndpoint::Screen {
            screen_id: from_screen_id.clone(),
        })
        .map_err(db_err)?;
        let to_json = serde_json::to_string(&EdgeEndpoint::Screen {
            screen_id: to_screen_id.clone(),
        })
        .map_err(db_err)?;
        self.conn
            .execute(
                "INSERT OR IGNORE INTO edges (id, run_id, from_json, to_json, source, trigger, selector, observed_widths_json)
                 VALUES (?1, ?2, ?3, ?4, 'extracted', NULL, NULL, '[]')",
                params![edge_id.as_str(), run_id.as_str(), from_json, to_json],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn find_cell_id(
        &self,
        run_id: &RunId,
        path: &str,
        state: Option<&str>,
        width: u32,
    ) -> StoreResult<Option<CellId>> {
        let screen_id = Screen::derive_id(path);
        let id = match state {
            Some(state) => optional_row(
                &self.conn,
                "SELECT id FROM cells WHERE run_id = ?1 AND screen_id = ?2 AND state_id = ?3 AND width_px = ?4 LIMIT 1",
                params![run_id.as_str(), screen_id.as_str(), state, i64::from(width)],
                |row| column::<String>(row, 0),
            ),
            None => optional_row(
                &self.conn,
                "SELECT id FROM cells WHERE run_id = ?1 AND screen_id = ?2 AND width_px = ?3 LIMIT 1",
                params![run_id.as_str(), screen_id.as_str(), i64::from(width)],
                |row| column::<String>(row, 0),
            ),
        }?;
        id.map(|raw| CellId::parse(raw).map_err(db_err)).transpose()
    }

    /// Describes what a comment points at. A record that is gone or cannot be read leaves its
    /// fields null.
    pub fn describe_comment_target(&self, target: &CommentTarget) -> Value {
        match target {
            CommentTarget::Screen { screen_id } => json!({
                "kind": "screen",
                "screenId": screen_id.as_str(),
                "path": self.screen_path(screen_id),
            }),
            CommentTarget::State { state_id } => self.describe_state(state_id),
            CommentTarget::Cell { cell_id } => self.describe_cell(cell_id),
            CommentTarget::Edge { edge_id } => self.describe_edge(edge_id),
        }
    }

    fn describe_state(&self, state_id: &StateId) -> Value {
        let (screen_id, path): (Option<String>, Option<String>) = self
            .target_row(
                "SELECT st.screen_id, sc.path FROM states st LEFT JOIN screens sc ON sc.id = st.screen_id WHERE st.id = ?1",
                state_id.as_str(),
                |row| Ok((Some(column(row, 0)?), column(row, 1)?)),
            )
            .unwrap_or_default();
        json!({
            "kind": "state",
            "stateId": state_id.as_str(),
            "screenId": screen_id,
            "path": path.filter(|path| !path.is_empty()),
        })
    }

    fn describe_cell(&self, cell_id: &CellId) -> Value {
        let (screen_id, state_id, width, path): (
            Option<String>,
            Option<String>,
            Option<i64>,
            Option<String>,
        ) = self
            .target_row(
                "SELECT c.screen_id, c.state_id, c.width_px, sc.path FROM cells c LEFT JOIN screens sc ON sc.id = c.screen_id WHERE c.id = ?1",
                cell_id.as_str(),
                |row| {
                    Ok((
                        Some(column(row, 0)?),
                        Some(column(row, 1)?),
                        Some(column(row, 2)?),
                        column(row, 3)?,
                    ))
                },
            )
            .unwrap_or_default();
        json!({
            "kind": "cell",
            "cellId": cell_id.as_str(),
            "screenId": screen_id,
            "stateId": state_id,
            "width": width,
            "path": path,
        })
    }

    fn describe_edge(&self, edge_id: &EdgeId) -> Value {
        let (from, to) = self
            .target_row(
                "SELECT from_json, to_json FROM edges WHERE id = ?1",
                edge_id.as_str(),
                |row| Ok((column::<String>(row, 0)?, column::<String>(row, 1)?)),
            )
            .unzip();
        let endpoint_path = |json: Option<String>| {
            let endpoint: EdgeEndpoint = serde_json::from_str(&json?).ok()?;
            self.screen_path(endpoint.screen_id())
        };
        json!({
            "kind": "transition",
            "edgeId": edge_id.as_str(),
            "path": endpoint_path(from),
            "to": endpoint_path(to),
        })
    }

    fn screen_path(&self, screen_id: &ScreenId) -> Option<String> {
        self.target_row(
            "SELECT path FROM screens WHERE id = ?1",
            screen_id.as_str(),
            |row| column(row, 0),
        )
    }

    fn target_row<T>(
        &self,
        sql: &str,
        id: &str,
        read: impl FnOnce(&Row<'_>) -> StoreResult<T>,
    ) -> Option<T> {
        optional_row(&self.conn, sql, params![id], read)
            .ok()
            .flatten()
    }
}
