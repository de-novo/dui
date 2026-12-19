//! Generic session evidence for browserless execution.
//!
//! The extraction here is deliberately behavioral and type-directed. It records every
//! statically resolvable standard storage or cookie key read by project source. It does
//! not infer meaning from file, function, prop, or key names; the runtime itself decides
//! whether seeded values alter execution.

use dui_core::source_model::{SessionReadMechanism, SessionShapeProofKind, SourceModel};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// A same-origin request the default browserless execution attempted but could not answer.
/// The worker is the observation source; derivation never infers traffic from source text.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ObservedRequest {
    pub method: String,
    pub url: String,
}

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
    (
        deterministic_mock_value(key),
        "standard storage string type",
    )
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

fn normalize_fetch_url_key(url: &str) -> String {
    if url.starts_with('/') {
        return url.split('#').next().unwrap_or(url).to_owned();
    }
    if let Ok(parsed) = url::Url::parse(url) {
        let mut key = parsed.path().to_owned();
        if let Some(query) = parsed.query() {
            key.push('?');
            key.push_str(query);
        }
        return key;
    }
    url.split('#').next().unwrap_or(url).to_owned()
}

fn response_body_from_shape(shape: &Value) -> Option<Value> {
    object_shape_value(shape, 0, 0).or_else(|| scalar_shape_value(shape))
}

fn shapes_conflict(left: &Value, right: &Value) -> bool {
    left != right
}

/// Derive response bodies only for requests observed during execution and only when the
/// official compiler proved a JSON body shape at that exact fetch site. Unobserved fetch
/// facts do not create traffic answers; observed requests without a matching typed fact stay
/// pending and are reported as unresolved.
pub fn derive_response_mocks(
    model: &SourceModel,
    observed_requests: &[ObservedRequest],
) -> (
    BTreeMap<String, Value>,
    BTreeMap<String, String>,
    Vec<String>,
) {
    let mut resources = BTreeMap::<String, Value>::new();
    let mut resource_shapes = BTreeMap::<String, Value>::new();
    let mut provenance = BTreeMap::<String, String>::new();
    let mut unresolved = Vec::<String>::new();
    let mut matched_reads = Vec::<String>::new();

    for read in &model.fetch_reads {
        let Some(url) = read.url.as_deref() else {
            continue;
        };
        let key = normalize_fetch_url_key(url);
        let matching = observed_requests
            .iter()
            .filter(|request| {
                request.url == key
                    && read
                        .method
                        .as_deref()
                        .unwrap_or("GET")
                        .eq_ignore_ascii_case(&request.method)
            })
            .count();
        if matching == 0 {
            continue;
        }
        matched_reads.push(key.clone());
        let Some(shape) = read.response_shape.as_ref() else {
            unresolved.push(format!(
                "{key}: fetch JSON body consumer type is not proven at {}:{}",
                read.location.file, read.location.line
            ));
            continue;
        };
        let Some(body) = response_body_from_shape(shape) else {
            unresolved.push(format!(
                "{key}: fetch JSON body type cannot produce deterministic data at {}:{}",
                read.location.file, read.location.line
            ));
            continue;
        };
        if let Some(existing_shape) = resource_shapes.get(&key) {
            if shapes_conflict(existing_shape, shape) {
                resources.remove(&key);
                resource_shapes.remove(&key);
                provenance.remove(&key);
                unresolved.push(format!(
                    "{key}: conflicting compiler-proven response shapes"
                ));
                continue;
            }
        } else {
            resource_shapes.insert(key.clone(), shape.clone());
            resources.insert(
                key.clone(),
                json!({"body":body,"contentType":"application/json"}),
            );
            provenance.insert(
                key.clone(),
                format!(
                    "mock: compiler fetch JSON body type at {}:{}",
                    read.location.file, read.location.line
                ),
            );
        }
    }

    for request in observed_requests {
        if matched_reads.iter().any(|key| key == &request.url)
            && !unresolved
                .iter()
                .any(|reason| reason.starts_with(&format!("{}:", request.url)))
        {
            continue;
        }
        if !resources.contains_key(&request.url) {
            unresolved.push(format!(
                "{} {}: no compiler-proven typed fetch response",
                request.method, request.url
            ));
        }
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

    #[test]
    fn typed_fetch_answers_only_observed_matching_request() {
        let shape = json!({"kind":"array","item":{"kind":"object","fields":[{"name":"id","shape":{"kind":"string"}}]}});
        let model = fetch_model(json!([
            fetch_read(json!("/api/typed"), shape.clone()),
            fetch_read(json!("/api/not-observed"), shape),
        ]));
        let observed = vec![ObservedRequest {
            method: "GET".into(),
            url: "/api/typed".into(),
        }];
        let (resources, provenance, unresolved) = derive_response_mocks(&model, &observed);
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
        let observed = vec![
            ObservedRequest {
                method: "GET".into(),
                url: "/api/untyped".into(),
            },
            ObservedRequest {
                method: "GET".into(),
                url: "/api/dynamic".into(),
            },
        ];
        let (resources, _, unresolved) = derive_response_mocks(&model, &observed);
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
