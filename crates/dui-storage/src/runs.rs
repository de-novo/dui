//! Owns saving, loading and listing runs with their screens, states, cells and edges.

use super::{SqliteStore, query::db_err};
use dui_core::{
    model::{
        BlobId, CacheOutcome, Cell, CellStatus, CommitId, CoverageSummary, Edge, EdgeEndpoint,
        EdgeSource, EvidenceId, ProjectId, Run, RunAggregate, RunId, Screen, ScreenOrigin, State,
        StateId, Width, WorktreeId,
    },
    storage::{RunFilter, RunRepository, RunSummary, StoreError, StoreResult},
};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

impl SqliteStore {
    pub fn has_run(&self, id: &RunId) -> StoreResult<bool> {
        let exists: Option<i64> = self
            .conn
            .query_row(
                "SELECT 1 FROM runs WHERE id = ?1",
                params![id.as_str()],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_err)?;
        Ok(exists.is_some())
    }

    fn coverage_for_run(&self, run_id: &RunId) -> StoreResult<CoverageSummary> {
        let mut stmt = self
            .conn
            .prepare("SELECT status_json FROM cells WHERE run_id = ?1")
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![run_id.as_str()], |r| r.get::<_, String>(0))
            .map_err(db_err)?;
        let mut summary = CoverageSummary::default();
        for row in rows {
            let status: CellStatus = serde_json::from_str(&row.map_err(db_err)?).map_err(db_err)?;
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
                    if dui_core::model::capture::is_uncaptured_reason(reason.as_str()) {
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

        let exists: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM runs WHERE id = ?1",
                params![run.id().as_str()],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        if exists.is_some() {
            return Err(StoreError::Conflict(format!(
                "run {} already exists",
                run.id()
            )));
        }

        let kind_json = serde_json::to_string(run.kind()).map_err(db_err)?;
        let env_json = serde_json::to_string(run.environment()).map_err(db_err)?;
        let files_json = serde_json::to_string(run.source_files()).map_err(db_err)?;
        let run_branch: Option<String> = tx
            .query_row(
                "SELECT branch FROM worktrees WHERE id = ?1",
                params![run.worktree_id().as_str()],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_err)?
            .flatten();
        tx.execute(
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
                run_branch,
            ],
        )
        .map_err(db_err)?;

        for screen in aggregate.screens().values() {
            let origin_json = serde_json::to_string(screen.origin()).map_err(db_err)?;
            tx.execute(
                "INSERT OR IGNORE INTO screens (id, path, origin_json) VALUES (?1, ?2, ?3)",
                params![screen.id().as_str(), screen.path(), origin_json],
            )
            .map_err(db_err)?;
            tx.execute(
                "INSERT OR IGNORE INTO run_screens (run_id, screen_id) VALUES (?1, ?2)",
                params![run.id().as_str(), screen.id().as_str()],
            )
            .map_err(db_err)?;
        }

        for state in aggregate.states().values() {
            let inputs_json = serde_json::to_string(state.inputs()).map_err(db_err)?;
            tx.execute(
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
            tx.execute(
                "INSERT OR IGNORE INTO run_states (run_id, state_id) VALUES (?1, ?2)",
                params![run.id().as_str(), state.id().as_str()],
            )
            .map_err(db_err)?;
        }

        for cell in aggregate.cells() {
            let status_json = serde_json::to_string(cell.status()).map_err(db_err)?;
            let cache_json = cell
                .cache()
                .map(serde_json::to_string)
                .transpose()
                .map_err(db_err)?;
            tx.execute(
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
        }

        for edge in aggregate.edges() {
            let from_json = serde_json::to_string(edge.from()).map_err(db_err)?;
            let to_json = serde_json::to_string(edge.to()).map_err(db_err)?;
            let source = match edge.source() {
                EdgeSource::Extracted => "extracted",
                EdgeSource::Inferred => "inferred",
                EdgeSource::Verified => "verified",
            };
            let widths_json = serde_json::to_string(edge.observed_widths()).map_err(db_err)?;
            tx.execute(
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
        }

        tx.commit().map_err(db_err)?;
        Ok(())
    }

    fn load_run(&self, id: &RunId) -> StoreResult<Option<RunAggregate>> {
        let run_row: Option<(String, String, String, String, i64, String, String)> = self
            .conn
            .query_row(
                "SELECT project_id, worktree_id, commit_id, kind_json, created_at_ms, environment_json, source_files_json
                 FROM runs WHERE id = ?1",
                params![id.as_str()],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                    ))
                },
            )
            .optional()
            .map_err(db_err)?;
        let Some((pid, wid, cid, kind_json, created_at_ms, env_json, files_json)) = run_row else {
            return Ok(None);
        };
        let run = Run::new(
            id.clone(),
            ProjectId::parse(pid).map_err(db_err)?,
            WorktreeId::parse(wid).map_err(db_err)?,
            CommitId::parse(cid).map_err(db_err)?,
            serde_json::from_str(&kind_json).map_err(db_err)?,
            created_at_ms,
            serde_json::from_str(&env_json).map_err(db_err)?,
            serde_json::from_str(&files_json).map_err(db_err)?,
        );

        let mut screens = Vec::new();
        {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT s.path, s.origin_json FROM screens s
                     INNER JOIN run_screens rs ON rs.screen_id = s.id
                     WHERE rs.run_id = ?1 ORDER BY s.path",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![id.as_str()], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })
                .map_err(db_err)?;
            for row in rows {
                let (path, origin_json) = row.map_err(db_err)?;
                let origin: ScreenOrigin = serde_json::from_str(&origin_json).map_err(db_err)?;
                screens.push(Screen::new(path, origin).map_err(db_err)?);
            }
        }

        let mut states = Vec::new();
        {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT st.id, st.screen_id, st.scenario, st.locale, st.inputs_json, st.plan_index
                     FROM states st
                     INNER JOIN run_states rs ON rs.state_id = st.id
                     WHERE rs.run_id = ?1 ORDER BY st.plan_index, st.id",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![id.as_str()], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, i64>(5)?,
                    ))
                })
                .map_err(db_err)?;
            for row in rows {
                let (sid, screen_id, scenario, locale, inputs_json, plan_index) =
                    row.map_err(db_err)?;
                let inputs: BTreeMap<String, Value> =
                    serde_json::from_str(&inputs_json).map_err(db_err)?;
                states.push(
                    State::with_id(
                        StateId::parse(sid).map_err(db_err)?,
                        dui_core::model::ScreenId::parse(screen_id).map_err(db_err)?,
                        scenario,
                        locale,
                        inputs,
                        plan_index as u32,
                    )
                    .map_err(db_err)?,
                );
            }
        }

        let mut cells = Vec::new();
        {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT screen_id, state_id, width_px, locale, status_json, image_blob_id, evidence_id, cache_json
                     FROM cells WHERE run_id = ?1 ORDER BY id",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![id.as_str()], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, Option<String>>(5)?,
                        r.get::<_, Option<String>>(6)?,
                        r.get::<_, Option<String>>(7)?,
                    ))
                })
                .map_err(db_err)?;
            for row in rows {
                let (
                    screen_id,
                    state_id,
                    width_px,
                    locale,
                    status_json,
                    blob_id,
                    ev_id,
                    cache_json,
                ) = row.map_err(db_err)?;
                let status: CellStatus = serde_json::from_str(&status_json).map_err(db_err)?;
                let cache: Option<CacheOutcome> = cache_json
                    .map(|j| serde_json::from_str(&j))
                    .transpose()
                    .map_err(db_err)?;
                cells.push(
                    Cell::new(
                        id.clone(),
                        dui_core::model::ScreenId::parse(screen_id).map_err(db_err)?,
                        StateId::parse(state_id).map_err(db_err)?,
                        Width::new(width_px as u32).map_err(db_err)?,
                        locale,
                        status,
                        blob_id.map(BlobId::parse).transpose().map_err(db_err)?,
                        ev_id.map(EvidenceId::parse).transpose().map_err(db_err)?,
                        cache,
                    )
                    .map_err(db_err)?,
                );
            }
        }

        let mut edges = Vec::new();
        {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT from_json, to_json, source, trigger, selector, observed_widths_json
                     FROM edges WHERE run_id = ?1 ORDER BY id",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![id.as_str()], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, String>(5)?,
                    ))
                })
                .map_err(db_err)?;
            for row in rows {
                let (from_json, to_json, source_raw, trigger, selector, widths_json) =
                    row.map_err(db_err)?;
                let from: EdgeEndpoint = serde_json::from_str(&from_json).map_err(db_err)?;
                let to: EdgeEndpoint = serde_json::from_str(&to_json).map_err(db_err)?;
                let source = EdgeSource::from_wire(&source_raw).map_err(db_err)?;
                let widths: BTreeSet<Width> = serde_json::from_str(&widths_json).map_err(db_err)?;
                let edge = match source {
                    EdgeSource::Extracted => {
                        Edge::discovered(id.clone(), from, to, selector, widths)
                    }
                    EdgeSource::Inferred => Edge::inferred(id.clone(), from, to, trigger),
                    EdgeSource::Verified => {
                        Edge::discovered(id.clone(), from, to, selector, widths.clone())
                            .confirm_by_replay(id.clone(), widths)
                            .map_err(db_err)?
                    }
                };
                edges.push(edge);
            }
        }

        RunAggregate::publish(run, screens, states, cells, edges)
            .map(Some)
            .map_err(db_err)
    }

    fn list_runs(&self, filter: &RunFilter) -> StoreResult<Vec<RunSummary>> {
        let mut stmt = self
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

        let rows = stmt
            .query_map(
                params![
                    filter.project_id.as_ref().map(ProjectId::as_str),
                    filter.worktree_id.as_ref().map(WorktreeId::as_str),
                    filter.branch.as_deref(),
                ],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, i64>(5)?,
                        r.get::<_, String>(6)?,
                        r.get::<_, String>(7)?,
                        r.get::<_, String>(8)?,
                        r.get::<_, Option<String>>(9)?,
                        r.get::<_, Option<String>>(10)?,
                        r.get::<_, i64>(11)?,
                    ))
                },
            )
            .map_err(db_err)?;

        let mut summaries = Vec::new();
        for row in rows {
            let (
                id,
                pid,
                wid,
                cid,
                kind_json,
                created_at_ms,
                env_json,
                files_json,
                project_name,
                branch,
                commit_sha,
                dirty,
            ) = row.map_err(db_err)?;
            let run_id = RunId::parse(id).map_err(db_err)?;
            let coverage = self.coverage_for_run(&run_id)?;
            let run = Run::new(
                run_id,
                ProjectId::parse(pid).map_err(db_err)?,
                WorktreeId::parse(wid).map_err(db_err)?,
                CommitId::parse(cid).map_err(db_err)?,
                serde_json::from_str(&kind_json).map_err(db_err)?,
                created_at_ms,
                serde_json::from_str(&env_json).map_err(db_err)?,
                serde_json::from_str(&files_json).map_err(db_err)?,
            );
            summaries.push(RunSummary {
                run,
                project_name,
                branch,
                commit_sha,
                dirty: dirty != 0,
                coverage,
            });
            if let Some(limit) = filter.limit
                && summaries.len() >= limit
            {
                break;
            }
        }
        Ok(summaries)
    }
}
