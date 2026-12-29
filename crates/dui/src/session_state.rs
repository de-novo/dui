//! Generic session evidence for browserless execution.
//!
//! The extraction here is deliberately behavioral and type-directed. It records every
//! statically resolvable standard storage or cookie key read by project source. It does
//! not infer meaning from file, function, prop, or key names; the runtime itself decides
//! whether seeded values alter execution.
//!
//! A key gets a value only when the source states what it holds. Nothing is made up for the others;
//! they are what a screen behind them needs a session for.

mod key_seeds;
mod responses;
mod samples;
mod shape_values;
mod storage;

pub use responses::derive_response_mocks;
pub(crate) use samples::{SampleKey, sample_keys};
pub(crate) use storage::{
    derive_observed_storage_session, derive_storage_session,
    filter_derived_session_to_observed_keys, storage_key_shape_proven, unstated_keys,
};

use dui_core::source_model::SessionReadMechanism;
use serde_json::Value;
use std::collections::BTreeMap;

/// A GraphQL operation document exactly as observed in a request body.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize)]
pub struct ObservedGraphqlRequest {
    pub query: String,
    pub operation_name: Option<String>,
}

/// A request the default browserless execution attempted but could not answer. `url` is the
/// deterministic resource key used for seeding: path plus query for a same-origin request and
/// the absolute URL for a cross-origin request. The worker is the observation source;
/// derivation never infers traffic from source text.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ObservedRequest {
    pub method: String,
    pub url: String,
    pub absolute_url: String,
    pub same_origin: bool,
    pub graphql: Option<ObservedGraphqlRequest>,
    pub graphql_body: Option<String>,
}

/// A proven GraphQL response shape and the schema evidence that proved it.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct GraphqlResponseProof {
    pub shape: Value,
    pub schema_path: String,
    pub schema_kind: String,
}

pub type GraphqlProofKey = (String, ObservedGraphqlRequest);
pub type GraphqlProofMap = BTreeMap<GraphqlProofKey, Result<GraphqlResponseProof, String>>;

#[derive(Clone, Debug, Default)]
pub struct DerivedSession {
    pub storage: BTreeMap<String, String>,
    pub session_storage: BTreeMap<String, String>,
    pub cookies: BTreeMap<String, String>,
    pub provenance: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObservedStorageRead {
    pub mechanism: SessionReadMechanism,
    pub key: String,
    pub value_type: Option<String>,
}

#[cfg(test)]
mod tests;
