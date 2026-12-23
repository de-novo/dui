//! Owns saving, loading and listing runs with their screens, states, cells and edges.

use super::{
    SqliteStore, UnreadableRun,
    query::{column, db_err, exists, id_column, json_column, optional_row, rows},
};
use dui_core::{
    model::{
        BlobId, Cell, CellStatus, CommitId, CoverageSummary, Edge, EdgeSource, EvidenceId,
        ProjectId, Run, RunAggregate, RunId, Screen, ScreenId, State, StateId, Width, WorktreeId,
        capture::is_uncaptured_reason,
    },
    storage::{RunFilter, RunRepository, RunSummary, StoreError, StoreResult},
};
use rusqlite::{Connection, Row, TransactionBehavior, params};
use std::collections::BTreeSet;

impl SqliteStore {
    pub fn has_run(&self, id: &RunId) -> StoreResult<bool> {
        run_exists(&self.conn, id)
    }

    /// Lists runs as `list_runs` does, and apart from them those whose records cannot be read.
    pub fn list_readable_runs(
        &self,
        filter: &RunFilter,
    ) -> StoreResult<(Vec<RunSummary>, Vec<UnreadableRun>)> {
        let mut summaries = Vec::new();
        let mut unreadable = Vec::new();
        self.each_run(filter, |row, summary| {
            match summary {
                Ok(summary) => summaries.push(summary),
                Err(error) => unreadable.push(UnreadableRun {
                    project_id: column(row, 1)?,
                    id: column(row, 0)?,
                    reason: error.to_string(),
                }),
            }
            Ok(filter.limit.is_none_or(|limit| summaries.len() < limit))
        })?;
        Ok((summaries, unreadable))
    }

    /// Calls `visit` with each run of the filter, newest first, until it answers `false`.
    fn each_run(
        &self,
        filter: &RunFilter,
        mut visit: impl FnMut(&Row<'_>, StoreResult<RunSummary>) -> StoreResult<bool>,
    ) -> StoreResult<()> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT r.id, r.project_id, r.worktree_id, r.commit_id, r.kind_json,
                        r.created_at_ms, r.environment_json, r.source_files_json,
                        p.display_name, COALESCE(r.branch, w.branch), c.git_sha, c.dirty
                 FROM runs r
                 INNER JOIN projects p ON p.id = r.project_id
                 INNER JOIN worktrees w ON w.id = r.worktree_id
                 INNER JOIN commits c ON c.id = r.commit_id
                 WHERE (?1 IS NULL OR r.project_id = ?1)
                   AND (?2 IS NULL OR r.worktree_id = ?2)
                   AND (?3 IS NULL OR COALESCE(r.branch, w.branch) = ?3)
                 ORDER BY r.created_at_ms DESC, r.id DESC",
            )
            .map_err(db_err)?;
        let mut found = statement
            .query(params![
                filter.project_id.as_ref().map(ProjectId::as_str),
                filter.worktree_id.as_ref().map(WorktreeId::as_str),
                filter.branch.as_deref(),
            ])
            .map_err(db_err)?;

        while let Some(row) = found.next().map_err(db_err)? {
            if !visit(row, self.run_summary(row))? {
                break;
            }
        }
        Ok(())
    }

    fn run_summary(&self, row: &Row<'_>) -> StoreResult<RunSummary> {
        let run = decode_run(row)?;
        Ok(RunSummary {
            coverage: self.coverage_for_run(run.id())?,
            run,
            project_name: column(row, 8)?,
            branch: column(row, 9)?,
            commit_sha: column(row, 10)?,
            dirty: column::<i64>(row, 11)? != 0,
        })
    }

    fn coverage_for_run(&self, run_id: &RunId) -> StoreResult<CoverageSummary> {
        let statuses: Vec<CellStatus> = rows(
            &self.conn,
            "SELECT status_json FROM cells WHERE run_id = ?1",
            params![run_id.as_str()],
            |row| json_column(row, 0),
        )?;
        let mut summary = CoverageSummary::default();
        for status in statuses {
            summary.total += 1;
            summary.planned += 1;
            match status {
                CellStatus::Verified => {
                    summary.verified += 1;
                    summary.captured += 1;
                    summary.captured_renderable += 1;
                    summary.renderable += 1;
                }
                CellStatus::Unverified { ref reason } => {
                    summary.renderable += 1;
                    if is_uncaptured_reason(reason.as_str()) {
                        summary.not_captured += 1;
                    } else {
                        summary.unverified += 1;
                        summary.captured += 1;
                        summary.captured_renderable += 1;
                    }
                }
                CellStatus::Unrenderable { .. } => {
                    summary.unrenderable += 1;
                }
            }
        }
        Ok(summary)
    }
}

impl RunRepository for SqliteStore {
    fn save_run(&mut self, aggregate: &RunAggregate) -> StoreResult<()> {
        let run = aggregate.run();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_err)?;
        if run_exists(&tx, run.id())? {
            return Err(StoreError::Conflict(format!(
                "run {} already exists",
                run.id()
            )));
        }
        insert_run(&tx, run)?;
        for screen in aggregate.screens().values() {
            insert_screen(&tx, run.id(), screen)?;
        }
        for state in aggregate.states().values() {
            insert_state(&tx, run.id(), state)?;
        }
        for cell in aggregate.cells() {
            insert_cell(&tx, cell)?;
        }
        for edge in aggregate.edges() {
            insert_edge(&tx, edge)?;
        }
        tx.commit().map_err(db_err)
    }

    fn load_run(&self, id: &RunId) -> StoreResult<Option<RunAggregate>> {
        let run = optional_row(
            &self.conn,
            "SELECT id, project_id, worktree_id, commit_id, kind_json, created_at_ms, environment_json, source_files_json
             FROM runs WHERE id = ?1",
            params![id.as_str()],
            decode_run,
        )?;
        let Some(run) = run else {
            return Ok(None);
        };
        RunAggregate::publish(
            run,
            load_screens(&self.conn, id)?,
            load_states(&self.conn, id)?,
            load_cells(&self.conn, id)?,
            load_edges(&self.conn, id)?,
        )
        .map(Some)
        .map_err(db_err)
    }

    fn list_runs(&self, filter: &RunFilter) -> StoreResult<Vec<RunSummary>> {
        let mut summaries = Vec::new();
        self.each_run(filter, |_, summary| {
            summaries.push(summary?);
            Ok(filter.limit.is_none_or(|limit| summaries.len() < limit))
        })?;
        Ok(summaries)
    }
}

fn run_exists(conn: &Connection, id: &RunId) -> StoreResult<bool> {
    exists(
        conn,
        "SELECT 1 FROM runs WHERE id = ?1",
        params![id.as_str()],
    )
}

fn insert_run(conn: &Connection, run: &Run) -> StoreResult<()> {
    let kind_json = serde_json::to_string(run.kind()).map_err(db_err)?;
    let env_json = serde_json::to_string(run.environment()).map_err(db_err)?;
    let files_json = serde_json::to_string(run.source_files()).map_err(db_err)?;
    let branch: Option<String> = optional_row(
        conn,
        "SELECT branch FROM worktrees WHERE id = ?1",
        params![run.worktree_id().as_str()],
        |row| column(row, 0),
    )?
    .flatten();
    conn.execute(
        "INSERT INTO runs (id, project_id, worktree_id, commit_id, kind_json, created_at_ms, environment_json, source_files_json, branch)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            run.id().as_str(),
            run.project_id().as_str(),
            run.worktree_id().as_str(),
            run.commit_id().as_str(),
            kind_json,
            run.created_at_ms(),
            env_json,
            files_json,
            branch,
        ],
    )
    .map_err(db_err)?;
    Ok(())
}

fn insert_screen(conn: &Connection, run_id: &RunId, screen: &Screen) -> StoreResult<()> {
    let origin_json = serde_json::to_string(screen.origin()).map_err(db_err)?;
    conn.execute(
        "INSERT OR IGNORE INTO screens (id, path, origin_json) VALUES (?1, ?2, ?3)",
        params![screen.id().as_str(), screen.path(), origin_json],
    )
    .map_err(db_err)?;
    conn.execute(
        "INSERT OR IGNORE INTO run_screens (run_id, screen_id) VALUES (?1, ?2)",
        params![run_id.as_str(), screen.id().as_str()],
    )
    .map_err(db_err)?;
    Ok(())
}

fn insert_state(conn: &Connection, run_id: &RunId, state: &State) -> StoreResult<()> {
    let inputs_json = serde_json::to_string(state.inputs()).map_err(db_err)?;
    conn.execute(
        "INSERT OR IGNORE INTO states (id, screen_id, scenario, locale, inputs_json, plan_index)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            state.id().as_str(),
            state.screen_id().as_str(),
            state.scenario(),
            state.locale(),
            inputs_json,
            i64::from(state.plan_index()),
        ],
    )
    .map_err(db_err)?;
    conn.execute(
        "INSERT OR IGNORE INTO run_states (run_id, state_id) VALUES (?1, ?2)",
        params![run_id.as_str(), state.id().as_str()],
    )
    .map_err(db_err)?;
    Ok(())
}

fn insert_cell(conn: &Connection, cell: &Cell) -> StoreResult<()> {
    let status_json = serde_json::to_string(cell.status()).map_err(db_err)?;
    let cache_json = cell
        .cache()
        .map(serde_json::to_string)
        .transpose()
        .map_err(db_err)?;
    conn.execute(
        "INSERT INTO cells (id, run_id, screen_id, state_id, width_px, locale, status_json, image_blob_id, evidence_id, cache_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            cell.id().as_str(),
            cell.run_id().as_str(),
            cell.screen_id().as_str(),
            cell.state_id().as_str(),
            i64::from(cell.width().pixels()),
            cell.locale(),
            status_json,
            cell.image_blob().map(BlobId::as_str),
            cell.evidence_id().map(EvidenceId::as_str),
            cache_json,
        ],
    )
    .map_err(db_err)?;
    Ok(())
}

fn insert_edge(conn: &Connection, edge: &Edge) -> StoreResult<()> {
    let from_json = serde_json::to_string(edge.from()).map_err(db_err)?;
    let to_json = serde_json::to_string(edge.to()).map_err(db_err)?;
    let source = match edge.source() {
        EdgeSource::Extracted => "extracted",
        EdgeSource::Inferred => "inferred",
        EdgeSource::Verified => "verified",
    };
    let widths_json = serde_json::to_string(edge.observed_widths()).map_err(db_err)?;
    conn.execute(
        "INSERT INTO edges (id, run_id, from_json, to_json, source, trigger, selector, observed_widths_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            edge.id().as_str(),
            edge.run_id().as_str(),
            from_json,
            to_json,
            source,
            Option::<&str>::None,
            edge.selector(),
            widths_json,
        ],
    )
    .map_err(db_err)?;
    Ok(())
}

/// Reads a run from its first eight columns: id, project, worktree, commit, kind, creation
/// time, environment and source files.
fn decode_run(row: &Row<'_>) -> StoreResult<Run> {
    Ok(Run::new(
        RunId::parse(column::<String>(row, 0)?).map_err(db_err)?,
        ProjectId::parse(column::<String>(row, 1)?).map_err(db_err)?,
        WorktreeId::parse(column::<String>(row, 2)?).map_err(db_err)?,
        CommitId::parse(column::<String>(row, 3)?).map_err(db_err)?,
        json_column(row, 4)?,
        column(row, 5)?,
        json_column(row, 6)?,
        json_column(row, 7)?,
    ))
}

fn load_screens(conn: &Connection, run_id: &RunId) -> StoreResult<Vec<Screen>> {
    rows(
        conn,
        "SELECT s.path, s.origin_json FROM screens s
         INNER JOIN run_screens rs ON rs.screen_id = s.id
         WHERE rs.run_id = ?1 ORDER BY s.path",
        params![run_id.as_str()],
        |row| Screen::new(column::<String>(row, 0)?, json_column(row, 1)?).map_err(db_err),
    )
}

fn load_states(conn: &Connection, run_id: &RunId) -> StoreResult<Vec<State>> {
    rows(
        conn,
        "SELECT st.id, st.screen_id, st.scenario, st.locale, st.inputs_json, st.plan_index
         FROM states st
         INNER JOIN run_states rs ON rs.state_id = st.id
         WHERE rs.run_id = ?1 ORDER BY st.plan_index, st.id",
        params![run_id.as_str()],
        |row| {
            State::with_id(
                StateId::parse(column::<String>(row, 0)?).map_err(db_err)?,
                ScreenId::parse(column::<String>(row, 1)?).map_err(db_err)?,
                column::<String>(row, 2)?,
                column(row, 3)?,
                json_column(row, 4)?,
                column::<i64>(row, 5)? as u32,
            )
            .map_err(db_err)
        },
    )
}

fn load_cells(conn: &Connection, run_id: &RunId) -> StoreResult<Vec<Cell>> {
    rows(
        conn,
        "SELECT screen_id, state_id, width_px, locale, status_json, image_blob_id, evidence_id, cache_json
         FROM cells WHERE run_id = ?1 ORDER BY id",
        params![run_id.as_str()],
        |row| {
            Cell::new(
                run_id.clone(),
                ScreenId::parse(column::<String>(row, 0)?).map_err(db_err)?,
                StateId::parse(column::<String>(row, 1)?).map_err(db_err)?,
                Width::new(column::<i64>(row, 2)? as u32).map_err(db_err)?,
                column(row, 3)?,
                json_column(row, 4)?,
                id_column(row, 5, BlobId::parse)?,
                id_column(row, 6, EvidenceId::parse)?,
                column::<Option<String>>(row, 7)?
                    .map(|json| serde_json::from_str(&json))
                    .transpose()
                    .map_err(db_err)?,
            )
            .map_err(db_err)
        },
    )
}

fn load_edges(conn: &Connection, run_id: &RunId) -> StoreResult<Vec<Edge>> {
    rows(
        conn,
        "SELECT from_json, to_json, source, trigger, selector, observed_widths_json
         FROM edges WHERE run_id = ?1 ORDER BY id",
        params![run_id.as_str()],
        |row| {
            let from = json_column(row, 0)?;
            let to = json_column(row, 1)?;
            let source = EdgeSource::from_wire(&column::<String>(row, 2)?).map_err(db_err)?;
            let selector = column(row, 4)?;
            let widths: BTreeSet<Width> = json_column(row, 5)?;
            match source {
                EdgeSource::Extracted => {
                    Ok(Edge::discovered(run_id.clone(), from, to, selector, widths))
                }
                EdgeSource::Inferred => {
                    Ok(Edge::inferred(run_id.clone(), from, to, column(row, 3)?))
                }
                EdgeSource::Verified => {
                    Edge::discovered(run_id.clone(), from, to, selector, widths.clone())
                        .confirm_by_replay(run_id.clone(), widths)
                        .map_err(db_err)
                }
            }
        },
    )
}
