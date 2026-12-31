//! What the execution of a built app recorded: documents, time and remote resources.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Where an executed document's same-origin resources live. `url` is the settled URL of
/// the executed document. `servedRoot` is the `file:` URL of the client build output that
/// the executor served at the root path (`/`) of `url`'s origin. A same-origin resource URL
/// maps to `servedRoot` joined with its path; every other URL stays as written, and a
/// mapped resource that cannot be read stays visibly unresolved in the renderer. For a page
/// that a running server gave, `servedRoot` is the root of that server.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutedDocument {
    pub url: String,
    pub served_root: String,
    /// Remote stylesheets and font files the executed document loads, as dui read them.
    /// A renderer answers these URLs from the recorded copies, never from the network;
    /// any other remote stylesheet or font stays unloaded and visibly unresolved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remote_resources: Vec<RemoteResource>,
    /// Selected execution time and the bounded virtual-time states observed by the executor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<ExecutionTimeEvidence>,
    /// Deterministic environment inputs and observed clock/randomness usage for this execution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub determinism: Option<ExecutionDeterminismEvidence>,
    /// The action prefix observed on this document, without the supplied input values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replay: Option<crate::action_replay::ReplayEvidence>,
}

/// Deterministic sandbox inputs and observed clock/randomness reads recorded by the executor.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutionDeterminismEvidence {
    pub schema_version: u32,
    pub fixed_now: i64,
    pub seed: u32,
    pub locale: String,
    pub timezone: String,
    #[serde(default)]
    pub clock_reads: u64,
    #[serde(default)]
    pub random_reads: u64,
    /// Operations whose random results no seed reaches. Another run gives other values.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unseeded: Vec<String>,
}

/// One selectable virtual-time execution state. `timeMs` is virtual time since document
/// execution began; `afterSettleMs` is the same state relative to settle.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutionTimeState {
    pub id: String,
    pub kind: String,
    pub time_ms: u64,
    pub after_settle_ms: u64,
    /// Quiet window in milliseconds ending at this state's capture. Effects can only
    /// start or change when an input the style system reads changes: a document mutation,
    /// observed form-control IDL state or a CSSOM write. Every animation visible in the
    /// capture is at least this old. Absent when the window is not proven.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiet_ms: Option<u64>,
    pub provenance: String,
}

/// Execution-time evidence for an executed expansion. States outside the fixed count or
/// virtual horizon are unknown rather than guessed.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutionTimeEvidence {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection: Option<ExecutionTimeState>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offered: Vec<ExecutionTimeState>,
    pub max_states: u64,
    pub horizon_ms: u64,
    pub capped: bool,
    pub beyond_horizon: bool,
}

/// What a remote resource is to the document that loads it.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RemoteResourceKind {
    Stylesheet,
    Font,
    Fetch,
    XmlHttpRequest,
    Img,
    SvgImage,
    SvgUse,
    Icon,
}

/// The name under which dui asks another address for a picture. It names dui and its version, and
/// nothing about the user, the machine or the project.
pub const PICTURE_USER_AGENT: &str = concat!(
    "dui/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/de-novo/dui)"
);

impl RemoteResourceKind {
    /// Whether an element shows the resource as a picture. Such a resource is asked for as
    /// [`PICTURE_USER_AGENT`].
    pub fn is_picture(self) -> bool {
        match self {
            Self::Img | Self::SvgImage | Self::SvgUse | Self::Icon => true,
            Self::Stylesheet | Self::Font | Self::Fetch | Self::XmlHttpRequest => false,
        }
    }
}

/// One remote response with its provenance. `sha256` addresses the exact bytes dui read;
/// `asset` names the content-addressed copy published beside the model
/// (`remote-<sha256>`). `fetchedAt` is the time of the network fetch that produced the
/// cached copy, so replaying the cache reproduces the same record. `requestOrigin` is the
/// origin the request carried in its `Origin` header: present exactly for CORS-mode
/// fetches (font files, after the CSS Fonts font fetching requirements), absent for
/// `no-cors` fetches (stylesheets, images), because servers may vary their response on it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteResource {
    pub url: String,
    pub final_url: String,
    pub kind: RemoteResourceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_control_allow_origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_origin: Option<String>,
    pub sha256: String,
    pub bytes: u64,
    pub fetched_at: String,
    pub asset: String,
}

/// One JSON input value whose provenance is a type-derived mock.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MockValue {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
    pub value: Value,
    pub provenance: String,
}
