use super::{Bindings, Inventory, Map, capture, cases, digest, idl::Probe, reference, verify_pin};
use serde_json::{Value, json, to_value};

#[test]
fn pin_binds_each_path_and_its_contents_to_the_selected_edition() {
    // Precomputed over these two path/NUL/digest/newline records in lexical order.
    let pin = json!({
        "version": 1,
        "webref": {
            "files": 2,
            "sha256": "a12ef31001d8235ae29a699865aa2f8825ebc4a5c141152e0fb08aed729a0d77"
        },
        "bcd": {"sha256": digest(b"c")}
    });
    let mut files = Map::from([
        ("index.json".to_owned(), digest(b"b")),
        ("idlparsed/test.json".to_owned(), digest(b"a")),
    ]);
    verify_pin(&pin, &files, b"c").expect("pinned sources");
    let mut invalid = pin.clone();
    invalid["version"] = json!(2);
    assert!(verify_pin(&invalid, &files, b"c").is_err());
    assert!(verify_pin(&pin, &files, b"changed").is_err());
    files.remove("idlparsed/test.json");
    assert!(verify_pin(&pin, &files, b"c").is_err());
    files.insert("idlparsed/other.json".to_owned(), digest(b"a"));
    assert!(verify_pin(&pin, &files, b"c").is_err());
    files.remove("idlparsed/other.json");
    files.insert("idlparsed/test.json".to_owned(), digest(b"changed"));
    assert!(verify_pin(&pin, &files, b"c").is_err());
}

fn exposed(global: &str) -> Value {
    json!({"name":"Exposed","rhs":{"type":"identifier","value":global}})
}

fn idl(names: Value, extensions: Value) -> Value {
    json!({"idlparsed":{"idlNames":names,"idlExtendedNames":extensions}})
}

#[test]
fn one_reflection_target_preserves_each_signature_and_partial_source() {
    let base = idl(
        json!({"Store":{
            "name":"Store","type":"interface","extAttrs":[exposed("Window")],
            "members":[
                {"type":"operation","name":"get","arguments":[{"name":"key","idlType":"DOMString"}]},
                {"type":"operation","name":"get","arguments":[{"name":"key","idlType":"long"}]}
            ]
        }}),
        json!({}),
    );
    let extra = idl(
        json!({}),
        json!({"Store":[{
            "name":"Store","type":"interface","partial":true,
            "members":[{"type":"operation","name":"get","arguments":[]}]
        }]}),
    );
    let files = [
        ("idlparsed/base.json", base),
        ("idlparsed/extra.json", extra),
    ];
    let read = |order: [usize; 2]| {
        let (mut index, mut bindings) = (Inventory::default(), Bindings::default());
        for i in order {
            let (path, data) = &files[i];
            bindings.read(&mut index, path, data).expect("valid IDL");
        }
        let probes = bindings.probes().expect("Window bindings");
        assert_eq!(index.counts["idl-operation"], 3);
        assert_eq!(index.counts["idl-argument"], 2);
        assert_eq!(probes.len(), 2);
        let probe = probes.iter().find(|p| p.target.name == "get").expect("get");
        assert_eq!(probe.target.receiver, "Store");
        assert_eq!(probe.sources.len(), 3);
        let arguments: Vec<_> = probe
            .sources
            .iter()
            .map(|source| {
                let row = to_value(&index.rows[source]).expect("member");
                row["details"]["signature"]["arguments"][0]["idlType"].clone()
            })
            .collect();
        assert_eq!(arguments, [json!("DOMString"), json!("long"), Value::Null]);
        serde_json::to_vec(&probes).expect("stable probe output")
    };
    assert_eq!(read([0, 1]), read([1, 0]));
}

#[test]
fn worker_and_hidden_bindings_stay_in_the_index_without_window_probes() {
    let data = idl(
        json!({
            "Window":{"name":"Window","type":"interface","extAttrs":[exposed("Window")]},
            "WorkerGlobalScope":{"name":"WorkerGlobalScope","type":"interface","extAttrs":[exposed("Worker")]},
            "Hidden":{"name":"Hidden","type":"interface",
                "extAttrs":[exposed("Window"),{"name":"LegacyNoInterfaceObject"}],
                "members":[{"name":"inspect","type":"operation"}]},
            "Shared":{"name":"Shared","type":"interface mixin","members":[
                {"name":"storage","type":"attribute","readonly":true},
                {"name":"workerOnly","type":"operation","extAttrs":[exposed("Worker")]}
            ]}
        }),
        json!({
            "WorkerGlobalScope":[{"type":"includes","target":"WorkerGlobalScope","includes":"Shared"}],
            "Window":[
                {"type":"includes","target":"Window","includes":"Shared"},
                {"name":"Window","type":"interface","partial":true,"extAttrs":[exposed("Worker")],
                 "members":[{"type":"operation","name":"workerOnlyPartial"}]}
            ]
        }),
    );
    let (mut index, mut bindings) = (Inventory::default(), Bindings::default());
    bindings
        .read(&mut index, "idlparsed/contexts.json", &data)
        .expect("contexts");
    assert_eq!(index.counts["idl-operation"], 3);
    assert_eq!(index.counts["idl-attribute"], 1);
    let probes = bindings.probes().expect("Window scope");
    assert_eq!(probes.len(), 2);
    let storage = probes
        .iter()
        .find(|p| p.target.name == "storage")
        .expect("mixin");
    assert_eq!(storage.target.receiver, "Window");
    assert_eq!(to_value(storage).expect("binding")["place"], "global");
    assert_eq!(
        storage.sources.iter().next().expect("original member"),
        "idlparsed/contexts.json#/idlparsed/idlNames/Shared/members/0"
    );
}

#[test]
fn static_and_prototype_targets_preserve_their_shared_origin() {
    let data = idl(
        json!({"Buffer":{
            "type":"interface","name":"Buffer",
            "extAttrs":[
                {"name":"Exposed","rhs":{"type":"identifier-list","value":[{"value":"Worker"},{"value":"Window"}]}},
                {"name":"LegacyNamespace","rhs":{"type":"identifier","value":"Library"}}
            ],
            "members":[{"name":"MAX","type":"const"},{"name":"allocate","type":"operation","special":"static"},
                       {"type":"constructor"},{"type":"operation","special":"getter","name":""}]
        }}),
        json!({}),
    );
    let (mut index, mut bindings) = (Inventory::default(), Bindings::default());
    bindings
        .read(&mut index, "idlparsed/library.json", &data)
        .expect("library");
    assert_eq!(index.counts["idl-constructor"], 1);
    assert_eq!(index.counts["idl-operation"], 2);
    let probes = bindings.probes().expect("Window bindings");
    let paths: Vec<_> = probes
        .iter()
        .map(|p| {
            let item = to_value(p).expect("binding");
            json!([item["receiver"], item["place"], item["name"]])
        })
        .collect();
    assert_eq!(
        paths,
        [
            json!(["Library", "static", "Buffer"]),
            json!(["Library.Buffer", "static", "MAX"]),
            json!(["Library.Buffer", "static", "allocate"]),
            json!(["Library.Buffer", "prototype", "MAX"])
        ]
    );
    assert_eq!(probes[1].sources, probes[3].sources);
    assert!(
        probes[0]
            .sources
            .iter()
            .any(|id| id.ends_with("/Buffer/members/2"))
    );
}

#[test]
fn callback_constants_and_constructor_overloads_link_to_their_objects() {
    let data = idl(
        json!({
            "Filter":{"type":"callback interface","name":"Filter","extAttrs":[exposed("Window")],
                "members":[{"type":"const","name":"ACCEPT"},{"type":"operation","name":"accept"}]},
            "Listener":{"type":"callback interface","name":"Listener",
                "members":[{"type":"operation","name":"notify"}]},
            "Image":{"type":"interface","name":"Image","extAttrs":[exposed("Window")],
                "members":[{"type":"constructor"},{"type":"constructor"}]}
        }),
        json!({"Image":[{"name":"Image","type":"interface","partial":true,
            "members":[{"type":"constructor"},{"type":"constructor","extAttrs":[exposed("Worker")]}]}]}),
    );
    let (mut index, mut bindings) = (Inventory::default(), Bindings::default());
    bindings
        .read(&mut index, "idlparsed/test.json", &data)
        .expect("bindings");
    let probes = bindings.probes().expect("Window probes");
    assert_eq!(probes.len(), 3);
    assert_eq!(probes[0].target.name, "Filter");
    assert_eq!(probes[1].target.name, "Image");
    assert_eq!(probes[1].sources.len(), 4);
    assert!(
        probes[1]
            .sources
            .iter()
            .any(|id| id.ends_with("idlExtendedNames/Image/0/members/0"))
    );
    let property = to_value(&probes[2]).expect("constant");
    assert_eq!(property["receiver"], "Filter");
    assert_eq!(property["name"], "ACCEPT");
    assert_eq!(property["place"], "static");
    assert_eq!(index.counts["idl-constructor"], 4);
}

#[test]
fn missing_or_ambiguous_idl_cannot_create_window_evidence() {
    let mut bindings = Bindings::default();
    let mut index = Inventory::default();
    assert!(bindings.probes().is_err());
    assert!(bindings.read(&mut index, "bad.json", &json!({})).is_err());
    let data = idl(
        json!({"Task":{"type":"interface","name":"Task","extAttrs":[exposed("Window")]}}),
        json!({}),
    );
    bindings
        .read(&mut index, "a.json", &data)
        .expect("primary definition");
    assert!(bindings.read(&mut index, "b.json", &data).is_err());
}

#[test]
fn malformed_exposure_or_incomplete_declaration_cannot_be_assumed_visible() {
    let inputs = [
        json!({"type":"interface","name":"Task","extAttrs":[
            {"name":"Exposed","rhs":{"type":"unrecognized"}}]}),
        json!({"type":"interface","name":"Task","extAttrs":[
            {"name":"Exposed","rhs":{"type":"identifier-list"}}]}),
        json!({"type":"interface","name":"Task","members":[{"name":"cancel"}]}),
        json!({"type":"callback","name":"Task","arguments":[{"idlType":"long"}]}),
    ];
    for input in inputs {
        let data = idl(json!({"Task":input}), json!({}));
        assert!(
            Bindings::default()
                .read(&mut Inventory::default(), "bad.json", &data)
                .is_err(),
            "{data}"
        );
    }
}

#[test]
fn invalid_source_sections_do_not_silently_become_empty_inventories() {
    for (path, data) in [
        (
            "events/bad.json",
            json!({"events":[{"type":"change","targets":[null]}]}),
        ),
        ("elements/bad.json", json!({})),
        (
            "css/bad.json",
            json!({"properties":[{"name":"draw","values":{}}]}),
        ),
        ("css/bad.json", json!({"selectors":[{"name":""}]})),
        ("unknown/bad.json", json!({})),
    ] {
        assert!(
            Inventory::default().read(path, &data).is_err(),
            "{path} {data}"
        );
    }
}

#[test]
fn duplicate_source_pointers_cannot_replace_data_or_inflate_counts() {
    let mut inventory = Inventory::default();
    let data = json!({"events":[{"type":"change","targets":["Window","WorkerGlobalScope"]}]});
    inventory.read("events/a.json", &data).expect("two targets");
    assert!(inventory.read("events/a.json", &data).is_err());
    assert_eq!(inventory.counts["events"], 1);
    assert_eq!(inventory.counts["event-target"], 2);
    let worker =
        to_value(&inventory.rows["events/a.json#/events/0/targets/1"]).expect("worker event");
    assert_eq!(worker["name"], "WorkerGlobalScope");
    assert_eq!(worker["details"]["event"], "change");
}

#[test]
fn nested_grammar_and_compatibility_subfeatures_keep_distinct_pointers() {
    let mut inventory = Inventory::default();
    let data = json!({"atrules":[{"name":"@example","descriptors":[
        {"name":"choice","values":[{"name":"outer","values":[{"name":"inner"}]}]}
    ]}],"warnings":[{"name":"choice"}]});
    inventory.read("css/a.json", &data).expect("descriptor");
    assert_eq!(inventory.counts["css-values"], 2);
    assert_eq!(inventory.counts["css-warnings"], 1);
    assert!(
        inventory
            .rows
            .contains_key("css/a.json#/atrules/0/descriptors/0/values/0/values/0")
    );
    let bcd = json!({"api":{"Storage":{"__compat":{},
        "access/~":{"__compat":{"status":{"experimental":true}}}}}});
    inventory.compatibility(&bcd, "", "").expect("BCD");
    assert_eq!(inventory.counts["bcd-api"], 2);
    let row =
        to_value(&inventory.rows["data.json#/api/Storage/access~1~0/__compat"]).expect("feature");
    assert_eq!(row["details"]["status"]["experimental"], true);
    assert_eq!(inventory.rows.len(), 7);
}

#[test]
fn uncrawled_specs_and_missing_test_paths_remain_visible() {
    let mut inventory = Inventory::default();
    let mut data = json!({"stats":{"errors":0,"crawled":3},"results":[
        {"shortname":"first","tests":{"testPaths":[]}},
        {"shortname":"second","crawled":"https://example.test/second"},
        {"shortname":"third","crawled":"https://example.test/third","tests":{"testPaths":["api"]}}
    ]});
    inventory.read("index.json", &data).expect("index");
    assert_eq!(inventory.counts["spec"], 3);
    assert_eq!(inventory.uncrawled, ["first".to_owned()].into());
    assert_eq!(inventory.no_tests, 2);
    data["stats"]["crawled"] = json!(2);
    assert!(Inventory::default().read("index.json", &data).is_err());
}

fn example_probes(members: Value) -> Vec<Probe> {
    let data = idl(
        json!({"Index":{
            "type":"interface","name":"Index","members":members,"extAttrs":[exposed("Window")]
        }}),
        json!({}),
    );
    let mut bindings = Bindings::default();
    bindings
        .read(&mut Inventory::default(), "sample.json", &data)
        .expect("sample IDL");
    bindings.probes().expect("Window probes")
}

#[test]
fn aliases_factories_and_unforgeable_attributes_preserve_their_receivers() {
    let data = idl(
        json!({"Event":{
            "type":"interface","name":"Event","extAttrs":[exposed("Window"),
                {"name":"LegacyFactoryFunction","rhs":{"type":"identifier","value":"Factory"}},
                {"name":"LegacyWindowAlias","rhs":{"type":"identifier-list","value":[{"value":"A"},{"value":"B"}]}}
            ],"members":[{"type":"attribute","name":"isTrusted","extAttrs":[{"name":"LegacyUnforgeable"}]}]
        }}),
        json!({}),
    );
    let mut bindings = Bindings::default();
    bindings
        .read(&mut Inventory::default(), "sample.json", &data)
        .expect("legacy IDL");
    let probes = bindings.probes().expect("receivers");
    let labels: Vec<_> = probes.iter().map(|p| p.target.name.as_str()).collect();
    assert_eq!(labels, ["A", "B", "Event", "Factory", "isTrusted"]);
    assert_eq!(probes[0].sources, probes[2].sources);
    assert_eq!(to_value(&probes[4]).expect("probe")["place"], "instance");
    assert_eq!(probes[4].target.receiver, "Event");
}

#[test]
fn collection_bindings_retain_derived_sources_and_respect_mutability() {
    let names = |member: Value| {
        example_probes(json!([member]))
            .into_iter()
            .map(|p| p.target.name)
            .collect::<Vec<_>>()
    };
    let readonly = names(json!({"type":"maplike","readonly":true}));
    assert!(readonly.iter().any(|s| s == "get"));
    assert!(
        !readonly
            .iter()
            .any(|s| matches!(s.as_str(), "delete" | "set" | "clear"))
    );
    let writable = names(json!({"type":"setlike","readonly":false}));
    for name in [
        "add",
        "delete",
        "clear",
        "has",
        "size",
        "@@iterator",
        "entries",
        "keys",
        "values",
        "forEach",
    ] {
        assert!(writable.iter().any(|s| s == name), "{name}");
    }
    assert_eq!(
        names(json!({"type":"async_iterable","idlType":["byte"]})),
        ["Index", "@@asyncIterator", "values"]
    );
    assert_eq!(
        names(json!({"type":"async_iterable","idlType":["key","value"]})),
        ["Index", "@@asyncIterator", "entries", "keys", "values"]
    );
    let probes = example_probes(json!([
        {"type":"operation","special":"getter","arguments":[{"name":"index","idlType":{"idlType":"unsigned long"}}]},
        {"type":"iterable","idlType":["item"]},
        {"type":"attribute","special":"stringifier","name":"href"}
    ]));
    assert_eq!(
        probes
            .iter()
            .find(|p| p.target.name == "@@iterator")
            .expect("iterator")
            .sources
            .len(),
        2
    );
    assert!(probes.iter().any(|p| p.target.name == "toString"));
}

#[test]
fn independent_manifest_requires_distinct_ids_and_known_bindings() {
    let probes = example_probes(json!([{"type":"operation","name":"get"}]));
    let case = json!({"id":"index.get","bindings":["Index.prototype.get"]});
    let good = cases::resolve(&json!([case]).to_string(), &probes).expect("case index");
    assert_eq!(good["index.get"]["Index.prototype.get"], 1);
    for bad in [
        json!([]),
        json!([case, case]),
        json!([{"id":"index.get","bindings":[]}]),
        json!([{"id":"index.get","bindings":["Index.get"]}]),
        json!([{"id":"index.get","bindings":["Index","Index"]}]),
    ] {
        assert!(cases::resolve(&bad.to_string(), &probes).is_err(), "{bad}");
    }
}

#[test]
fn missing_fragments_unknown_codes_and_symmetric_case_omissions_fail() {
    let manifest = Map::from([("case".to_owned(), Map::new())]);
    let first = r#"DUI_00000_{"exposure":"F","#;
    let last = r#"DUI_00001_"behavior":{"case":true}}"#;
    assert!(capture::decode([first, last].into_iter(), 1, &manifest).is_ok());
    assert!(capture::decode([first, last].into_iter(), 2, &manifest).is_err());
    assert!(capture::decode([first, first, last].into_iter(), 1, &manifest).is_err());
    assert!(capture::decode([last].into_iter(), 1, &manifest).is_err());
    for (code, behavior) in [
        ("?", json!({"case":true})),
        ("F", json!({})),
        ("F", json!({"other":true})),
    ] {
        let bad = format!("DUI_00000_{}", json!({"exposure":code,"behavior":behavior}));
        assert!(capture::decode([bad.as_str()].into_iter(), 1, &manifest).is_err());
    }
}

#[test]
fn equal_absence_is_a_gap_and_mismatched_environments_block_comparison() {
    let probes = example_probes(json!([{"type":"operation","name":"get"}]));
    let reference = json!({"width":390,"height":844,"secure":true,"origin":"https://dui.invalid","language":"en-US",
        "exposure":"FM","behavior":{"blocked":{"unavailable":"x"},"same":false,"call":1,"null":null}});
    let mut actual = reference.clone();
    actual["behavior"]["call"] = json!(2);
    let result = capture::compare(&reference, &actual, &probes).expect("comparable");
    assert_eq!(result["behaviorCases"], 4);
    assert_eq!(
        result["behaviorGaps"].as_object().expect("results").len(),
        3
    );
    assert_eq!(result["descriptorGaps"][0]["target"]["name"], "get");
    assert_eq!(result["descriptorPairs"]["MM"], 1);
    assert_eq!(result["behaviorUnavailable"], json!(["blocked", "null"]));
    assert_eq!(result["descriptorDifferences"], 0);
    assert_eq!(result["descriptorInconclusiveEqual"], 1);
    actual["exposure"] = json!("FR");
    let changed = capture::compare(&reference, &actual, &probes).expect("different descriptor");
    assert_eq!(changed["descriptorDifferences"], 1);
    assert_eq!(changed["descriptorInconclusiveEqual"], 0);
    assert_eq!(changed["descriptorPairs"]["MR"], 1);
    assert!(result.get("verified").is_none());
    for field in [
        "width", "height", "language", "secure", "origin", "behavior", "exposure",
    ] {
        let mut invalid = actual.clone();
        invalid[field] = Value::Null;
        assert!(
            capture::compare(&reference, &invalid, &probes).is_err(),
            "{field}"
        );
    }
}

#[test]
fn raw_boolean_null_undefined_and_missing_calls_are_distinct() {
    let probes = example_probes(json!([]));
    let reference = json!({"width":390,"height":844,"secure":true,"language":"en-US",
    "origin":"https://dui.invalid","exposure":"F","behavior":{
        "toggle":[true,false],"oldValue":[[null,"first"]],
        "getAll":["first","second"],"unaffected":true
    }});
    let mut actual = reference.clone();
    actual["behavior"]["toggle"][1] = json!({"jsType":"undefined"});
    actual["behavior"]["oldValue"][0][0] = json!({"jsType":"undefined"});
    actual["behavior"]["getAll"] = json!({"unavailable":"getAll"});
    let comparison = capture::compare(&reference, &actual, &probes).expect("comparable");
    assert_eq!(comparison["behaviorCases"], 4);
    assert_eq!(comparison["behaviorUnavailable"], json!(["getAll"]));
    let gaps = comparison["behaviorGaps"].as_object().expect("differences");
    assert_eq!(gaps.len(), 3);
    assert!(!gaps.contains_key("unaffected"));
    assert_eq!(gaps["toggle"]["reference"][1], false);
    assert_eq!(gaps["oldValue"]["dui"][0][0]["jsType"], "undefined");
    actual["origin"] = json!("https://dui.invalid:8443");
    assert!(capture::compare(&reference, &actual, &probes).is_err());
}

#[test]
fn missing_prerequisites_keep_the_observed_primitive_and_other_cases() {
    let probes = example_probes(json!([]));
    let reference = json!({"width":390,"height":844,"secure":true,"language":"en-US",
    "origin":"https://dui.invalid","exposure":"F","behavior":{
        "canvas":{"unavailable":"CanvasRenderingContext2D","value":null},
        "observer":[["before","after"],0],
        "unaffected":false
    }});
    for raw in [json!(false), json!(0), json!({"jsType":"undefined"})] {
        let mut actual = reference.clone();
        actual["behavior"]["canvas"]["value"] = raw.clone();
        actual["behavior"]["observer"] = json!({"exception":null,"value":raw});
        let result = capture::compare(&reference, &actual, &probes).expect("comparable");
        assert_eq!(result["behaviorCases"], 3);
        assert_eq!(result["behaviorUnavailable"], json!(["canvas", "observer"]));
        let gaps = &result["behaviorGaps"];
        assert_eq!(gaps["canvas"]["reference"]["value"], Value::Null);
        assert_eq!(gaps["canvas"]["dui"]["value"], raw);
        assert_eq!(gaps["observer"]["dui"]["value"], raw);
        assert!(gaps.get("unaffected").is_none());
    }
}

#[test]
fn repeated_behavior_keys_nested_results_and_contexts_are_rejected() {
    let cases = Map::from([("a".into(), Map::new())]);
    let decode = |data: &str| {
        let part = format!("DUI_00000_{data}");
        capture::decode([part.as_str()].into_iter(), 1, &cases)
    };
    for invalid in [
        r#"{"exposure":"F","behavior":{"a":false,"a":true}}"#,
        r#"{"exposure":"F","behavior":{"a":false,"\u0061":true}}"#,
        r#"{"exposure":"F","behavior":{"a":[{"n":0,"n":1}]}}"#,
        r#"{"exposure":"F","behavior":{"a":0},"behavior":{"a":1}}"#,
        r#"{"exposure":"F","behavior":{"a":0},"width":1,"width":2}"#,
        r#"{"exposure":"F","behavior":{"a":true}}null"#,
    ] {
        assert!(decode(invalid).is_err(), "{invalid}");
    }
    let good = r#"{"exposure":"F","behavior":{"a":[null,false,-1,2,3.25,"ok"]}}"#;
    assert_eq!(
        decode(good).expect("unique"),
        serde_json::from_str::<Value>(good).expect("JSON")
    );
}

#[test]
fn replay_rejects_stale_builds_errors_and_unmatched_contexts() {
    let cases = Map::from([("case".to_owned(), Map::new())]);
    let assets = json!({"api_bg.wasm":digest(b"same module")});
    let observation = json!({"exposure":"F","behavior":{"case":false},"width":390,"height":844,"secure":true,"origin":"https://dui.invalid","language":"en-US"});
    let part = format!("DUI_00000_{observation}");
    let file = json!({"version":1,"browser":"independent 1","origin":"https://dui.invalid/","assets":assets,
        "cells":[{"width":390,"height":844,"errors":[],"fragments":[part]}]});
    let replay = |v: &Value| reference::recorded(v.to_string().as_bytes(), &assets, 1, &cases);
    let valid = replay(&file).expect("reference");
    assert_eq!(valid.observations, [observation]);
    let positional = json!([1, file["browser"], file["origin"], assets, file["cells"]]);
    assert!(replay(&positional).is_err());
    let mut positional_cell = file.clone();
    positional_cell["cells"][0] = json!([390, 844, [], [part]]);
    assert!(replay(&positional_cell).is_err());
    let duplicates = file
        .to_string()
        .replace(r#""assets":{"#, r#""assets":{"api_bg.wasm":"old","#);
    assert!(reference::recorded(duplicates.as_bytes(), &assets, 1, &cases).is_err());
    for (path, value) in [
        ("/assets/api_bg.wasm", json!(digest(b"other module"))),
        ("/cells/0/errors", json!(["page error"])),
        ("/cells/0/width", json!(1440)),
        ("/cells/0/height", json!(920)),
        (
            "/cells/0/fragments",
            json!([part.replace("dui.invalid", "other.invalid")]),
        ),
        ("/cells/0/fragments", json!(["unrelated", part])),
        ("/cells", json!([])),
        ("/browser", json!("")),
        ("/browser", json!("WebKit")),
        ("/browser", json!("Firefox nightly")),
        ("/browser", json!("Chrome 159..2")),
        ("/browser", json!(" 26.2")),
        ("/origin", json!("https://unrelated.invalid/")),
        ("/version", json!(2)),
    ] {
        let mut bad = file.clone();
        *bad.pointer_mut(path).expect("field") = value;
        assert!(replay(&bad).is_err(), "{path}");
    }
}

#[test]
fn chromium_requires_an_observed_root_at_the_reported_width() {
    let cases = Map::from([("case".to_owned(), Map::new())]);
    let fragment = r#"DUI_00000_{"width":375,"origin":"http://127.0.0.1:32179","secure":true,"exposure":"M","behavior":{"case":true}}"#;
    let mut source = json!({"browser":{"product":"test 1"},"coverage":{"planned":1,"captured":1,"verified":1},"cells":[{
        "status":"verified","path":"/","width":375,"observation":{"renderTree":[{"text":fragment}]}
    }]});
    assert_eq!(
        reference::chromium(&source, 1, &cases).expect("root").base,
        "http://127.0.0.1:32179/"
    );
    for origin in [
        "https://dui.invalid",
        "http://127.0.0.1:0",
        "http://127.0.0.1:99999",
        "http://127.0.0.1:4200/other",
    ] {
        let mut bad = source.clone();
        bad["cells"][0]["observation"]["renderTree"][0]["text"] =
            json!(fragment.replace("http://127.0.0.1:32179", origin));
        assert!(reference::chromium(&bad, 1, &cases).is_err(), "{origin}");
    }
    let mut partial = source.clone();
    partial["coverage"]["planned"] = json!(2);
    assert!(reference::chromium(&partial, 1, &cases).is_err());
    for (key, value) in [
        ("status", json!("unverified")),
        ("path", json!("/other")),
        ("width", json!(1440)),
    ] {
        let mut bad = source.clone();
        bad["cells"][0][key] = value;
        assert!(reference::chromium(&bad, 1, &cases).is_err(), "{key}");
    }
    source["cells"][0]["observation"]["renderTree"] = json!([]);
    assert!(reference::chromium(&source, 1, &cases).is_err());
}
