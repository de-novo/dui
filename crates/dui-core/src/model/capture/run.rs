//! A run and the environment it ran in.

use super::super::{CommitId, ProjectId, RunId, StateId, Width, WorktreeId};
use crate::source_model::LanguageSource;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum RunKind {
    Capture,
    Replay,
    LiveSave {
        source_run: RunId,
        source_state: StateId,
        source_width: Width,
        revision: u64,
    },
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunEnvironment {
    pub os: String,
    pub compiler: Option<String>,
    pub renderer: Option<String>,
    pub dui_version: String,
    pub versions: BTreeMap<String, String>,
    /// Language recorded by expansion, or null when unknown.
    #[serde(default)]
    pub language: Option<String>,
    /// Provenance of `language`; absent only in records written before language provenance existed.
    #[serde(default)]
    pub language_source: Option<LanguageSource>,
}

/// Immutable run header owned by `RunAggregate`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub(super) id: RunId,
    project_id: ProjectId,
    worktree_id: WorktreeId,
    commit_id: CommitId,
    kind: RunKind,
    created_at_ms: i64,
    environment: RunEnvironment,
    source_files: BTreeSet<String>,
}

impl Run {
    #[expect(
        clippy::too_many_arguments,
        reason = "constructs an immutable run header with all provenance fields in one step"
    )]
    pub fn new(
        id: RunId,
        project_id: ProjectId,
        worktree_id: WorktreeId,
        commit_id: CommitId,
        kind: RunKind,
        created_at_ms: i64,
        environment: RunEnvironment,
        source_files: BTreeSet<String>,
    ) -> Self {
        Self {
            id,
            project_id,
            worktree_id,
            commit_id,
            kind,
            created_at_ms,
            environment,
            source_files,
        }
    }

    pub fn id(&self) -> &RunId {
        &self.id
    }

    pub fn project_id(&self) -> &ProjectId {
        &self.project_id
    }

    pub fn worktree_id(&self) -> &WorktreeId {
        &self.worktree_id
    }

    pub fn commit_id(&self) -> &CommitId {
        &self.commit_id
    }

    pub fn kind(&self) -> &RunKind {
        &self.kind
    }

    pub fn created_at_ms(&self) -> i64 {
        self.created_at_ms
    }

    pub fn environment(&self) -> &RunEnvironment {
        &self.environment
    }

    pub fn source_files(&self) -> &BTreeSet<String> {
        &self.source_files
    }
}
