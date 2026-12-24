use super::*;
use dui_core::source_model::SourceModel;
use serde_json::json;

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
fn a_key_of_which_only_a_text_type_is_known_gets_no_value() {
    let text = json!({"kind":"string"});
    let number = json!({"kind":"number"});
    let absent = json!({"kind":"literal","value":null});
    for shape in [
        text.clone(),
        json!({"kind":"union","members":[text.clone(), absent]}),
        json!({"kind":"union","members":[number, text.clone()]}),
    ] {
        let read_only = model(json!([read(json!("session"), shape.clone(), "compiler")]));
        assert!(derive_storage_session(&read_only).is_none(), "{shape}");
        let written = model_with_writes(
            json!([read(json!("session"), text.clone(), "compiler")]),
            json!([write("session", shape.clone(), 4)]),
        );
        assert!(derive_storage_session(&written).is_none(), "{shape}");
        assert!(!proven("session", &written));
    }
}

#[test]
fn keys_that_nothing_states_are_named_with_their_store() {
    let model = model(json!([read(
        json!("mode"),
        json!({"kind":"literal","value":"dark"}),
        "compiler"
    ),]));
    let observed = |mechanism, key: &str| ObservedStorageRead {
        mechanism,
        key: key.into(),
        value_type: None,
    };
    let reads = [
        observed(SessionReadMechanism::SessionStorage, "mode"),
        observed(SessionReadMechanism::LocalStorage, "token"),
        observed(SessionReadMechanism::LocalStorage, "mode"),
        observed(SessionReadMechanism::DocumentCookie, "all"),
    ];
    assert_eq!(
        unstated_keys(&model, &reads),
        ["sessionStorage.mode", "storage.token"]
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
    let mut guarded = read(
        json!("session"),
        json!({"kind":"object","fields":[{"name":"id","shape":{"kind":"string"}}]}),
        "compiler",
    );
    guarded["consumerShapeProof"] = json!({
        "kind":"typeGuard",
        "location":{"file":"src/a.ts","line":10,"column":4,"start":110,"end":130},
    });
    let model = model_with_writes(json!([guarded]), json!([one, other]));
    assert!(!proven("session", &model));
    assert!(derive_storage_session(&model).is_none());
}

#[test]
fn unproven_read_does_not_hide_a_consistent_reader_proof_and_conflicts_state_nothing() {
    let shape = json!({"kind":"object","fields":[{"name":"id","shape":{"kind":"string"}}]});
    let early = read(json!("session"), json!({"kind":"string"}), "compiler");
    let mut late = read(json!("session"), shape, "compiler");
    late["id"] = json!("src/a.ts#session-read.70");
    late["location"] = json!({"file":"src/a.ts","line":9,"column":1,"start":70,"end":100});
    late["consumerShapeProof"] = json!({
        "kind":"typeGuard",
        "location":{"file":"src/a.ts","line":10,"column":4,"start":110,"end":130},
    });
    for ordered in [
        model(json!([late.clone(), early.clone()])),
        model(json!([early.clone(), late.clone()])),
    ] {
        assert!(proven("session", &ordered));
        let derived = derive_storage_session(&ordered).expect("session derives");
        let value: Value = serde_json::from_str(&derived.storage["session"]).expect("json value");
        assert_eq!(value, json!({"id":"mock id"}));
        assert!(
            derived.provenance["storage.session"]
                .contains("compiler type guard shape at src/a.ts:10"),
            "{}",
            derived.provenance["storage.session"]
        );
    }

    let mut conflicting = read(
        json!("session"),
        json!({"kind":"object","fields":[{"name":"level","shape":{"kind":"number"}}]}),
        "compiler",
    );
    conflicting["id"] = json!("src/b.ts#session-read.90");
    conflicting["location"] = json!({"file":"src/b.ts","line":12,"column":1,"start":90,"end":120});
    conflicting["consumerShapeProof"] = json!({
        "kind":"annotatedBinding",
        "location":{"file":"src/b.ts","line":12,"column":7,"start":96,"end":120},
    });
    let conflict_model = model(json!([early, late, conflicting]));
    assert!(!proven("session", &conflict_model));
    assert!(derive_storage_session(&conflict_model).is_none());
}

#[test]
fn nullable_structured_reader_proof_seeds_canonical_json_and_bare_nullable_string_gets_no_value() {
    let nullable_user = json!({
        "kind":"union",
        "members":[
            {"kind":"literal","value":null},
            {"kind":"object","fields":[
                {"name":"id","shape":{"kind":"string"}},
                {"name":"name","shape":{"kind":"string"}}
            ]}
        ]
    });
    let mut annotated = read(json!("nullable-user"), nullable_user, "compiler");
    annotated["consumerShapeProof"] = json!({
        "kind":"annotatedBinding",
        "location":{"file":"src/reader.ts","line":5,"column":7,"start":50,"end":75},
    });
    let nullable_string = json!({
        "kind":"union",
        "members":[
            {"kind":"literal","value":null},
            {"kind":"string"}
        ]
    });
    let mut bare_nullable = read(json!("bare-nullable"), nullable_string, "compiler");
    bare_nullable["id"] = json!("src/reader.ts#session-read.90");
    bare_nullable["location"] =
        json!({"file":"src/reader.ts","line":11,"column":3,"start":90,"end":120});
    bare_nullable["consumerShapeProof"] = json!({
        "kind":"annotatedBinding",
        "location":{"file":"src/reader.ts","line":11,"column":3,"start":90,"end":120},
    });
    let model = model(json!([annotated, bare_nullable]));
    assert!(proven("nullable-user", &model));
    assert!(!proven("bare-nullable", &model));
    let derived = derive_storage_session(&model).expect("session derives");
    let value: Value = serde_json::from_str(&derived.storage["nullable-user"]).expect("json value");
    assert_eq!(value, json!({"id":"mock id","name":"mock name"}));
    assert!(
        derived.provenance["storage.nullable-user"]
            .contains("compiler annotated binding shape at src/reader.ts:5"),
        "{}",
        derived.provenance["storage.nullable-user"]
    );
    assert!(!derived.storage.contains_key("bare-nullable"));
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
    let (resources, _, unresolved) = derive_response_mocks(&model, &observed, &no_graphql_proofs());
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
fn an_observed_key_gets_the_value_of_its_type_and_a_dynamic_one_none() {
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
    assert!(!derived.storage.contains_key("dynamic-key"));
}

#[test]
fn static_derivation_filter_keeps_only_observed_keys_and_provenance() {
    let known_read = read(json!("known"), json!({"kind":"boolean"}), "compiler");
    let mut other_read = read(json!("other"), json!({"kind":"boolean"}), "compiler");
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
