//! A viewer can inspect evidence without interpreting execution inputs or
//! reimplementing the explorer. Rebuild the visible graph from the recorded
//! observations before accepting an address supplied by a saved document.
mod archive;
mod projection;
use super::{Candidate, Input, Selection, recorded::Action};
use crate::source_model::Location;
pub use archive::{DeliverySummary, MAX_ARCHIVE_BYTES, MAX_PREVIEWS, Preview, ReplayArchive};
use serde::{Deserialize, Serialize};

use super::recorded::MAX_PATHS;
const INVALID: &str = "inconsistent exploration graph";

/// A visit is zero-based and only meaningful within the recorded revision.
/// A viewer's run number and selection generation are separate.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisitKey {
    pub revision: String,
    pub replay: String,
    pub visit: usize,
}

fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
}
impl VisitKey {
    pub fn valid(&self) -> bool {
        digest(&self.revision)
            && self
                .replay
                .strip_prefix('r')
                .and_then(|number| number.parse::<usize>().ok())
                .is_some_and(|n| n < MAX_PATHS && self.replay == format!("r{n}"))
    }
}

/// Only a verified, project-relative range may be offered as a source link.
/// The component location says nothing about which handler ran.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case", deny_unknown_fields)]
pub enum SourceProof {
    Verified { location: Location, sha256: String },
    Missing,
    Stale,
    Unsupported,
}

/// The successful model travels through the existing model v1 output.
/// A failed request does not replace the previous selection.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case", deny_unknown_fields)]
pub enum VisitResult {
    Matched {
        selection: VisitKey,
        source: SourceProof,
    },
    Failed {
        selection: VisitKey,
        reason: String,
    },
}

impl VisitResult {
    pub fn selection(&self) -> &VisitKey {
        match self {
            Self::Matched { selection, .. } | Self::Failed { selection, .. } => selection,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Address {
    pub replay: String,
    pub visit: usize,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Visit {
    pub id: Address,
    pub observation: String,
    pub available_actions: Vec<String>,
    pub regions: Vec<Selection>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SampleOrigin {
    Declared,
    Generated,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transition {
    pub from: Address,
    pub to: Address,
    pub action: String,
    pub step: String,
    pub sample_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample_origin: Option<SampleOrigin>,
    pub inputs: Vec<Input>,
    pub markup_changed: bool,
    pub available_actions_changed: bool,
    pub guard: Option<String>,
    pub effects: Option<Vec<String>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GapKind {
    Disabled,
    Unvisited,
    MissingResponse,
    Failed,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Gap {
    pub kind: GapKind,
    pub at: Address,
    pub step: String,
    pub action: String,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Unresolved {
    pub at: Address,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Branch {
    pub at: Address,
    pub action: Action,
    pub reason: String,
}

impl Branch {
    /// Use the same action names as the observed transitions.
    pub fn label(&self) -> String {
        super::recorded::label(&self.action)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphView {
    pub schema_version: u32,
    pub revision: String,
    pub component: String,
    pub candidates: Vec<Candidate>,
    pub configurations: Vec<Visit>,
    pub transitions: Vec<Transition>,
    pub gaps: Vec<Gap>,
    pub unresolved: Vec<Unresolved>,
    pub failed: Vec<Branch>,
    pub unvisited: Vec<Branch>,
}

impl GraphView {
    pub fn key(&self, id: &Address) -> VisitKey {
        VisitKey {
            revision: self.revision.clone(),
            replay: id.replay.clone(),
            visit: id.visit,
        }
    }
    pub fn visit(&self, key: &VisitKey) -> Result<&Visit, &'static str> {
        if !key.valid() {
            return Err("invalid replay visit");
        }
        if key.revision != self.revision {
            return Err("stale replay revision");
        }
        self.configurations
            .iter()
            .find(|v| v.id.replay == key.replay && v.id.visit == key.visit)
            .ok_or("no recorded visit")
    }
}
