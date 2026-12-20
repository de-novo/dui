//! Generic session evidence for browserless execution.
//!
//! The extraction here is deliberately behavioral and type-directed. It records every
//! statically resolvable standard storage or cookie key read by project source. It does
//! not infer meaning from file, function, prop, or key names; the runtime itself decides
//! whether seeded values alter execution.

use dui_core::source_model::{SessionReadMechanism, SessionShapeProofKind, SourceModel};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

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

/// Writer shapes proven for each key. Conflicting shapes for one key are not a proof:
/// the key keeps its unproven seeding rather than choosing one write arbitrarily.
fn proven_writer_shapes(
    model: &SourceModel,
) -> BTreeMap<(u8, String), &dui_core::source_model::SessionWrite> {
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
        .filter_map(|(key, writes)| {
            let first = writes.first()?;
            writes
                .iter()
                .all(|write| write.value_shape == first.value_shape)
                .then_some((key, *first))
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

/// Structured seed proven for one key, preferring the writer shape because it describes
/// the value the application actually serialized. Reader proofs apply when no consistent
/// writer proof exists. Type-guard proofs always go through the platform JSON parser, so
/// their canonical seed is correct for any representable shape; other reader proofs are
/// structured only for object and array shapes, and scalar reads keep raw-string seeding.
fn proven_session_seed(
    writers: &BTreeMap<(u8, String), &dui_core::source_model::SessionWrite>,
    read: &dui_core::source_model::SessionRead,
    key: &str,
) -> Option<(String, String)> {
    if let Some(write) = writers.get(&(read.mechanism as u8, key.to_owned()))
        && let Some(seed) = writer_seed(write, key)
    {
        return Some(seed);
    }
    let proof = read.consumer_shape_proof.as_ref()?;
    let shape = read.consumer_shape.as_ref()?;
    let kind = shape.get("kind").and_then(Value::as_str);
    let structured = proof.kind == SessionShapeProofKind::TypeGuard
        || kind == Some("object")
        || kind == Some("array");
    if !structured {
        return None;
    }
    let json = canonical_seed_json(shape, key)?;
    Some((
        json,
        format!(
            "compiler {} shape at {}:{}",
            proof_kind_label(proof.kind),
            proof.location.file,
            proof.location.line
        ),
    ))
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
        let kind = shape.get("kind").and_then(Value::as_str);
        if (kind == Some("object") || kind == Some("array"))
            && let Some(value) = object_shape_value(shape, 0, 0)
        {
            return (
                serde_json::to_string(&value).unwrap_or_else(|_| deterministic_mock_value(key)),
                "checker consumer object type",
            );
        }
        // A bare `string` shape is the storage API's own return type, not a proof of
        // content; only narrower scalar shapes change the seeded value.
        if kind != Some("string")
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
    let writers = proven_writer_shapes(model);
    let mut seen = BTreeMap::<(String, u32, u8), &dui_core::source_model::SessionRead>::new();
    for read in &model.session_reads {
        let key = (
            read.location.file.clone(),
            read.location.start,
            read.mechanism as u8,
        );
        seen.entry(key)
            .and_modify(|existing| {
                if existing.origin != dui_core::source_model::Origin::Compiler
                    && read.origin == dui_core::source_model::Origin::Compiler
                {
                    *existing = read;
                }
            })
            .or_insert(read);
    }
    for read in seen.into_values() {
        let Some(key) = read
            .key
            .as_deref()
            .filter(|key| !key.is_empty() && key.len() <= 160)
        else {
            continue;
        };
        let (value, provenance) =
            if let Some((value, source)) = proven_session_seed(&writers, read, key) {
                (value, format!("mock: {source}"))
            } else {
                let (value, type_source) = typed_session_value(read, key);
                (
                    value,
                    format!(
                        "mock: {} for key read at {}:{} ({:?})",
                        type_source, read.location.file, read.location.line, read.origin
                    ),
                )
            };
        let (field, target) = match read.mechanism {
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
        target.entry(key.to_owned()).or_insert(value);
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
/// storage key: a consistent writer shape with a representable canonical seed, or a
/// consumer shape established at a source proof site (`typeGuard`, `annotatedBinding`,
/// `assertion`, `returnType`, `literalComparison`). Keys without either seed opaque
/// deterministic strings whose content no evidence backs, so a gate rejecting such a
/// seed proves nothing about the values the application actually writes.
///
/// The fact selection mirrors `derive_storage_session` exactly: the first deduplicated
/// read in location order is the read whose proof decides the seed, and writer shapes
/// take precedence over reader proofs. Runtime-observed derivation agrees because both
/// paths prefer compiler facts for a key and consult the same proof functions.
pub(crate) fn storage_key_shape_proven(
    model: &SourceModel,
    mechanism: SessionReadMechanism,
    key: &str,
) -> bool {
    let writers = proven_writer_shapes(model);
    let mut seen = BTreeMap::<(String, u32, u8), &dui_core::source_model::SessionRead>::new();
    for read in &model.session_reads {
        let fact_key = (
            read.location.file.clone(),
            read.location.start,
            read.mechanism as u8,
        );
        seen.entry(fact_key)
            .and_modify(|existing| {
                if existing.origin != dui_core::source_model::Origin::Compiler
                    && read.origin == dui_core::source_model::Origin::Compiler
                {
                    *existing = read;
                }
            })
            .or_insert(read);
    }
    for read in seen.into_values() {
        if read.mechanism != mechanism || read.key.as_deref() != Some(key) {
            continue;
        }
        if proven_session_seed(&writers, read, key).is_some() {
            return true;
        }
        let (_, type_source) = typed_session_value(read, key);
        return read.consumer_shape_proof.is_some() && type_source != OPAQUE_TYPE_SOURCE;
    }
    // Without any read fact a consistent writer shape still backs the seed: the observed
    // derivation consults writers directly for keys no static read resolves.
    writers
        .get(&(mechanism as u8, key.to_owned()))
        .and_then(|write| writer_seed(write, key))
        .is_some()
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

fn preferred_facts_by_key(
    model: &SourceModel,
) -> BTreeMap<(u8, String), &dui_core::source_model::SessionRead> {
    let mut facts = BTreeMap::new();
    for read in &model.session_reads {
        let Some(key) = read.key.as_ref().filter(|key| !key.is_empty()) else {
            continue;
        };
        let fact_key = (read.mechanism as u8, key.clone());
        facts
            .entry(fact_key)
            .and_modify(|existing: &mut &dui_core::source_model::SessionRead| {
                if existing.origin != dui_core::source_model::Origin::Compiler
                    && read.origin == dui_core::source_model::Origin::Compiler
                {
                    *existing = read;
                }
            })
            .or_insert(read);
    }
    facts
}

/// Derive values for keys the confined execution actually read. Compiler facts still choose
/// the value shape when the same key is statically known; otherwise the value is deliberately
/// opaque. A runtime-observed dynamic key is therefore seedable without turning static dynamic
/// reads into guesses.
pub fn derive_observed_storage_session(
    model: &SourceModel,
    observed_reads: &[ObservedStorageRead],
) -> Option<DerivedSession> {
    let facts = preferred_facts_by_key(model);
    let writers = proven_writer_shapes(model);
    let mut derived = DerivedSession::default();
    let mut seen = std::collections::BTreeSet::new();
    for observed in observed_reads {
        let key = observed.key.trim();
        if key.is_empty()
            || key.len() > 160
            || !seen.insert((observed.mechanism as u8, key.to_owned()))
        {
            continue;
        }
        let fact = facts
            .get(&(observed.mechanism as u8, key.to_owned()))
            .copied();
        let proven = match fact {
            Some(read) => proven_session_seed(&writers, read, key),
            None => writers
                .get(&(observed.mechanism as u8, key.to_owned()))
                .and_then(|write| writer_seed(write, key)),
        };
        let (value, type_source, location) = if let Some((value, source)) = proven {
            (value, source, None)
        } else if let Some(read) = fact {
            let (value, type_source) = typed_session_value(read, key);
            (
                value,
                type_source.to_owned(),
                Some((read.location.file.as_str(), read.location.line)),
            )
        } else {
            (
                deterministic_mock_value(key),
                "deterministic opaque storage string".to_owned(),
                None,
            )
        };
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
        target.entry(key.to_owned()).or_insert(value);
        let static_source = location
            .map(|(file, line)| format!("; static type read at {file}:{line}"))
            .unwrap_or_default();
        derived.provenance.insert(
            format!("{field}.{key}"),
            format!("mock: {type_source} for runtime-observed key read{static_source}"),
        );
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
    let mut compiler_groups = BTreeMap::<(String, String), CompilerProofGroup>::new();
    let mut unresolved = Vec::<String>::new();

    for read in &model.fetch_reads {
        let Some(compiler_url) = read.url.as_deref() else {
            continue;
        };
        let method = read.method.as_deref().unwrap_or("GET").to_ascii_uppercase();
        for request in observed_requests.iter().filter(|request| {
            request.method.eq_ignore_ascii_case(&method)
                && compiler_url_matches_request(compiler_url, request)
        }) {
            let group = compiler_groups
                .entry((request.url.clone(), method.clone()))
                .or_default();
            let Some(shape) = read.response_shape.as_ref() else {
                group.deficient.push(format!(
                    "fetch JSON body consumer type is not proven at {}:{}",
                    read.location.file, read.location.line
                ));
                continue;
            };
            let Some(body) = response_body_from_shape(shape) else {
                group.deficient.push(format!(
                    "fetch JSON body type cannot produce deterministic data at {}:{}",
                    read.location.file, read.location.line
                ));
                continue;
            };
            let provenance = format!(
                "mock: compiler fetch JSON body type at {}:{}",
                read.location.file, read.location.line
            );
            if !group.proofs.iter().any(|existing| existing.shape == *shape) {
                group.proofs.push(CompilerProof {
                    shape: shape.clone(),
                    body,
                    provenance,
                });
            }
        }
    }

    let mut variants = BTreeMap::<String, Vec<ResponseVariant>>::new();
    let mut answered = std::collections::BTreeSet::<usize>::new();
    let mut reported = std::collections::BTreeSet::<usize>::new();
    // A deficient or conflicting compiler fact is not a verdict of its own: the same request
    // can still carry a valid GraphQL proof. These details are reported only when no proof
    // of either kind answers the request.
    let mut compiler_failure = BTreeMap::<usize, String>::new();
    for ((key, method), group) in compiler_groups {
        let matching = observed_requests
            .iter()
            .enumerate()
            .filter(|(_, request)| {
                request.url == key && request.method.eq_ignore_ascii_case(&method)
            })
            .collect::<Vec<_>>();
        let mut distinct = Vec::<CompilerProof>::new();
        for proof in group.proofs {
            if !distinct
                .iter()
                .any(|existing| existing.shape == proof.shape)
            {
                distinct.push(proof);
            }
        }
        if distinct.len() == 1 {
            let proof = distinct.into_iter().next().expect("one proof");
            insert_response_variant(
                &mut variants,
                &key,
                ResponseVariant {
                    method: method.clone(),
                    graphql: None,
                    body: proof.body,
                    provenance: proof.provenance,
                },
            );
            for (index, _) in matching {
                answered.insert(index);
            }
            continue;
        }
        let detail = if distinct.len() > 1 {
            "conflicting compiler-proven response shapes".to_owned()
        } else {
            group
                .deficient
                .first()
                .cloned()
                .unwrap_or_else(|| "no compiler-proven typed fetch response".to_owned())
        };
        for (index, _) in matching {
            compiler_failure.entry(index).or_insert(detail.clone());
        }
    }

    for (index, request) in observed_requests.iter().enumerate() {
        if answered.contains(&index) || reported.contains(&index) {
            continue;
        }
        let Some(graphql) = request.graphql.as_ref() else {
            continue;
        };
        match graphql_proofs.get(&(request.method.clone(), graphql.clone())) {
            Some(Ok(proof)) => {
                let Some(body) = response_body_from_shape(&proof.shape) else {
                    reported.insert(index);
                    unresolved.push(unproven_request_reason(
                        request,
                        "GraphQL response shape cannot produce deterministic data",
                    ));
                    continue;
                };
                insert_response_variant(
                    &mut variants,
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
                answered.insert(index);
            }
            Some(Err(reason)) => {
                reported.insert(index);
                unresolved.push(unproven_request_reason(
                    request,
                    format!("GraphQL response shape is unproven: {reason}"),
                ));
            }
            None => {
                reported.insert(index);
                unresolved.push(unproven_request_reason(
                    request,
                    "GraphQL response shape proof was not evaluated",
                ));
            }
        }
    }

    let mut resources = BTreeMap::<String, Value>::new();
    let mut provenance = BTreeMap::<String, String>::new();
    for (key, rows) in variants {
        if rows.is_empty() {
            continue;
        }
        let mut texts = rows
            .iter()
            .map(|row| row.provenance.clone())
            .collect::<Vec<_>>();
        texts.sort();
        texts.dedup();
        provenance.insert(key.clone(), texts.join("; "));
        let entries = rows.iter().map(ResponseVariant::entry).collect::<Vec<_>>();
        if entries.len() == 1 {
            resources.insert(key, entries.into_iter().next().expect("one entry"));
        } else {
            resources.insert(key, Value::Array(entries));
        }
    }

    for (index, request) in observed_requests.iter().enumerate() {
        if answered.contains(&index) || reported.contains(&index) {
            continue;
        }
        if let Some(detail) = compiler_failure.get(&index) {
            reported.insert(index);
            unresolved.push(unproven_request_reason(request, detail.clone()));
        }
    }

    for (index, request) in observed_requests.iter().enumerate() {
        if answered.contains(&index) || reported.contains(&index) {
            continue;
        }
        let detail = match request.graphql_body.as_deref() {
            Some(evidence) => format!(
                "no compiler-proven typed fetch response; the observed body is not a valid GraphQL operation document ({evidence})"
            ),
            None => "no compiler-proven typed fetch response or GraphQL operation document proof"
                .to_owned(),
        };
        unresolved.push(unproven_request_reason(request, detail));
    }
    unresolved.sort();
    unresolved.dedup();
    (resources, provenance, unresolved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_core::source_model::SourceModel;

    fn model(session_reads: Value) -> SourceModel {
        serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name":"test","version":"0"},
            "files": [],
            "sessionReads": session_reads,
        }))
        .unwrap_or_else(|error| panic!("valid test model: {error}"))
    }

    fn read(key: Value, shape: Value, origin: &str) -> Value {
        json!({
            "id":"src/a.ts#session-read.10",
            "mechanism":"localStorage",
            "key":key,
            "consumerType":{"kind":"unknown"},
            "consumerShape":shape,
            "origin":origin,
            "location":{"file":"src/a.ts","line":1,"column":1,"start":10,"end":40},
        })
    }

    #[test]
    fn typed_compiler_shape_generates_json_session_value_with_provenance() {
        let shape = json!({"kind":"object","fields":[
            {"name":"id","shape":{"kind":"string"}},
            {"name":"roles","shape":{"kind":"array","item":{"kind":"string"}}}
        ]});
        let model = model(json!([read(json!("session"), shape, "compiler")]));
        let derived = derive_storage_session(&model).expect("session derives");
        let value: Value = serde_json::from_str(&derived.storage["session"]).expect("json value");
        assert_eq!(value["id"], "mock value 0");
        assert_eq!(value["roles"].as_array().map(Vec::len), Some(3));
        assert!(
            derived.provenance["storage.session"].starts_with("mock: checker consumer object type")
        );
    }

    fn model_with_writes(session_reads: Value, session_writes: Value) -> SourceModel {
        serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name":"test","version":"0"},
            "files": [],
            "sessionReads": session_reads,
            "sessionWrites": session_writes,
        }))
        .unwrap_or_else(|error| panic!("valid test model: {error}"))
    }

    fn write(key: &str, shape: Value, line: u32) -> Value {
        json!({
            "id":"src/writer.ts#session-write.30",
            "mechanism":"localStorage",
            "key":key,
            "valueShape":shape,
            "origin":"compiler",
            "location":{"file":"src/writer.ts","line":line,"column":3,"start":30,"end":70},
        })
    }

    #[test]
    fn writer_shape_generates_canonical_json_with_writer_provenance() {
        let shape = json!({"kind":"object","fields":[
            {"name":"id","shape":{"kind":"string"}},
            {"name":"name","shape":{"kind":"string"}},
            {"name":"nick","optional":true,"shape":{"kind":"union","members":[
                {"kind":"string"},
                {"kind":"unknown","text":"undefined"}
            ]}}
        ]});
        let model = model_with_writes(
            json!([read(json!("session"), json!({"kind":"string"}), "compiler")]),
            json!([write("session", shape, 4)]),
        );
        let derived = derive_storage_session(&model).expect("session derives");
        let value: Value = serde_json::from_str(&derived.storage["session"]).expect("json value");
        assert_eq!(
            value,
            json!({"id":"mock id","name":"mock name","nick":"mock nick"})
        );
        let provenance = &derived.provenance["storage.session"];
        assert!(provenance.starts_with("mock: "), "{provenance}");
        assert!(provenance.contains("writer"), "{provenance}");
        assert!(provenance.contains("src/writer.ts:4"), "{provenance}");
    }

    #[test]
    fn writer_proof_wins_over_a_differing_reader_proof() {
        let writer_shape = json!({"kind":"object","fields":[
            {"name":"id","shape":{"kind":"string"}}
        ]});
        let reader_shape = json!({"kind":"object","fields":[
            {"name":"unrelated","shape":{"kind":"number"}}
        ]});
        let mut guarded = read(json!("session"), reader_shape, "compiler");
        guarded["consumerShapeProof"] = json!({
            "kind":"annotatedBinding",
            "location":{"file":"src/reader.ts","line":6,"column":7,"start":60,"end":80},
        });
        let model = model_with_writes(json!([guarded]), json!([write("session", writer_shape, 4)]));
        let derived = derive_storage_session(&model).expect("session derives");
        let value: Value = serde_json::from_str(&derived.storage["session"]).expect("json value");
        assert_eq!(value, json!({"id":"mock id"}));
        let provenance = &derived.provenance["storage.session"];
        assert!(provenance.contains("writer"), "{provenance}");
        assert!(provenance.contains("src/writer.ts:4"), "{provenance}");
    }

    #[test]
    fn type_guard_reader_shape_uses_the_guard_proof_site() {
        let shape = json!({"kind":"object","fields":[
            {"name":"id","shape":{"kind":"string"}},
            {"name":"name","shape":{"kind":"string"}}
        ]});
        let mut guarded = read(json!("guarded"), shape, "compiler");
        guarded["consumerShapeProof"] = json!({
            "kind":"typeGuard",
            "location":{"file":"src/reader.ts","line":8,"column":9,"start":80,"end":96},
        });
        let model = model(json!([guarded]));
        let derived = derive_storage_session(&model).expect("session derives");
        let value: Value = serde_json::from_str(&derived.storage["guarded"]).expect("json value");
        assert_eq!(value, json!({"id":"mock id","name":"mock name"}));
        let provenance = &derived.provenance["storage.guarded"];
        assert!(provenance.starts_with("mock: "), "{provenance}");
        assert!(provenance.contains("type guard"), "{provenance}");
        assert!(provenance.contains("src/reader.ts:8"), "{provenance}");
    }

    #[test]
    fn unproven_storage_key_keeps_the_opaque_deterministic_string() {
        let model = model(json!([read(
            json!("opaque-session"),
            json!({"kind":"string"}),
            "compiler"
        )]));
        let derived = derive_storage_session(&model).expect("session derives");
        assert_eq!(
            derived.storage["opaque-session"],
            "mock value for opaque-session"
        );
        assert!(
            derived.provenance["storage.opaque-session"].contains("standard storage string type")
        );
    }

    fn proven(key: &str, model: &SourceModel) -> bool {
        storage_key_shape_proven(model, SessionReadMechanism::LocalStorage, key)
    }

    #[test]
    fn writer_proof_makes_the_key_shape_proven() {
        let shape = json!({"kind":"object","fields":[{"name":"id","shape":{"kind":"string"}}]});
        let model = model_with_writes(
            json!([read(json!("session"), json!({"kind":"string"}), "compiler")]),
            json!([write("session", shape, 4)]),
        );
        assert!(proven("session", &model));
    }

    #[test]
    fn type_guard_reader_proof_makes_the_key_shape_proven() {
        let shape = json!({"kind":"object","fields":[{"name":"id","shape":{"kind":"string"}}]});
        let mut guarded = read(json!("session"), shape, "compiler");
        guarded["consumerShapeProof"] = json!({
            "kind":"typeGuard",
            "location":{"file":"src/a.ts","line":3,"column":4,"start":60,"end":80},
        });
        let model = model(json!([guarded]));
        assert!(proven("session", &model));
    }

    #[test]
    fn bare_string_read_without_proof_is_not_shape_proven() {
        let model = model(json!([read(
            json!("session"),
            json!({"kind":"string"}),
            "compiler"
        )]));
        assert!(!proven("session", &model));
    }

    #[test]
    fn key_without_any_fact_is_not_shape_proven() {
        let model = model(json!([]));
        assert!(!proven("session", &model));
    }

    #[test]
    fn object_shape_without_a_proof_site_is_not_shape_proven() {
        // A structural shape with no recorded proof site does not establish how the
        // application validates the value, so the seed stays unproven evidence.
        let shape = json!({"kind":"object","fields":[{"name":"id","shape":{"kind":"string"}}]});
        let model = model(json!([read(json!("session"), shape, "compiler")]));
        assert!(!proven("session", &model));
    }

    #[test]
    fn scalar_shape_with_literal_comparison_proof_is_shape_proven() {
        let mut compared = read(
            json!("mode"),
            json!({"kind":"literal","value":"dark"}),
            "compiler",
        );
        compared["consumerShapeProof"] = json!({
            "kind":"literalComparison",
            "location":{"file":"src/a.ts","line":5,"column":4,"start":90,"end":110},
        });
        let model = model(json!([compared]));
        assert!(proven("mode", &model));
    }

    #[test]
    fn conflicting_writer_shapes_are_not_a_proof() {
        let one = write(
            "session",
            json!({"kind":"object","fields":[{"name":"id","shape":{"kind":"string"}}]}),
            4,
        );
        let mut other = write(
            "session",
            json!({"kind":"object","fields":[{"name":"other","shape":{"kind":"number"}}]}),
            9,
        );
        other["id"] = json!("src/writer.ts#session-write.31");
        other["location"]["start"] = json!(31);
        let model = model_with_writes(
            json!([read(json!("session"), json!({"kind":"string"}), "compiler")]),
            json!([one, other]),
        );
        assert!(!proven("session", &model));
    }

    #[test]
    fn first_read_in_location_order_decides_the_seed_proof() {
        // The seed machinery seeds a key from the first deduplicated read in location
        // order. When that read is unproven the seed is opaque even if a later read of
        // the same key carries a guard proof, so the key is not proven evidence.
        let shape = json!({"kind":"object","fields":[{"name":"id","shape":{"kind":"string"}}]});
        let early = read(json!("session"), json!({"kind":"string"}), "compiler");
        let mut late = read(json!("session"), shape, "compiler");
        late["id"] = json!("src/a.ts#session-read.70");
        late["location"] = json!({"file":"src/a.ts","line":9,"column":1,"start":70,"end":100});
        late["consumerShapeProof"] = json!({
            "kind":"typeGuard",
            "location":{"file":"src/a.ts","line":10,"column":4,"start":110,"end":130},
        });
        let forward = model(json!([late.clone(), early]));
        assert!(!proven("session", &forward));
        let reversed = model(json!([early, late]));
        assert!(!proven("session", &reversed));
    }

    #[test]
    fn dynamic_keys_stay_unseeded_and_compiler_facts_win() {
        let dynamic = json!({
            "id":"src/a.ts#session-read.20",
            "mechanism":"localStorage",
            "consumerType":{"kind":"unknown"},
            "origin":"compiler",
            "location":{"file":"src/a.ts","line":2,"column":1,"start":20,"end":50},
            "unresolved":"dynamic key"
        });
        assert!(derive_storage_session(&model(json!([dynamic]))).is_none());

        let weak = read(json!("same"), json!({"kind":"string"}), "syntax");
        let mut strong = read(
            json!("same"),
            json!({"kind":"literal","value":"typed"}),
            "compiler",
        );
        strong["id"] = json!("src/a.ts#session-read.10.compiler");
        let model = model(json!([weak, strong]));
        let derived = derive_storage_session(&model).expect("session derives");
        assert_eq!(derived.storage["same"], "typed");
    }
    fn fetch_model(fetch_reads: Value) -> SourceModel {
        serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name":"test","version":"0"},
            "files": [],
            "fetchReads": fetch_reads,
        }))
        .unwrap_or_else(|error| panic!("valid test model: {error}"))
    }

    fn fetch_read(url: Value, shape: Value) -> Value {
        json!({
            "id":"src/api.ts#fetch-read.10",
            "url":url,
            "responseShape":shape,
            "origin":"compiler",
            "location":{"file":"src/api.ts","line":3,"column":5,"start":10,"end":40},
        })
    }

    fn observed_get(path: &str) -> ObservedRequest {
        ObservedRequest {
            method: "GET".into(),
            url: path.into(),
            absolute_url: format!("https://app.test{path}"),
            same_origin: true,
            graphql: None,
            graphql_body: None,
        }
    }

    fn no_graphql_proofs() -> GraphqlProofMap {
        BTreeMap::new()
    }

    #[test]
    fn typed_fetch_answers_only_observed_matching_request() {
        let shape = json!({"kind":"array","item":{"kind":"object","fields":[{"name":"id","shape":{"kind":"string"}}]}});
        let model = fetch_model(json!([
            fetch_read(json!("/api/typed"), shape.clone()),
            fetch_read(json!("/api/not-observed"), shape),
        ]));
        let observed = vec![observed_get("/api/typed")];
        let (resources, provenance, unresolved) =
            derive_response_mocks(&model, &observed, &no_graphql_proofs());
        assert!(resources.contains_key("/api/typed"));
        assert!(!resources.contains_key("/api/not-observed"));
        assert!(provenance["/api/typed"].starts_with("mock: compiler fetch JSON body type"));
        assert!(unresolved.is_empty(), "{unresolved:?}");
    }

    #[test]
    fn untyped_or_dynamic_fetch_observations_stay_unresolved() {
        let shape = json!({"kind":"object","fields":[{"name":"id","shape":{"kind":"string"}}]});
        let mut untyped = fetch_read(json!("/api/untyped"), json!(null));
        untyped
            .as_object_mut()
            .expect("object")
            .remove("responseShape");
        let dynamic = fetch_read(Value::Null, shape);
        let model = fetch_model(json!([untyped, dynamic]));
        let observed = vec![observed_get("/api/untyped"), observed_get("/api/dynamic")];
        let (resources, _, unresolved) =
            derive_response_mocks(&model, &observed, &no_graphql_proofs());
        assert!(resources.is_empty());
        assert!(
            unresolved
                .iter()
                .any(|reason| reason.contains("/api/untyped"))
        );
        assert!(
            unresolved
                .iter()
                .any(|reason| reason.contains("GET /api/dynamic"))
        );
    }

    #[test]
    fn deficient_compiler_fact_does_not_block_a_valid_graphql_proof() {
        let mut untyped = fetch_read(json!("/graphql"), json!(null));
        let object = untyped.as_object_mut().expect("object");
        object.remove("responseShape");
        object.insert("method".into(), json!("POST"));
        let model = fetch_model(json!([untyped]));
        let graphql = ObservedGraphqlRequest {
            query: "query Q { session { id } }".into(),
            operation_name: Some("Q".into()),
        };
        let observed = vec![ObservedRequest {
            method: "POST".into(),
            url: "/graphql".into(),
            absolute_url: "https://app.test/graphql".into(),
            same_origin: true,
            graphql: Some(graphql.clone()),
            graphql_body: None,
        }];
        let mut proofs = GraphqlProofMap::new();
        proofs.insert(
            ("POST".to_owned(), graphql),
            Ok(GraphqlResponseProof {
                shape: json!({"kind":"object","fields":[{"name":"data","shape":{"kind":"object","fields":[{"name":"session","shape":{"kind":"object","fields":[{"name":"id","shape":{"kind":"string"}}]}}]}}]}),
                schema_path: "src/schema.gql".into(),
                schema_kind: "SDL".into(),
            }),
        );
        let (resources, provenance, unresolved) = derive_response_mocks(&model, &observed, &proofs);
        assert!(resources.contains_key("/graphql"), "{resources:?}");
        assert!(
            provenance["/graphql"].starts_with("mock: GraphQL operation response shape"),
            "{provenance:?}"
        );
        assert!(unresolved.is_empty(), "{unresolved:?}");
    }

    #[test]
    fn observed_dynamic_keys_seed_opaque_values_without_overriding_compiler_types() {
        let shape = json!({"kind":"literal","value":"typed"});
        let model = model(json!([read(json!("known"), shape, "compiler")]));
        let observed = vec![
            ObservedStorageRead {
                mechanism: dui_core::source_model::SessionReadMechanism::LocalStorage,
                key: "known".into(),
                value_type: Some("null".into()),
            },
            ObservedStorageRead {
                mechanism: dui_core::source_model::SessionReadMechanism::LocalStorage,
                key: "dynamic-key".into(),
                value_type: Some("null".into()),
            },
        ];
        let derived = derive_observed_storage_session(&model, &observed).expect("observed derives");
        assert_eq!(derived.storage["known"], "typed");
        assert_eq!(derived.storage["dynamic-key"], "mock value for dynamic-key");
        assert!(
            derived.provenance["storage.dynamic-key"]
                .starts_with("mock: deterministic opaque storage string for runtime-observed")
        );
    }

    #[test]
    fn static_derivation_filter_keeps_only_observed_keys_and_provenance() {
        let known_read = read(json!("known"), json!({"kind":"string"}), "compiler");
        let mut other_read = read(json!("other"), json!({"kind":"string"}), "compiler");
        other_read["id"] = json!("src/a.ts#session-read.11");
        other_read["location"]["start"] = json!(50);
        other_read["location"]["end"] = json!(80);
        let model = model(json!([known_read, other_read]));
        let derived = derive_storage_session(&model).expect("static session derives");
        assert!(derived.storage.contains_key("known"));
        assert!(derived.storage.contains_key("other"));

        let filtered = filter_derived_session_to_observed_keys(
            &derived,
            &[ObservedStorageRead {
                mechanism: dui_core::source_model::SessionReadMechanism::LocalStorage,
                key: "known".into(),
                value_type: Some("null".into()),
            }],
        );
        assert!(filtered.storage.contains_key("known"));
        assert!(!filtered.storage.contains_key("other"));
        assert!(filtered.provenance.contains_key("storage.known"));
        assert!(!filtered.provenance.contains_key("storage.other"));
    }
}
