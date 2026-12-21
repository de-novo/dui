use super::*;

#[test]
fn semantic_queries_skip_internal_slots_and_carry_binding_metadata() {
    let model: SourceModel = serde_json::from_str(include_str!(
        "../../../dui-expand/tests/fixtures/obora-shaped-model.json"
    ))
    .expect("fixture");
    let queries = semantic_type_queries(&model);
    assert!(!queries.is_empty());
    assert!(
        queries.iter().all(|query| !query["id"]
            .as_str()
            .is_some_and(|id| id.ends_with(".$previewLocale"))),
        "internal preview context slots must not consume the compiler query budget"
    );
    assert!(
        queries
            .iter()
            .all(|query| query.get("name").is_some() && query.get("slotKind").is_some()),
        "the service needs the public slot name and kind to interpret broad binding positions"
    );
}

#[test]
fn enriched_compiler_shapes_do_not_displace_existing_review_states() {
    let mut raw: Value = serde_json::from_str(include_str!(
        "../../../dui-expand/tests/fixtures/obora-shaped-model.json"
    ))
    .expect("fixture");
    let location = json!({"file":"src/noise.tsx","line":1,"column":1,"start":0,"end":8});
    let noise_ids = (0..12)
        .map(|index| format!("src/noise.tsx#Noise.enriched{index}"))
        .collect::<Vec<_>>();
    let noise_slots = noise_ids
        .iter()
        .enumerate()
        .map(|(index, id)| {
            json!({
                "id":id,
                "name":format!("enriched{index}"),
                "kind":"external",
                "type":{"kind":"unknown"},
                "origin":"syntax",
                "location":location.clone(),
            })
        })
        .collect::<Vec<_>>();
    raw["components"]
        .as_array_mut()
        .expect("components")
        .insert(
            0,
            json!({
                "id":"src/noise.tsx#Noise",
                "name":"Noise",
                "location":location.clone(),
                "slots":noise_slots,
                "root":{
                    "kind":"element",
                    "id":"src/noise.tsx#Noise@0",
                    "tag":"main",
                    "children":[],
                    "location":location.clone(),
                },
            }),
        );
    let model: SourceModel = serde_json::from_value(raw).expect("model");
    let bag_id = "src/routes/login.tsx#LoginPage.bag";
    assert!(
        type_queries(&model)
            .iter()
            .any(|query| query["id"] == json!(bag_id)),
        "the regression input is inside the legacy type-query budget"
    );

    let boolean_fields = (0..64)
            .map(|index| {
                json!({"name":format!("field{index}"),"optional":false,"shape":{"kind":"boolean"}})
            })
            .collect::<Vec<_>>();
    let rich_object = json!({"kind":"object","fields":boolean_fields});
    let mut rows = noise_ids
        .iter()
        .map(|id| {
            json!({
                "id":id,
                "type":"RichNoise",
                "shape":rich_object,
                "evidence":"checked",
                "targetIdentifier":false
            })
        })
        .collect::<Vec<_>>();
    rows.push(json!({
        "id":bag_id,
        "type":"Bag | null",
        "shape":{"kind":"union","members":[
            {"kind":"literal","value":null},
            {"kind":"object","fields":[
                {"name":"busy","optional":false,"shape":{"kind":"boolean"}},
                {"name":"step","optional":false,"shape":{"kind":"union","members":[
                    {"kind":"literal","value":"email"},
                    {"kind":"literal","value":"password"}
                ]}}
            ]}
        ]},
        "evidence":"checked",
        "targetIdentifier":true
    }));
    let oracle = json!({"inputTypes":rows});
    let dir = tempfile::tempdir().expect("project");
    let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
        .expect("inputs")
        .expect("generated");
    let states = inputs["states"].as_object().expect("states");
    assert_eq!(
        states["mock:LoginPage.bag-object"]["slots"][bag_id]["busy"],
        json!(false),
        "the pre-overlay Obora review state must survive richer compiler-only shapes"
    );
    let noise_states = states
        .keys()
        .filter(|name| name.starts_with("mock:Noise.enriched"))
        .count();
    assert!(
        noise_states < 12 * 65,
        "enriched-only variants are lower priority under the variant cap: {noise_states}"
    );
    let diag = inputs["diagnostics"]
        .as_object()
        .expect("truncating enriched variants must emit explicit diagnostics");
    assert_eq!(diag["truncated"], json!(true));
    assert_eq!(diag["code"], json!("generated-state-budget-exceeded"));
    assert_eq!(
        diag["counts"]["mocksOmitted"].as_u64(),
        Some((12 * 65 - noise_states) as u64)
    );
}
