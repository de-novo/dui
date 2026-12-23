//! What a capture keeps as proof: images and API responses.

use super::super::{BlobId, ContentHash, DomainError, EvidenceId, NonEmptyText};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// How a tracked runtime API request was handled during capture.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ApiResponseProvenance {
    Mock,
    LiveApi,
    BlockedMutation,
    SameOrigin,
}

/// Privacy-preserving digest and size of an observed response body.
/// Raw response bytes are never persisted in evidence.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResponseBodyDigest {
    pub sha256: ContentHash,
    pub bytes: u64,
}

impl ResponseBodyDigest {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self {
            sha256: ContentHash::from_bytes(bytes),
            bytes: bytes.len() as u64,
        }
    }
}

/// Runtime API evidence entry for one tracked request path.
/// `sha256` and `bytes` are present only when exact response body bytes were observed.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiResponseEvidence {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<ApiResponseProvenance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<ContentHash>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
}

impl ApiResponseEvidence {
    pub fn new(
        status: Option<u16>,
        provenance: Option<ApiResponseProvenance>,
        body: Option<ResponseBodyDigest>,
    ) -> Self {
        let (sha256, bytes) = match body {
            Some(digest) => (Some(digest.sha256), Some(digest.bytes)),
            None => (None, None),
        };
        Self {
            status,
            provenance,
            sha256,
            bytes,
        }
    }

    pub fn from_observed_bytes(
        status: Option<u16>,
        provenance: Option<ApiResponseProvenance>,
        body: Option<&[u8]>,
    ) -> Self {
        Self::new(status, provenance, body.map(ResponseBodyDigest::from_bytes))
    }

    pub fn parse_map(value: Option<&Value>) -> BTreeMap<String, Self> {
        let Some(entries) = value.and_then(Value::as_object) else {
            return BTreeMap::new();
        };
        entries
            .iter()
            .filter_map(|(path, entry)| {
                let mut parsed: Self = serde_json::from_value(entry.clone()).ok()?;
                if parsed.sha256.is_some() != parsed.bytes.is_some() {
                    parsed.sha256 = None;
                    parsed.bytes = None;
                }
                Some((path.clone(), parsed))
            })
            .collect()
    }
}

/// Content-addressed immutable value object holding runtime observation evidence.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    pub(super) id: EvidenceId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    screen_evidence: Option<Value>,
    observed_path: Option<String>,
    observed_width: Option<u32>,
    ready: Option<bool>,
    settled: Option<bool>,
    slots: BTreeMap<String, Value>,
    instances: BTreeMap<String, BTreeMap<String, Value>>,
    hits: BTreeSet<String>,
    links: BTreeSet<String>,
    responses: BTreeMap<String, u16>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) api_responses: BTreeMap<String, ApiResponseEvidence>,
    assertions: Vec<Value>,
    live_edits: Vec<Value>,
}

impl Evidence {
    #[expect(
        clippy::too_many_arguments,
        reason = "constructs an immutable evidence value object with its canonical digest in one step"
    )]
    pub fn new(
        observed_path: Option<String>,
        observed_width: Option<u32>,
        ready: Option<bool>,
        settled: Option<bool>,
        slots: BTreeMap<String, Value>,
        instances: BTreeMap<String, BTreeMap<String, Value>>,
        hits: BTreeSet<String>,
        links: BTreeSet<String>,
        responses: BTreeMap<String, u16>,
        assertions: Vec<Value>,
        live_edits: Vec<Value>,
    ) -> Self {
        let id = EvidenceId::derive(&json!({
            "observedPath": observed_path,
            "observedWidth": observed_width,
            "ready": ready,
            "settled": settled,
            "slots": slots,
            "instances": instances,
            "hits": hits,
            "links": links,
            "responses": responses,
            "assertions": assertions,
            "liveEdits": live_edits,
        }));
        Self {
            id,
            screen_evidence: None,
            observed_path,
            observed_width,
            ready,
            settled,
            slots,
            instances,
            hits,
            links,
            responses,
            api_responses: BTreeMap::new(),
            assertions,
            live_edits,
        }
    }

    pub fn with_screen_evidence(mut self, evidence: Option<&Value>) -> Self {
        if let Some(value) = evidence.filter(|value| value.is_object()) {
            self.screen_evidence = Some(value.clone());
            let mut payload = json!(&self);
            if let Value::Object(fields) = &mut payload {
                fields.remove("id");
            }
            self.id = EvidenceId::derive(&payload);
        }
        self
    }

    pub fn with_api_responses(
        mut self,
        api_responses: BTreeMap<String, ApiResponseEvidence>,
    ) -> Self {
        if !api_responses.is_empty() {
            self.api_responses = api_responses;
            let mut payload = json!(&self);
            if let Value::Object(fields) = &mut payload {
                fields.remove("id");
            }
            self.id = EvidenceId::derive(&payload);
        }
        self
    }

    pub fn screen_evidence(&self) -> Option<&Value> {
        self.screen_evidence.as_ref()
    }

    pub fn api_responses(&self) -> &BTreeMap<String, ApiResponseEvidence> {
        &self.api_responses
    }

    pub fn id(&self) -> &EvidenceId {
        &self.id
    }

    pub fn observed_path(&self) -> Option<&str> {
        self.observed_path.as_deref()
    }

    pub fn observed_width(&self) -> Option<u32> {
        self.observed_width
    }

    pub fn ready(&self) -> Option<bool> {
        self.ready
    }

    pub fn settled(&self) -> Option<bool> {
        self.settled
    }

    pub fn slots(&self) -> &BTreeMap<String, Value> {
        &self.slots
    }

    pub fn responses(&self) -> &BTreeMap<String, u16> {
        &self.responses
    }

    pub fn assertions(&self) -> &[Value] {
        &self.assertions
    }

    pub fn hits(&self) -> &BTreeSet<String> {
        &self.hits
    }

    pub fn links(&self) -> &BTreeSet<String> {
        &self.links
    }
}

/// Content-addressed immutable value object describing a rendered image stored on disk.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageBlob {
    pub(super) id: BlobId,
    media_type: NonEmptyText,
    byte_len: u64,
    width_px: u32,
    height_px: u32,
}

impl ImageBlob {
    pub fn from_bytes(
        media_type: impl Into<String>,
        bytes: &[u8],
        width_px: u32,
        height_px: u32,
    ) -> Result<Self, DomainError> {
        Self::metadata(
            BlobId::from_image_bytes(bytes),
            media_type,
            bytes.len() as u64,
            width_px,
            height_px,
        )
    }

    pub fn metadata(
        id: BlobId,
        media_type: impl Into<String>,
        byte_len: u64,
        width_px: u32,
        height_px: u32,
    ) -> Result<Self, DomainError> {
        Ok(Self {
            id,
            media_type: NonEmptyText::parse("media_type", media_type)?,
            byte_len,
            width_px,
            height_px,
        })
    }

    pub fn id(&self) -> &BlobId {
        &self.id
    }

    pub fn media_type(&self) -> &str {
        self.media_type.as_str()
    }

    pub fn byte_len(&self) -> u64 {
        self.byte_len
    }

    pub fn width_px(&self) -> u32 {
        self.width_px
    }

    pub fn height_px(&self) -> u32 {
        self.height_px
    }
}
