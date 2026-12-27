use super::super::idl::Bindings;
use super::{Inventory, Value, index, json};

fn attr(name: &str, value: &str) -> Value {
    json!({"name":name,"rhs":{"type":"identifier","value":value}})
}

fn exposed(value: &str) -> Value {
    attr("Exposed", value)
}

fn world() -> Value {
    json!({"idlparsed":{"idlNames":{
        "Window":{"type":"interface","name":"Window","extAttrs":[attr("Global","Window"),exposed("Window")]},
        "Dedicated":{"type":"interface","name":"Dedicated","extAttrs":[
            {"name":"Global","rhs":{"type":"identifier-list","value":[{"value":"Worker"},{"value":"DedicatedWorker"}]}},
            exposed("DedicatedWorker")]},
        "Shared":{"type":"interface","name":"Shared","extAttrs":[attr("Global","Worker"),exposed("Worker")]},
        "WorkerBase":{"type":"interface","name":"WorkerBase","extAttrs":[exposed("Worker"),{"name":"SecureContext"}]}
    },"idlExtendedNames":{}}})
}

fn collect(data: Value, reverse: bool) -> (Inventory, Vec<super::Probe>) {
    let mut files = [("roots", world()), ("feature", data)];
    if reverse {
        files.reverse();
    }
    let (mut inventory, mut bindings) = (Inventory::default(), Bindings::default());
    for (path, file) in files {
        bindings
            .read(&mut inventory, path, &file)
            .expect("IDL input");
    }
    (inventory, bindings.probes().expect("Window"))
}

fn run(data: Value) -> (Vec<Value>, Value) {
    let (inventory, probes) = collect(data.clone(), false);
    let result = index(&inventory, &probes).expect("realms");
    let (reversed, probes) = collect(data, true);
    assert_eq!(result, index(&reversed, &probes).expect("reverse order"));
    assert_eq!(result.1["unmatchedWindowLinks"], json!([]));
    assert_eq!(result.1["missingWindowTargets"], json!([]));
    result
}

#[test]
fn a_mixin_keeps_each_host_placement_and_conditions_per_path() {
    let (rows, stats) = run(json!({"idlparsed":{
        "idlNames":{"SharedOps":{"type":"interface mixin","name":"SharedOps"}},
        "idlExtendedNames":{
            "Window":[{"type":"includes","target":"Window","includes":"SharedOps"}],
            "WorkerBase":[{"type":"includes","target":"WorkerBase","includes":"SharedOps"}],
            "SharedOps":[{"name":"SharedOps","type":"interface mixin","partial":true,
                "members":[{"type":"operation","name":"fetch"}]}]
        }
    }}));
    let paths: Vec<_> = rows
        .iter()
        .filter(|r| r["targets"][0]["name"] == "fetch")
        .collect();
    assert_eq!(paths.len(), 3);
    for path in paths {
        assert!(path["includes"].is_string());
        let target = &path["targets"][0];
        if path["global"] == "Window" {
            assert_eq!(target["place"], "global");
            assert_eq!(path["conditions"], json!([]));
            assert!(path["windowProbes"][0].is_number());
        } else {
            assert_eq!(target["place"], "prototype");
            assert_eq!(target["receiver"], "WorkerBase");
            assert_eq!(path["conditions"], json!(["SecureContext"]));
            assert!(path.get("windowProbes").is_none());
        }
    }
    assert_eq!(stats["additionalMixinReceivers"], 1);
}

#[test]
fn members_override_partial_exposure_and_names_expand_to_distinct_interfaces() {
    let (rows, stats) = run(json!({"idlparsed":{
        "idlNames":{"Everywhere":{"type":"interface","name":"Everywhere","extAttrs":[
            {"name":"Exposed","rhs":{"type":"*"}},attr("LegacyWindowAlias","Alias")],
            "members":[{"type":"iterable"}]}},
        "idlExtendedNames":{
            "Everywhere":[{"type":"interface","name":"Everywhere","partial":true,
                "extAttrs":[exposed("Worker")],"members":[
                    {"type":"operation","name":"worker"},
                    {"type":"operation","name":"specific","extAttrs":[exposed("DedicatedWorker"),{"name":"CrossOriginIsolated"}]}
                ]}],
            "WorkerBase":[{"type":"interface","name":"WorkerBase","partial":true,
                "extAttrs":[exposed("DedicatedWorker")]}]
        }
    }}));
    let with = |name: &str| {
        rows.iter()
            .filter(|r| {
                r["targets"]
                    .as_array()
                    .is_some_and(|targets| targets.iter().any(|t| t["name"] == name))
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(with("@@iterator").len(), 3);
    assert_eq!(with("worker").len(), 2);
    assert_eq!(with("specific").len(), 1);
    assert_eq!(with("specific")[0]["global"], "Dedicated");
    assert_eq!(
        with("specific")[0]["conditions"],
        json!(["CrossOriginIsolated"])
    );
    assert_eq!(with("Alias").len(), 1);
    assert_eq!(with("Alias")[0]["global"], "Window");
    assert_eq!(stats["constraints"], json!([]));
    assert_eq!(stats["unlinkedMembers"]["outside-window"], 2);
}

#[test]
fn unprobeable_members_and_empty_exposures_remain_explicit() {
    let (rows, stats) = run(json!({"idlparsed":{
        "idlNames":{
            "Hidden":{"type":"interface","name":"Hidden","extAttrs":[exposed("Window"),{"name":"LegacyNoInterfaceObject"}],
                "members":[{"type":"operation","name":"call"}]},
            "Handler":{"type":"callback interface","name":"Handler","members":[{"type":"operation","name":"apply"}]},
            "Constants":{"type":"callback interface","name":"Constants","extAttrs":[exposed("Window")],
                "members":[{"type":"const","name":"OK"},{"type":"operation","name":"apply"}]},
            "Orphan":{"type":"interface mixin","name":"Orphan","members":[{"type":"attribute","name":"x"}]},
            "Unknown":{"type":"interface","name":"Unknown","extAttrs":[exposed("UnknownRealm")]},
            "OnlyWorker":{"type":"interface mixin","name":"OnlyWorker","extAttrs":[exposed("Worker")],
                "members":[{"type":"operation","name":"worker"}]}
        },
        "idlExtendedNames":{"Window":[{"type":"includes","target":"Window","includes":"OnlyWorker"}]}
    }}));
    for reason in [
        "legacy-no-interface-object",
        "callback-without-constants",
        "callback-operation",
        "unattached-mixin",
        "unknown-global",
        "empty-exposure",
    ] {
        assert!(rows.iter().any(|r| r["reason"] == reason), "{reason}");
    }
    assert_eq!(stats["unknownGlobalNames"], json!(["UnknownRealm"]));
    assert_eq!(stats["unlinkedMembers"]["callback-operation"], 2);
    assert!(
        rows.iter().any(
            |r| r["targets"][0] == json!({"receiver":"Constants","place":"static","name":"OK"})
        )
    );
}

#[test]
fn missing_links_and_invalid_inputs_cannot_disappear() {
    let (inventory, mut probes) = collect(
        json!({"idlparsed":{"idlNames":{},"idlExtendedNames":{}}}),
        false,
    );
    probes[0].sources.insert("extra".to_owned());
    let (_, summary) = index(&inventory, &probes).expect("unmatched link");
    assert_eq!(summary["unmatchedWindowLinks"], json!([[0, "extra"]]));
    let (_, summary) = index(&inventory, &[]).expect("absent probes");
    assert!(
        !summary["missingWindowTargets"]
            .as_array()
            .expect("targets")
            .is_empty()
    );
    let malformed = json!({"name":"Global","rhs":{"type":"identifier-list","value":[{"value":"W"},{"value":"W"}]}});
    assert!(super::exposure(&json!({"extAttrs":[malformed]}), "Global").is_err());
}

#[test]
fn namespace_and_constructor_targets_keep_ordinal_links_and_parent_conflicts() {
    let (rows, stats) = run(json!({"idlparsed":{
        "idlNames":{
            "Utils":{"type":"namespace","name":"Utils","extAttrs":[exposed("Window")]},
            "Box":{"type":"interface","name":"Box","extAttrs":[exposed("Window"),attr("LegacyNamespace","Utils")]},
            "Child":{"type":"interface","name":"Child","inheritance":"WorkerBase","extAttrs":[exposed("DedicatedWorker")]},
            "Named":{"type":"interface","name":"Named","extAttrs":[{"name":"Exposed","rhs":{"type":"*"}},attr("LegacyFactoryFunction","Make")]}
        },
        "idlExtendedNames":{
            "Box":[{"type":"interface","partial":true,"name":"Box",
                "members":[{"type":"constructor"},{"type":"constructor"}]}],
            "Utils":[{"type":"namespace","partial":true,"name":"Utils","extAttrs":[exposed("Worker")]}]
        }
    }}));
    let constructors: Vec<_> = rows
        .iter()
        .filter(|r| r["targets"][0] == json!({"name":"Box","receiver":"Utils","place":"static"}))
        .collect();
    assert_eq!(constructors.len(), 3);
    assert!(
        constructors
            .iter()
            .all(|r| r["windowProbes"] == constructors[0]["windowProbes"])
    );
    assert_eq!(
        rows.iter()
            .filter(|r| r["targets"][1]["name"] == "Make")
            .count(),
        3
    );
    assert_eq!(
        stats["constraints"],
        json!([
            [
                "feature#/idlparsed/idlExtendedNames/Utils/0",
                "wider-partial-exposure"
            ],
            ["feature#/idlparsed/idlNames/Child", "secure-parent"]
        ])
    );
}
