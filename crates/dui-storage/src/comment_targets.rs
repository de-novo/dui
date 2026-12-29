//! Owns the records a comment can point at, and describing them.

use super::{
    SqliteStore,
    query::{column, db_err, optional_row},
};
use dui_core::{
    model::{
        CellId, Comment, CommentTarget, EdgeEndpoint, EdgeId, RunId, Screen, ScreenId, StateId,
    },
    screen_names::OldScreenNames,
    storage::StoreResult,
};
use rusqlite::{Row, params};
use serde_json::{Value, json};
use std::fs;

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
    /// fields null. A screen that the comment's run stored under a component's name gets its
    /// route template.
    pub fn describe_comment_target(&self, comment: &Comment) -> Value {
        let mut described = self.describe_target(comment.target());
        let stored = |field: &str| {
            let path = described[field].as_str()?;
            self.is_plain_name(path).then(|| path.to_owned())
        };
        let (path, to) = (stored("path"), stored("to"));
        if path.is_none() && to.is_none() {
            return described;
        }
        let names = self.old_names(comment);
        let template = |stored: Option<String>| names.template(&stored?).map(str::to_owned);
        if let Some(path) = template(path) {
            if described["screenId"].is_string() {
                described["screenId"] = json!(Screen::derive_id(&path).as_str());
            }
            described["path"] = json!(path);
        }
        if let Some(to) = template(to) {
            described["to"] = json!(to);
        }
        described
    }

    /// Whether a stored path is no address and no name that a native project declares.
    fn is_plain_name(&self, path: &str) -> bool {
        !path.starts_with('/')
            && self
                .target_row(
                    "SELECT id FROM screens WHERE id = ?1",
                    Screen::derive_id(path).as_str(),
                    |row| column::<String>(row, 0),
                )
                .is_some()
    }

    fn old_names(&self, comment: &Comment) -> OldScreenNames {
        let graph = self
            .projects_dir
            .join(comment.project_id().as_str())
            .join("runs")
            .join(comment.run_id().as_str())
            .join("graph.json");
        let graph = fs::read(graph)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        OldScreenNames::read(&graph.unwrap_or_default())
    }

    fn describe_target(&self, target: &CommentTarget) -> Value {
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

#[cfg(test)]
mod tests {
    use super::*;
    use dui_core::{
        model::{ProjectId, ScreenOrigin},
        storage::RunRepository,
    };
    use std::path::Path;

    const TEMPLATE: &str = "/orders/:id";

    /// Imports a map of the home screen, which links to an order screen under `label`.
    fn import(store: &mut SqliteStore, home: &Path, id: &str, label: &str) {
        let project = ProjectId::from_primary_root_bytes(b"/repo");
        let dir = home.join("projects").join(project.as_str());
        let dir = dir.join("runs").join(id);
        fs::create_dir_all(&dir).unwrap();
        let snapshot = json!({"id": id, "projectId": project.as_str(), "projectRoot": "/repo"});
        let screen = |id: &str, label: &str, name: &str| {
            json!({"id": id, "kind": "screen", "label": label, "name": name,
                "location": {"file": "src/App.tsx", "line": 1}})
        };
        let mut order = screen("route-template:/orders/:id", label, "OrderPage");
        order["routeTemplate"] = json!(TEMPLATE);
        let graph = json!({"screenDiscovery": {"kind": "tsx-source"},
            "nodes": [screen("route:/", "/", "Home"), order],
            "edges": [{"kind": "linksTo", "source": "route:/",
                "target": "route-template:/orders/:id"}]});
        for (name, value) in [
            ("snapshot.json", snapshot),
            ("report.json", json!({"cells": []})),
            ("graph.json", graph),
        ] {
            fs::write(dir.join(name), value.to_string()).unwrap();
        }
        assert!(store.import_run_dir(&dir).unwrap());
    }

    fn comment(run: &str, target: CommentTarget) -> Comment {
        let project = ProjectId::from_primary_root_bytes(b"/repo");
        Comment::open(project, RunId::parse(run).unwrap(), target, "r", "Look", 1).unwrap()
    }

    fn on_screen(run: &str, path: &str) -> Comment {
        let screen_id = Screen::derive_id(path);
        comment(run, CommentTarget::Screen { screen_id })
    }

    #[test]
    fn a_screen_with_only_a_template_is_stored_under_it() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut store, _) = SqliteStore::open(tmp.path()).unwrap();
        import(&mut store, tmp.path(), "new", TEMPLATE);
        let run = store.load_run(&RunId::parse("new").unwrap()).unwrap();
        let run = run.expect("imported");
        let screens = run.screens();
        let order = screens.values().find(|s| s.path() == TEMPLATE);
        assert!(matches!(
            order.expect("the order screen").origin(),
            ScreenOrigin::Router { .. }
        ));
        assert_eq!(
            run.edges()[0].to().screen_id(),
            &Screen::derive_id(TEMPLATE)
        );
        let described = store.describe_comment_target(&on_screen("new", TEMPLATE));
        assert_eq!(described["path"], TEMPLATE);
    }

    #[test]
    fn a_comment_on_an_old_run_names_the_template() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut store, _) = SqliteStore::open(tmp.path()).unwrap();
        import(&mut store, tmp.path(), "old", "OrderPage");
        let described = store.describe_comment_target(&on_screen("old", "OrderPage"));
        assert_eq!(described["path"], TEMPLATE);
        assert_eq!(described["screenId"], Screen::derive_id(TEMPLATE).as_str());
        let run = store.load_run(&RunId::parse("old").unwrap()).unwrap();
        let edge_id = run.expect("imported").edges()[0].id().clone();
        let link = comment("old", CommentTarget::Edge { edge_id });
        let described = store.describe_comment_target(&link);
        assert_eq!(
            (&described["path"], &described["to"]),
            (&json!("/"), &json!(TEMPLATE))
        );
        // Another run, or one whose directory is gone, does not say what the name stood for.
        let gone = store.describe_comment_target(&on_screen("gone", "OrderPage"));
        assert_eq!(gone["path"], "OrderPage");
    }
}
