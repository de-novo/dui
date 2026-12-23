//! Edges between screens.

use super::super::{DomainError, EdgeId, RunId, ScreenId, StateId, Width};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Pure algebraic provenance for a transition edge.
/// Discovery alone yields `Extracted`; only replay confirmation produces `Verified`.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EdgeSource {
    Extracted,
    Inferred,
    Verified,
}

impl EdgeSource {
    pub fn from_wire(source: &str) -> Result<Self, DomainError> {
        match source {
            "extracted" => Ok(Self::Extracted),
            "inferred" => Ok(Self::Inferred),
            "verified" => Ok(Self::Verified),
            other => Err(DomainError::UnknownEdgeSource(other.to_owned())),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum EdgeEndpoint {
    Screen {
        screen_id: ScreenId,
    },
    State {
        screen_id: ScreenId,
        state_id: StateId,
    },
}

impl EdgeEndpoint {
    pub fn screen_id(&self) -> &ScreenId {
        match self {
            Self::Screen { screen_id } | Self::State { screen_id, .. } => screen_id,
        }
    }

    pub fn state_id(&self) -> Option<&StateId> {
        match self {
            Self::Screen { .. } => None,
            Self::State { state_id, .. } => Some(state_id),
        }
    }
}

/// Transition edge owned by a `RunAggregate`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Edge {
    pub(super) id: EdgeId,
    pub(super) run_id: RunId,
    pub(super) from: EdgeEndpoint,
    pub(super) to: EdgeEndpoint,
    pub(super) source: EdgeSource,
    trigger: Option<String>,
    pub(super) selector: Option<String>,
    observed_widths: BTreeSet<Width>,
}

impl Edge {
    pub fn discovered(
        run_id: RunId,
        from: EdgeEndpoint,
        to: EdgeEndpoint,
        selector: Option<String>,
        observed_widths: BTreeSet<Width>,
    ) -> Self {
        let id = EdgeId::derive(&json!([
            run_id,
            from,
            to,
            EdgeSource::Extracted,
            Value::Null
        ]));
        Self {
            id,
            run_id,
            from,
            to,
            source: EdgeSource::Extracted,
            trigger: None,
            selector,
            observed_widths,
        }
    }

    pub fn inferred(
        run_id: RunId,
        from: EdgeEndpoint,
        to: EdgeEndpoint,
        trigger: Option<String>,
    ) -> Self {
        let id = EdgeId::derive(&json!([run_id, from, to, EdgeSource::Inferred, trigger]));
        Self {
            id,
            run_id,
            from,
            to,
            source: EdgeSource::Inferred,
            trigger,
            selector: None,
            observed_widths: BTreeSet::new(),
        }
    }

    /// Promotes a discovered or inferred edge to `EdgeSource::Verified` after replay confirms it.
    pub fn confirm_by_replay(
        &self,
        run_id: RunId,
        confirmed_widths: BTreeSet<Width>,
    ) -> Result<Self, DomainError> {
        if confirmed_widths.is_empty() {
            return Err(DomainError::ReplayRequiresWidths);
        }
        let id = EdgeId::derive(&json!([
            run_id,
            self.from,
            self.to,
            EdgeSource::Verified,
            self.trigger
        ]));
        Ok(Self {
            id,
            run_id,
            from: self.from.clone(),
            to: self.to.clone(),
            source: EdgeSource::Verified,
            trigger: self.trigger.clone(),
            selector: self.selector.clone(),
            observed_widths: confirmed_widths,
        })
    }

    pub fn id(&self) -> &EdgeId {
        &self.id
    }

    pub fn run_id(&self) -> &RunId {
        &self.run_id
    }

    pub fn from(&self) -> &EdgeEndpoint {
        &self.from
    }

    pub fn to(&self) -> &EdgeEndpoint {
        &self.to
    }

    pub fn source(&self) -> EdgeSource {
        self.source
    }

    pub fn selector(&self) -> Option<&str> {
        self.selector.as_deref()
    }

    pub fn observed_widths(&self) -> &BTreeSet<Width> {
        &self.observed_widths
    }
}
