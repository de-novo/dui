//! Totals of a run.

use super::super::{DomainError, ScreenId, StateId};
use super::cell::{Cell, CellStatus, is_uncaptured_reason};
use super::edge::Edge;
use super::run::Run;
use super::screen::{Screen, State};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Pure deterministic coverage fold over a run's cells.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageSummary {
    #[serde(default)]
    pub planned: usize,
    #[serde(default)]
    pub captured: usize,
    #[serde(default)]
    pub captured_renderable: usize,
    #[serde(default)]
    pub not_captured: usize,
    pub verified: usize,
    pub unverified: usize,
    pub unrenderable: usize,
    pub renderable: usize,
    pub total: usize,
}

impl CoverageSummary {
    pub fn from_cells(cells: &[Cell]) -> Self {
        let mut summary = Self::default();
        for cell in cells {
            summary.total += 1;
            summary.planned += 1;
            match cell.status() {
                CellStatus::Verified => {
                    summary.verified += 1;
                    summary.captured += 1;
                    summary.captured_renderable += 1;
                    summary.renderable += 1;
                }
                CellStatus::Unverified { reason } => {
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
        summary
    }
}

/// Aggregate root for one published capture, replay, or live-saved run.
/// Guarantees referential consistency across all owned cells, edges, screens, and states.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunAggregate {
    pub(super) run: Run,
    screens: BTreeMap<ScreenId, Screen>,
    states: BTreeMap<StateId, State>,
    cells: Vec<Cell>,
    edges: Vec<Edge>,
}

impl RunAggregate {
    pub fn publish(
        run: Run,
        screens: Vec<Screen>,
        states: Vec<State>,
        cells: Vec<Cell>,
        edges: Vec<Edge>,
    ) -> Result<Self, DomainError> {
        let screen_map: BTreeMap<ScreenId, Screen> =
            screens.into_iter().map(|s| (s.id().clone(), s)).collect();
        let state_map: BTreeMap<StateId, State> =
            states.into_iter().map(|s| (s.id().clone(), s)).collect();
        for state in state_map.values() {
            if !screen_map.contains_key(state.screen_id()) {
                return Err(DomainError::MissingReference("screen"));
            }
        }
        let mut seen_cells = BTreeSet::new();
        for cell in &cells {
            if cell.run_id() != run.id() {
                return Err(DomainError::AggregateRunMismatch("cell"));
            }
            if !screen_map.contains_key(cell.screen_id()) {
                return Err(DomainError::MissingReference("screen"));
            }
            let Some(state) = state_map.get(cell.state_id()) else {
                return Err(DomainError::MissingReference("state"));
            };
            if state.screen_id() != cell.screen_id() {
                return Err(DomainError::StateScreenMismatch);
            }
            if !seen_cells.insert(cell.id().clone()) {
                return Err(DomainError::DuplicateCellId);
            }
        }
        for edge in &edges {
            if edge.run_id() != run.id() {
                return Err(DomainError::AggregateRunMismatch("edge"));
            }
            for endpoint in [edge.from(), edge.to()] {
                if !screen_map.contains_key(endpoint.screen_id()) {
                    return Err(DomainError::MissingReference("edge screen"));
                }
                if let Some(state_id) = endpoint.state_id()
                    && !state_map.contains_key(state_id)
                {
                    return Err(DomainError::MissingReference("edge state"));
                }
            }
        }
        Ok(Self {
            run,
            screens: screen_map,
            states: state_map,
            cells,
            edges,
        })
    }

    pub fn run(&self) -> &Run {
        &self.run
    }

    pub fn screens(&self) -> &BTreeMap<ScreenId, Screen> {
        &self.screens
    }

    pub fn states(&self) -> &BTreeMap<StateId, State> {
        &self.states
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    pub fn coverage(&self) -> CoverageSummary {
        CoverageSummary::from_cells(&self.cells)
    }

    pub fn cells_for_screen(&self, screen_id: &ScreenId) -> Vec<&Cell> {
        self.cells
            .iter()
            .filter(|c| c.screen_id() == screen_id)
            .collect()
    }
}
