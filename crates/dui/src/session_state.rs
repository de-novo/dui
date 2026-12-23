//! Generic session evidence for browserless execution.
//!
//! The extraction here is deliberately behavioral and type-directed. It records every
//! statically resolvable standard storage or cookie key read by project source. It does
//! not infer meaning from file, function, prop, or key names; the runtime itself decides
//! whether seeded values alter execution.

use dui_core::source_model::{SessionReadMechanism, SessionShapeProofKind, SourceModel};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// A GraphQL operation document exactly as observed in a request body.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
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
#[derive(Clone, Debug)]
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

fn deterministic_mock_value(key: &str) -> String {
    format!("mock value for {key}")
}

/// Canonical JSON serialization of the deterministic mock for a compiler-proven shape.
/// The value is what the platform JSON serializer would have stored for that type.
fn canonical_seed_json(shape: &Value, key: &str) -> Option<String> {
    let value = crate::source_inputs::canonical_representative_value(shape, key)?;
    serde_json::to_string(&value).ok()
}

enum WriterProof<'a> {
    Consistent(&'a dui_core::source_model::SessionWrite),
    Conflicting,
}

/// Writer shapes proven for each key. Conflicting shapes for one key are not a proof:
/// the key keeps its unproven seeding rather than choosing one write arbitrarily.
fn writer_proofs(model: &SourceModel) -> BTreeMap<(u8, String), WriterProof<'_>> {
    let mut grouped: BTreeMap<(u8, String), Vec<&dui_core::source_model::SessionWrite>> =
        BTreeMap::new();
    for write in &model.session_writes {
        grouped
            .entry((write.mechanism as u8, write.key.clone()))
            .or_default()
            .push(write);
    }
    grouped
        .into_iter()
        .filter_map(|(key, mut writes)| {
            writes.sort_by(|left, right| {
                left.location
                    .file
                    .cmp(&right.location.file)
                    .then_with(|| left.location.start.cmp(&right.location.start))
                    .then_with(|| left.id.cmp(&right.id))
            });
            let first = *writes.first()?;
            let proof = if writes
                .iter()
                .all(|write| write.value_shape == first.value_shape)
            {
                WriterProof::Consistent(first)
            } else {
                WriterProof::Conflicting
            };
            Some((key, proof))
        })
        .collect()
}

fn proof_kind_label(kind: SessionShapeProofKind) -> &'static str {
    match kind {
        SessionShapeProofKind::TypeGuard => "type guard",
        SessionShapeProofKind::AnnotatedBinding => "annotated binding",
        SessionShapeProofKind::Assertion => "assertion",
        SessionShapeProofKind::ReturnType => "return type",
        SessionShapeProofKind::LiteralComparison => "literal comparison",
    }
}

fn writer_seed(
    write: &dui_core::source_model::SessionWrite,
    key: &str,
) -> Option<(String, String)> {
    let json = canonical_seed_json(&write.value_shape, key)?;
    Some((
        json,
        format!(
            "compiler writer shape at {}:{}",
            write.location.file, write.location.line
        ),
    ))
}

fn is_nullish_shape(shape: &Value) -> bool {
    match shape.get("kind").and_then(Value::as_str) {
        Some("literal") => shape.get("value").is_some_and(Value::is_null),
        Some("unknown") => shape.get("text").and_then(Value::as_str) == Some("undefined"),
        _ => false,
    }
}

fn is_bare_storage_string_shape(shape: &Value) -> bool {
    match shape.get("kind").and_then(Value::as_str) {
        Some("string") => true,
        Some("union") => shape
            .get("members")
            .and_then(Value::as_array)
            .is_some_and(|members| {
                let mut has_string = false;
                for member in members {
                    if member.get("kind").and_then(Value::as_str) == Some("string") {
                        has_string = true;
                    } else if !is_nullish_shape(member) {
                        return false;
                    }
                }
                has_string
            }),
        _ => false,
    }
}

fn is_structured_shape(shape: &Value) -> bool {
    match shape.get("kind").and_then(Value::as_str) {
        Some("object") | Some("array") => true,
        Some("union") => shape
            .get("members")
            .and_then(Value::as_array)
            .is_some_and(|members| members.iter().any(is_structured_shape)),
        _ => false,
    }
}

/// Seed proven by one read fact's `consumerShapeProof`. Type-guard proofs always go
/// through the platform JSON parser, so their canonical seed is valid JSON for any
/// representable shape; other reader proofs serialize structured shapes (objects, arrays,
/// or unions containing them such as `User | null`) as canonical JSON and keep narrower
/// scalar proofs as raw strings.
fn proven_reader_seed<'a>(
    read: &'a dui_core::source_model::SessionRead,
    key: &str,
) -> Option<(String, String, &'a Value)> {
    let proof = read.consumer_shape_proof.as_ref()?;
    let shape = read.consumer_shape.as_ref()?;
    let value = if proof.kind == SessionShapeProofKind::TypeGuard || is_structured_shape(shape) {
        canonical_seed_json(shape, key)?
    } else if !is_bare_storage_string_shape(shape) {
        let scalar = scalar_shape_value(shape)?;
        scalar
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| scalar.to_string())
    } else {
        return None;
    };
    Some((
        value,
        format!(
            "compiler {} shape at {}:{}",
            proof_kind_label(proof.kind),
            proof.location.file,
            proof.location.line
        ),
        shape,
    ))
}

fn deduplicated_reads_by_key(
    model: &SourceModel,
) -> BTreeMap<(u8, String), Vec<&dui_core::source_model::SessionRead>> {
    let mut seen = BTreeMap::<(String, u32, u8), &dui_core::source_model::SessionRead>::new();
    for read in &model.session_reads {
        let location_key = (
            read.location.file.clone(),
            read.location.start,
            read.mechanism as u8,
        );
        seen.entry(location_key)
            .and_modify(|existing| {
                if existing.origin != dui_core::source_model::Origin::Compiler
                    && read.origin == dui_core::source_model::Origin::Compiler
                {
                    *existing = read;
                }
            })
            .or_insert(read);
    }
    let mut by_key = BTreeMap::<(u8, String), Vec<&dui_core::source_model::SessionRead>>::new();
    for read in seen.into_values() {
        let Some(key) = read
            .key
            .as_deref()
            .filter(|key| !key.is_empty() && key.len() <= 160)
        else {
            continue;
        };
        by_key
            .entry((read.mechanism as u8, key.to_owned()))
            .or_default()
            .push(read);
    }
    by_key
}

enum StorageSeedProvenance<'a> {
    CompilerProof(String),
    StaticRead {
        type_source: &'static str,
        read: &'a dui_core::source_model::SessionRead,
    },
    OpaqueObserved,
}

struct ResolvedStorageKeySeed<'a> {
    value: String,
    provenance: StorageSeedProvenance<'a>,
    shape_proven: bool,
}

/// Resolve the seed value, provenance, and shape-proof verdict for one `(mechanism, key)`
/// pair. Static derivation, runtime-observed derivation, and redirect-edge proof checks all
/// consult this single function so they can never disagree.
fn resolve_storage_key_seed<'a>(
    writer: Option<&WriterProof<'a>>,
    reads: &[&'a dui_core::source_model::SessionRead],
    key: &str,
) -> ResolvedStorageKeySeed<'a> {
    let fallback_read = reads
        .iter()
        .copied()
        .find(|read| read.origin == dui_core::source_model::Origin::Compiler)
        .or_else(|| reads.first().copied());
    let opaque_fallback = || match fallback_read {
        Some(read) => ResolvedStorageKeySeed {
            value: deterministic_mock_value(key),
            provenance: StorageSeedProvenance::StaticRead {
                type_source: OPAQUE_TYPE_SOURCE,
                read,
            },
            shape_proven: false,
        },
        None => ResolvedStorageKeySeed {
            value: deterministic_mock_value(key),
            provenance: StorageSeedProvenance::OpaqueObserved,
            shape_proven: false,
        },
    };
    if let Some(writer) = writer {
        match writer {
            WriterProof::Conflicting => return opaque_fallback(),
            WriterProof::Consistent(write) => {
                if let Some((value, source)) = writer_seed(write, key) {
                    return ResolvedStorageKeySeed {
                        value,
                        provenance: StorageSeedProvenance::CompilerProof(source),
                        shape_proven: true,
                    };
                }
            }
        }
    }
    let proven_readers: Vec<_> = reads
        .iter()
        .filter_map(|read| proven_reader_seed(read, key))
        .collect();
    if let Some((first_value, first_source, first_shape)) = proven_readers.first() {
        if proven_readers
            .iter()
            .all(|(_, _, shape)| *shape == *first_shape)
        {
            return ResolvedStorageKeySeed {
                value: first_value.clone(),
                provenance: StorageSeedProvenance::CompilerProof(first_source.clone()),
                shape_proven: true,
            };
        }
        return opaque_fallback();
    }
    if let Some(read) = fallback_read {
        let (value, type_source) = typed_session_value(read, key);
        return ResolvedStorageKeySeed {
            value,
            provenance: StorageSeedProvenance::StaticRead { type_source, read },
            shape_proven: false,
        };
    }
    opaque_fallback()
}

fn scalar_shape_value(shape: &Value) -> Option<Value> {
    match shape.get("kind").and_then(Value::as_str)? {
        "literal" => shape.get("value").cloned(),
        "union" => shape
            .get("members")?
            .as_array()?
            .iter()
            .filter(|member| {
                member.get("kind").and_then(Value::as_str) != Some("literal")
                    || !member.get("value").is_some_and(Value::is_null)
            })
            .find_map(scalar_shape_value),
        "string" => Some(json!("mock value")),
        "boolean" => Some(json!(true)),
        "number" => Some(json!(1)),
        _ => None,
    }
}

fn object_shape_value(shape: &Value, index: usize, depth: usize) -> Option<Value> {
    if depth > 7 {
        return None;
    }
    match shape.get("kind").and_then(Value::as_str)? {
        "object" => {
            let mut object = Map::new();
            for field in shape.get("fields")?.as_array()? {
                if field.get("optional").and_then(Value::as_bool) == Some(true) {
                    continue;
                }
                let name = field.get("name")?.as_str()?;
                object.insert(
                    name.to_owned(),
                    object_shape_value(field.get("shape")?, index, depth + 1)?,
                );
            }
            Some(Value::Object(object))
        }
        "array" => Some(Value::Array(
            (0..3)
                .map(|row| object_shape_value(shape.get("item")?, index + row + 1, depth + 1))
                .collect::<Option<Vec<_>>>()?,
        )),
        "union" => shape
            .get("members")?
            .as_array()?
            .iter()
            .filter(|member| {
                member.get("kind").and_then(Value::as_str) != Some("literal")
                    || !member.get("value").is_some_and(Value::is_null)
            })
            .find_map(|member| object_shape_value(member, index, depth + 1)),
        "literal" => shape.get("value").cloned(),
        "string" => Some(json!(format!("mock value {index}"))),
        "boolean" => Some(json!(index.is_multiple_of(2))),
        "number" => Some(json!(index + 1)),
        _ => None,
    }
}

/// The type source of a seed with no shape evidence behind it: a deterministic opaque
/// string that proves nothing about the values the application actually writes.
const OPAQUE_TYPE_SOURCE: &str = "standard storage string type";

fn typed_session_value(
    read: &dui_core::source_model::SessionRead,
    key: &str,
) -> (String, &'static str) {
    if let Some(shape) = &read.consumer_shape {
        if is_structured_shape(shape)
            && let Some(value) = object_shape_value(shape, 0, 0)
        {
            return (
                serde_json::to_string(&value).unwrap_or_else(|_| deterministic_mock_value(key)),
                "checker consumer object type",
            );
        }
        // A bare `string` (or `string | null` / `string | undefined`) shape is the storage
        // API's own return type, not a proof of content; only narrower scalar shapes change
        // the seeded value.
        if !is_bare_storage_string_shape(shape)
            && let Some(value) = scalar_shape_value(shape)
        {
            return (
                value
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| value.to_string()),
                "checker consumer scalar type",
            );
        }
    }
    (deterministic_mock_value(key), OPAQUE_TYPE_SOURCE)
}

/// Derive deterministic session values exclusively from source-model facts reported by the
/// language adapter. Reads with unresolved keys remain unresolved and are never seeded.
pub fn derive_storage_session(model: &SourceModel) -> Option<DerivedSession> {
    let mut derived = DerivedSession::default();
    let writers = writer_proofs(model);
    let reads_by_key = deduplicated_reads_by_key(model);
    for ((mechanism_id, key), reads) in reads_by_key {
        let Some(first) = reads.first() else {
            continue;
        };
        let (field, target) = match first.mechanism {
            dui_core::source_model::SessionReadMechanism::LocalStorage => {
                ("storage", &mut derived.storage)
            }
            dui_core::source_model::SessionReadMechanism::SessionStorage => {
                ("sessionStorage", &mut derived.session_storage)
            }
            dui_core::source_model::SessionReadMechanism::CookieStore => {
                ("cookies", &mut derived.cookies)
            }
            dui_core::source_model::SessionReadMechanism::DocumentCookie => continue,
        };
        let resolved =
            resolve_storage_key_seed(writers.get(&(mechanism_id, key.clone())), &reads, &key);
        let provenance = match resolved.provenance {
            StorageSeedProvenance::CompilerProof(source) => format!("mock: {source}"),
            StorageSeedProvenance::StaticRead { type_source, read } => format!(
                "mock: {} for key read at {}:{} ({:?})",
                type_source, read.location.file, read.location.line, read.origin
            ),
            StorageSeedProvenance::OpaqueObserved => {
                "mock: deterministic opaque storage string".to_owned()
            }
        };
        target.insert(key.clone(), resolved.value);
        derived
            .provenance
            .insert(format!("{field}.{key}"), provenance);
    }
    (!derived.storage.is_empty()
        || !derived.session_storage.is_empty()
        || !derived.cookies.is_empty())
    .then_some(derived)
}

/// Whether the model carries a compiler proof backing the seeded value shape of one
/// storage key: a consistent writer shape with a representable canonical seed, or one
/// consistent consumer shape established at a source proof site (`typeGuard`,
/// `annotatedBinding`, `assertion`, `returnType`, `literalComparison`). Conflicting
/// writer shapes or conflicting reader proofs are not proofs, and keys without a proof
/// seed opaque deterministic strings whose content no evidence backs, so a gate rejecting
/// such a seed proves nothing about the values the application actually writes.
///
/// Static derivation, runtime-observed derivation, and this verdict all consult
/// `resolve_storage_key_seed`, so they always agree on both the seed and whether it is
/// proven.
pub(crate) fn storage_key_shape_proven(
    model: &SourceModel,
    mechanism: SessionReadMechanism,
    key: &str,
) -> bool {
    let writers = writer_proofs(model);
    let reads_by_key = deduplicated_reads_by_key(model);
    let lookup_key = (mechanism as u8, key.to_owned());
    let reads = reads_by_key
        .get(&lookup_key)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    resolve_storage_key_seed(writers.get(&lookup_key), reads, key).shape_proven
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObservedStorageRead {
    pub mechanism: dui_core::source_model::SessionReadMechanism,
    pub key: String,
    pub value_type: Option<String>,
}

fn retain_observed_values(
    values: &BTreeMap<String, String>,
    mechanism: SessionReadMechanism,
    observed: &std::collections::BTreeSet<(u8, String)>,
) -> BTreeMap<String, String> {
    values
        .iter()
        .filter(|(key, _)| observed.contains(&(mechanism as u8, (*key).to_string())))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// Keep statically derived seed values only for keys the confined execution observed.
/// The caller supplies the already-conservative observation set (for redirect recovery,
/// keys read absent and never read present); provenance survives only with its key.
pub fn filter_derived_session_to_observed_keys(
    derived: &DerivedSession,
    observed_reads: &[ObservedStorageRead],
) -> DerivedSession {
    let observed = observed_reads
        .iter()
        .map(|read| (read.mechanism as u8, read.key.clone()))
        .collect::<std::collections::BTreeSet<_>>();
    let mut filtered = DerivedSession {
        storage: retain_observed_values(
            &derived.storage,
            SessionReadMechanism::LocalStorage,
            &observed,
        ),
        session_storage: retain_observed_values(
            &derived.session_storage,
            SessionReadMechanism::SessionStorage,
            &observed,
        ),
        cookies: retain_observed_values(
            &derived.cookies,
            SessionReadMechanism::CookieStore,
            &observed,
        ),
        provenance: BTreeMap::new(),
    };
    for (compound_key, provenance) in &derived.provenance {
        let Some((field, key)) = compound_key.split_once('.') else {
            continue;
        };
        let retained = match field {
            "storage" => filtered.storage.contains_key(key),
            "sessionStorage" => filtered.session_storage.contains_key(key),
            "cookies" => filtered.cookies.contains_key(key),
            _ => false,
        };
        if retained {
            filtered
                .provenance
                .insert(compound_key.clone(), provenance.clone());
        }
    }
    filtered
}

/// Derive values for keys the confined execution actually read. Compiler facts still choose
/// the value shape when the same key is statically known; otherwise the value is deliberately
/// opaque. A runtime-observed dynamic key is therefore seedable without turning static dynamic
/// reads into guesses.
pub fn derive_observed_storage_session(
    model: &SourceModel,
    observed_reads: &[ObservedStorageRead],
) -> Option<DerivedSession> {
    let reads_by_key = deduplicated_reads_by_key(model);
    let writers = writer_proofs(model);
    let mut derived = DerivedSession::default();
    let mut seen = std::collections::BTreeSet::new();
    for observed in observed_reads {
        let key = observed.key.trim();
        let lookup_key = (observed.mechanism as u8, key.to_owned());
        if key.is_empty() || key.len() > 160 || !seen.insert(lookup_key.clone()) {
            continue;
        }
        let (field, target) = match observed.mechanism {
            dui_core::source_model::SessionReadMechanism::LocalStorage => {
                ("storage", &mut derived.storage)
            }
            dui_core::source_model::SessionReadMechanism::SessionStorage => {
                ("sessionStorage", &mut derived.session_storage)
            }
            dui_core::source_model::SessionReadMechanism::CookieStore => {
                ("cookies", &mut derived.cookies)
            }
            dui_core::source_model::SessionReadMechanism::DocumentCookie => continue,
        };
        let reads = reads_by_key
            .get(&lookup_key)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let resolved = resolve_storage_key_seed(writers.get(&lookup_key), reads, key);
        let provenance = match resolved.provenance {
            StorageSeedProvenance::CompilerProof(source) => {
                format!("mock: {source} for runtime-observed key read")
            }
            StorageSeedProvenance::StaticRead { type_source, read } => format!(
                "mock: {type_source} for runtime-observed key read; static type read at {}:{}",
                read.location.file, read.location.line
            ),
            StorageSeedProvenance::OpaqueObserved => {
                "mock: deterministic opaque storage string for runtime-observed key read".to_owned()
            }
        };
        target.insert(key.to_owned(), resolved.value);
        derived
            .provenance
            .insert(format!("{field}.{key}"), provenance);
    }
    (!derived.storage.is_empty()
        || !derived.session_storage.is_empty()
        || !derived.cookies.is_empty())
    .then_some(derived)
}

fn normalized_absolute_url(url: &str) -> Option<String> {
    let mut parsed = url::Url::parse(url).ok()?;
    parsed.set_fragment(None);
    Some(parsed.to_string())
}

fn compiler_url_matches_request(compiler_url: &str, request: &ObservedRequest) -> bool {
    if let Some(absolute) = normalized_absolute_url(compiler_url) {
        return absolute == request.absolute_url;
    }
    if !request.same_origin {
        return false;
    }
    let key = compiler_url.split('#').next().unwrap_or(compiler_url);
    key == request.url
}

fn response_body_from_shape(shape: &Value) -> Option<Value> {
    object_shape_value(shape, 0, 0).or_else(|| scalar_shape_value(shape))
}

fn unproven_request_reason(request: &ObservedRequest, detail: impl AsRef<str>) -> String {
    format!(
        "{} {}: response-shape-unproven: {}",
        request.method,
        request.url,
        detail.as_ref()
    )
}

#[derive(Clone)]
struct CompilerProof {
    shape: Value,
    body: Value,
    provenance: String,
}

#[derive(Default)]
struct CompilerProofGroup {
    proofs: Vec<CompilerProof>,
    deficient: Vec<String>,
}

impl CompilerProofGroup {
    /// Adds what one fetch of the source proves about the response, or why it proves nothing.
    fn add(&mut self, read: &dui_core::source_model::FetchRead) {
        let at = format!("{}:{}", read.location.file, read.location.line);
        let Some(shape) = read.response_shape.as_ref() else {
            self.deficient.push(format!(
                "fetch JSON body consumer type is not proven at {at}"
            ));
            return;
        };
        let Some(body) = response_body_from_shape(shape) else {
            self.deficient.push(format!(
                "fetch JSON body type cannot produce deterministic data at {at}"
            ));
            return;
        };
        if !self.proofs.iter().any(|existing| existing.shape == *shape) {
            self.proofs.push(CompilerProof {
                shape: shape.clone(),
                body,
                provenance: format!("mock: compiler fetch JSON body type at {at}"),
            });
        }
    }
}

struct ResponseVariant {
    method: String,
    graphql: Option<ObservedGraphqlRequest>,
    body: Value,
    provenance: String,
}

impl ResponseVariant {
    fn entry(&self) -> Value {
        let mut request = Map::new();
        request.insert("method".into(), json!(self.method));
        if let Some(graphql) = &self.graphql {
            request.insert(
                "graphql".into(),
                json!({
                    "query": graphql.query,
                    "operationName": graphql.operation_name,
                }),
            );
        }
        json!({
            "body": self.body,
            "contentType": "application/json",
            "provenance": self.provenance,
            "request": Value::Object(request),
        })
    }
}

fn insert_response_variant(
    variants: &mut BTreeMap<String, Vec<ResponseVariant>>,
    key: &str,
    variant: ResponseVariant,
) {
    let rows = variants.entry(key.to_owned()).or_default();
    if rows
        .iter()
        .any(|existing| existing.method == variant.method && existing.graphql == variant.graphql)
    {
        return;
    }
    rows.push(variant);
}

fn compiler_proof_groups(
    model: &SourceModel,
    observed_requests: &[ObservedRequest],
) -> BTreeMap<(String, String), CompilerProofGroup> {
    let mut groups = BTreeMap::<(String, String), CompilerProofGroup>::new();
    for read in &model.fetch_reads {
        let Some(compiler_url) = read.url.as_deref() else {
            continue;
        };
        let method = read.method.as_deref().unwrap_or("GET").to_ascii_uppercase();
        for request in observed_requests.iter().filter(|request| {
            request.method.eq_ignore_ascii_case(&method)
                && compiler_url_matches_request(compiler_url, request)
        }) {
            groups
                .entry((request.url.clone(), method.clone()))
                .or_default()
                .add(read);
        }
    }
    groups
}

/// The answers proven so far for the observed requests.
struct ResponseDerivation<'a> {
    requests: &'a [ObservedRequest],
    graphql_proofs: &'a GraphqlProofMap,
    variants: BTreeMap<String, Vec<ResponseVariant>>,
    answered: BTreeSet<usize>,
    /// A deficient or conflicting compiler fact is not a verdict of its own: the same request
    /// can still carry a valid GraphQL proof. These details are reported only when no proof
    /// of either kind answers the request.
    compiler_failures: BTreeMap<usize, String>,
}

impl ResponseDerivation<'_> {
    fn answer_by_compiler(&mut self, url: &str, method: &str, mut group: CompilerProofGroup) {
        let matching = self
            .requests
            .iter()
            .enumerate()
            .filter(|(_, request)| {
                request.url == url && request.method.eq_ignore_ascii_case(method)
            })
            .map(|(index, _)| index);
        if group.proofs.len() > 1 {
            let detail = "conflicting compiler-proven response shapes".to_owned();
            self.compiler_failures
                .extend(matching.map(|index| (index, detail.clone())));
        } else if let Some(proof) = group.proofs.pop() {
            self.answered.extend(matching);
            insert_response_variant(
                &mut self.variants,
                url,
                ResponseVariant {
                    method: method.to_owned(),
                    graphql: None,
                    body: proof.body,
                    provenance: proof.provenance,
                },
            );
        } else {
            let detail = group
                .deficient
                .into_iter()
                .next()
                .unwrap_or_else(|| "no compiler-proven typed fetch response".to_owned());
            self.compiler_failures
                .extend(matching.map(|index| (index, detail.clone())));
        }
    }

    /// Answer a request no compiler fact answered, or say why it stays open.
    fn answer_open_request(&mut self, index: usize) -> Result<(), String> {
        let request = &self.requests[index];
        let Some(graphql) = request.graphql.as_ref() else {
            return Err(self.compiler_failures.remove(&index).unwrap_or_else(|| {
                match request.graphql_body.as_deref() {
                    Some(evidence) => format!(
                        "no compiler-proven typed fetch response; the observed body is not a valid GraphQL operation document ({evidence})"
                    ),
                    None => "no compiler-proven typed fetch response or GraphQL operation document proof"
                        .to_owned(),
                }
            }));
        };
        let proof = self
            .graphql_proofs
            .get(&(request.method.clone(), graphql.clone()))
            .ok_or("GraphQL response shape proof was not evaluated")?
            .as_ref()
            .map_err(|reason| format!("GraphQL response shape is unproven: {reason}"))?;
        let body = response_body_from_shape(&proof.shape)
            .ok_or("GraphQL response shape cannot produce deterministic data")?;
        insert_response_variant(
            &mut self.variants,
            &request.url,
            ResponseVariant {
                method: request.method.clone(),
                graphql: Some(graphql.clone()),
                body,
                provenance: format!(
                    "mock: GraphQL operation response shape validated against {} schema at {}",
                    proof.schema_kind, proof.schema_path
                ),
            },
        );
        Ok(())
    }

    /// The answers by URL, and where each came from.
    fn resources(self) -> (BTreeMap<String, Value>, BTreeMap<String, String>) {
        let mut resources = BTreeMap::new();
        let mut provenance = BTreeMap::new();
        for (url, rows) in self.variants {
            let texts = rows
                .iter()
                .map(|row| row.provenance.as_str())
                .collect::<BTreeSet<_>>();
            provenance.insert(
                url.clone(),
                texts.into_iter().collect::<Vec<_>>().join("; "),
            );
            let entry = match rows.as_slice() {
                [row] => row.entry(),
                rows => Value::Array(rows.iter().map(ResponseVariant::entry).collect()),
            };
            resources.insert(url, entry);
        }
        (resources, provenance)
    }
}

/// Derive response bodies only for requests observed during execution and only when a
/// response-body shape is proven. A compiler fetch fact proves a shape by observed method
/// and URL, including non-GET and cross-origin requests. A GraphQL proof applies only to
/// the exact observed operation document. Unobserved facts never create traffic answers;
/// observed requests without one proven shape stay pending and are reported unresolved.
pub fn derive_response_mocks(
    model: &SourceModel,
    observed_requests: &[ObservedRequest],
    graphql_proofs: &GraphqlProofMap,
) -> (
    BTreeMap<String, Value>,
    BTreeMap<String, String>,
    Vec<String>,
) {
    let mut derivation = ResponseDerivation {
        requests: observed_requests,
        graphql_proofs,
        variants: BTreeMap::new(),
        answered: BTreeSet::new(),
        compiler_failures: BTreeMap::new(),
    };
    for ((url, method), group) in compiler_proof_groups(model, observed_requests) {
        derivation.answer_by_compiler(&url, &method, group);
    }
    let mut unresolved = BTreeSet::new();
    for (index, request) in observed_requests.iter().enumerate() {
        if !derivation.answered.contains(&index)
            && let Err(detail) = derivation.answer_open_request(index)
        {
            unresolved.insert(unproven_request_reason(request, detail));
        }
    }
    let (resources, provenance) = derivation.resources();
    (resources, provenance, unresolved.into_iter().collect())
}

#[cfg(test)]
mod tests;
