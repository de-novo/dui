//! A cell: one state of one screen in one run.

use super::super::{
    BlobId, CacheOutcome, CellId, DomainError, EvidenceId, NonEmptyText, RunId, ScreenId, StateId,
    Width,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// Returns whether an unverified cell was never captured.
pub fn is_uncaptured_reason(reason: &str) -> bool {
    matches!(reason, "not-rendered" | "target-not-produced")
}

/// Pure algebraic cell verdict. `Unverified` and `Unrenderable` are always distinct
/// and require non-empty reasons.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub enum CellStatus {
    Verified,
    Unverified { reason: NonEmptyText },
    Unrenderable { reason: NonEmptyText },
}

impl CellStatus {
    pub fn verified() -> Self {
        Self::Verified
    }

    pub fn unverified(reason: impl Into<String>) -> Result<Self, DomainError> {
        let reason = NonEmptyText::parse("reason", reason)
            .map_err(|_| DomainError::MissingReason("unverified"))?;
        Ok(Self::Unverified { reason })
    }

    pub fn unrenderable(reason: impl Into<String>) -> Result<Self, DomainError> {
        let reason = NonEmptyText::parse("reason", reason)
            .map_err(|_| DomainError::MissingReason("unrenderable"))?;
        Ok(Self::Unrenderable { reason })
    }

    pub fn from_wire(status: &str, reason: Option<String>) -> Result<Self, DomainError> {
        match status {
            "verified" => Ok(Self::Verified),
            "unverified" => Self::unverified(reason.unwrap_or_default()),
            "unrenderable" => Self::unrenderable(reason.unwrap_or_default()),
            other => Err(DomainError::UnknownCellStatus(other.to_owned())),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Unverified { .. } => "unverified",
            Self::Unrenderable { .. } => "unrenderable",
        }
    }

    pub fn reason(&self) -> Option<&str> {
        match self {
            Self::Verified => None,
            Self::Unverified { reason } | Self::Unrenderable { reason } => Some(reason.as_str()),
        }
    }

    pub fn is_unrenderable(&self) -> bool {
        matches!(self, Self::Unrenderable { .. })
    }
}

/// Cross-run comparison key for diffing two captures (#11).
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CellKey {
    pub screen_id: ScreenId,
    pub state_id: StateId,
    pub width: Width,
    pub locale: Option<String>,
}

/// Entity owned by a `RunAggregate` recording one `screen × state × width × locale` outcome.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cell {
    pub(super) id: CellId,
    pub(super) run_id: RunId,
    pub(super) screen_id: ScreenId,
    pub(super) state_id: StateId,
    width: Width,
    pub(super) locale: Option<NonEmptyText>,
    pub(super) status: CellStatus,
    image_blob: Option<BlobId>,
    evidence_id: Option<EvidenceId>,
    cache: Option<CacheOutcome>,
}

impl Cell {
    #[expect(
        clippy::too_many_arguments,
        reason = "enforces all cell invariants and derives the canonical CellId in one constructor"
    )]
    pub fn new(
        run_id: RunId,
        screen_id: ScreenId,
        state_id: StateId,
        width: Width,
        locale: Option<String>,
        status: CellStatus,
        image_blob: Option<BlobId>,
        evidence_id: Option<EvidenceId>,
        cache: Option<CacheOutcome>,
    ) -> Result<Self, DomainError> {
        if status.is_unrenderable() && image_blob.is_some() {
            return Err(DomainError::UnrenderableHasImage);
        }
        let locale = locale
            .map(|l| NonEmptyText::parse("locale", l))
            .transpose()?;
        let id = CellId::derive(&json!([
            run_id,
            screen_id,
            state_id,
            width,
            locale.as_ref().map(NonEmptyText::as_str)
        ]));
        Ok(Self {
            id,
            run_id,
            screen_id,
            state_id,
            width,
            locale,
            status,
            image_blob,
            evidence_id,
            cache,
        })
    }

    pub fn id(&self) -> &CellId {
        &self.id
    }

    pub fn run_id(&self) -> &RunId {
        &self.run_id
    }

    pub fn screen_id(&self) -> &ScreenId {
        &self.screen_id
    }

    pub fn state_id(&self) -> &StateId {
        &self.state_id
    }

    pub fn width(&self) -> Width {
        self.width
    }

    pub fn locale(&self) -> Option<&str> {
        self.locale.as_ref().map(NonEmptyText::as_str)
    }

    pub fn status(&self) -> &CellStatus {
        &self.status
    }

    pub fn image_blob(&self) -> Option<&BlobId> {
        self.image_blob.as_ref()
    }

    pub fn evidence_id(&self) -> Option<&EvidenceId> {
        self.evidence_id.as_ref()
    }

    pub fn cache(&self) -> Option<&CacheOutcome> {
        self.cache.as_ref()
    }

    pub fn diff_key(&self) -> CellKey {
        CellKey {
            screen_id: self.screen_id.clone(),
            state_id: self.state_id.clone(),
            width: self.width,
            locale: self.locale().map(str::to_owned),
        }
    }
}
