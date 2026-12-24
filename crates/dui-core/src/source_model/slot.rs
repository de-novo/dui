//! Data and state slots, and the reads and writes that feed them.

use super::source::{Location, Origin};
use super::tree::Expr;
use super::type_ref::TypeRef;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The runtime measurement family recorded for a slot. Element measurements are values
/// observed from laid-out elements rather than from the logical viewport.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MeasurementKind {
    Element,
}

/// Additive evidence that a slot is read from, or deterministically derived from, a runtime
/// measurement. `depends_on` names the measured slots read by the derivation. `first_render`
/// is present only when bounded source projection proves the first client render value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Measurement {
    pub kind: MeasurementKind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_render: Option<Expr>,
}

/// Browser storage area or cookie read mechanism proven at a call/property site.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionReadMechanism {
    LocalStorage,
    SessionStorage,
    CookieStore,
    DocumentCookie,
}

/// One standard storage or cookie read. The key is present only when syntax or the official
/// checker proves a string literal; dynamic reads stay explicit instead of being guessed.
/// `consumer_type` is the checked type into which the read value is consumed when known.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionRead {
    pub id: String,
    pub mechanism: SessionReadMechanism,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(rename = "consumerType")]
    pub consumer_type: TypeRef,
    /// Official-checker structural shape of the consumed value, before translation into item schemas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consumer_shape: Option<Value>,
    /// Source-proven site and mechanism that established `consumer_shape` when it is not
    /// merely the storage API's string type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consumer_shape_proof: Option<SessionShapeProof>,
    pub origin: Origin,
    pub location: Location,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unresolved: Option<String>,
}

/// How a structured storage consumer shape was proven.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionShapeProofKind {
    TypeGuard,
    AnnotatedBinding,
    Assertion,
    ReturnType,
    LiteralComparison,
}

/// The source site that proves a structured storage consumer shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionShapeProof {
    pub kind: SessionShapeProofKind,
    pub location: Location,
}

/// One compiler-proven structured write to browser storage. The key and value shape are
/// required because dynamic or unrepresentable writes cannot seed a deterministic value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionWrite {
    pub id: String,
    pub mechanism: SessionReadMechanism,
    pub key: String,
    /// Official-checker structural shape of the value passed to the platform JSON serializer.
    pub value_shape: Value,
    pub origin: Origin,
    pub location: Location,
}

/// One standard `fetch` call proven at source. `response_shape` is the official-checker
/// structural type of the JSON body only when the consuming expression gives that type
/// directly; otherwise the read stays unresolved and execution must not invent a response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FetchRead {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_shape: Option<Value>,
    pub origin: Origin,
    pub location: Location,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unresolved: Option<String>,
}

/// A value the component reads that a reviewer may set: a prop, declared local state,
/// or data from a store, context, route, query or other external call.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Slot {
    pub id: String,
    pub name: String,
    pub kind: SlotKind,
    #[serde(rename = "type")]
    pub ty: TypeRef,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    /// Initial value of local state, or the default of a prop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial: Option<Expr>,
    /// Source-proven first-client-render value of an external-store snapshot. This is not
    /// a universal initial: expansion input generation may place it only in the first-visit layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_visit: Option<Expr>,
    /// Runtime-measurement evidence for element-measured reads and finite derivations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measurement: Option<Measurement>,
    /// Source text of the read for store, context, route, query and external slots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    pub origin: Origin,
    pub location: Location,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SlotKind {
    Prop,
    Local,
    Store,
    Context,
    Route,
    Query,
    External,
}
