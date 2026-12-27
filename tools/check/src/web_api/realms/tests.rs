use super::super::idl::Bindings;
use super::{Inventory, Rows, Set, Value, index, json};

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
        "Shared":{"type":"interface","name":"Shared","extAttrs":[
            {"name":"Global","rhs":{"type":"identifier-list","value":[{"value":"Worker"},{"value":"SharedWorker"}]}},
            exposed("SharedWorker")]},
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

fn run(data: Value) -> (Rows, Value) {
    let (inventory, probes) = collect(data.clone(), false);
    let result = index(&inventory, &probes).expect("realms");
    let (reversed, probes) = collect(data, true);
    assert_eq!(result, index(&reversed, &probes).expect("reverse order"));
    assert_eq!(result.1["unmatchedWindowLinks"], json!([]));
    assert_eq!(result.1["missingWindowTargets"], json!([]));
    let (rows, summary) = &result;
    assert_eq!(summary["globalChecks"], rows.globals.len());
    let mut seen = Set::new();
    let mut receivers = Set::new();
    let mut links = 0;
    for check in &rows.globals {
        let fields = ["global", "receiver", "place", "name"];
        assert!(seen.insert(fields.map(|key| check[key].as_str().expect("location"))));
        let target =
            json!({"receiver":check["receiver"], "place":check["place"], "name":check["name"]});
        let index = probes
            .iter()
            .position(|probe| json!(probe.target) == target);
        assert_eq!(check["windowProbe"], json!(index));
        let paths = check["paths"].as_array().expect("source paths");
        assert!(!paths.is_empty());
        if check["place"] == "instance" {
            for child in check["derivedReceivers"].as_array().expect("receivers") {
                assert!(receivers.insert(fields.map(|key| child[key].as_str().expect("location"))));
                assert_eq!(child["global"], check["global"]);
                assert_eq!(child["place"], check["place"]);
                assert_eq!(child["name"], check["name"]);
                assert_eq!(child["originReceiver"], check["receiver"]);
                assert_eq!(child["originWindowProbe"], check["windowProbe"]);
                assert!(child.get("windowProbe").is_none());
                assert_eq!(child["requiresInstance"], true);
                let chain = child["inheritance"].as_array().expect("chain");
                assert_eq!(chain.first(), child.get("receiverId"));
                assert_eq!(chain.last(), child.get("originId"));
                assert_eq!(
                    child["paths"].as_array().expect("sources").len(),
                    paths.len()
                );
            }
        }
        for link in paths {
            let ordinal = link["realmRow"].as_u64().expect("realm row") as usize;
            let path = &rows.paths[ordinal];
            assert_eq!(check["global"], path["global"]);
            assert!(
                path["targets"]
                    .as_array()
                    .expect("targets")
                    .contains(&target)
            );
            for key in [
                "host",
                "source",
                "conditions",
                "exposed",
                "declaration",
                "includes",
                "original",
                "namespace",
                "constraints",
            ] {
                assert_eq!(link.get(key), path.get(key), "{key}");
            }
            links += 1;
        }
    }
    assert_eq!(summary["derivedReceiverChecks"], receivers.len());
    assert_eq!(
        links,
        rows.iter()
            .filter_map(|r| r["targets"].as_array())
            .map(Vec::len)
            .sum::<usize>()
    );
    result
}

fn check<'a>(rows: &'a Rows, global: &str, receiver: &str, place: &str, name: &str) -> &'a Value {
    rows.globals
        .iter()
        .find(|r| {
            r["global"] == global
                && r["receiver"] == receiver
                && r["place"] == place
                && r["name"] == name
        })
        .expect("global check")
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
    let link = &check(&rows, "Dedicated", "WorkerBase", "prototype", "fetch")["paths"][0];
    assert_eq!(
        link["includes"],
        "feature#/idlparsed/idlExtendedNames/WorkerBase/0"
    );
    assert_eq!(link["original"], "feature#/idlparsed/idlNames/SharedOps");
    assert_eq!(
        link["declaration"],
        "feature#/idlparsed/idlExtendedNames/SharedOps/0"
    );
    assert_eq!(link["host"], "roots#/idlparsed/idlNames/WorkerBase");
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
    assert_eq!(
        stats["constraints"],
        json!([[
            "feature#/idlparsed/idlExtendedNames/Everywhere/0/members/1",
            "partial-member-exposure"
        ]])
    );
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
    let gaps = &stats["byGlobal"]["Window"]["unresolved"];
    assert_eq!(gaps["legacy-no-interface-object"], 2);
    assert_eq!(gaps["callback-operation"], 1);
    assert!(
        !rows
            .globals
            .iter()
            .any(|r| r["receiver"] == "Hidden" || r["name"] == "Hidden")
    );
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
    for attrs in [
        json!([exposed("Worker"), exposed("Window")]),
        json!([exposed("*")]),
    ] {
        assert!(super::exposure(&json!({"extAttrs":attrs}), "Exposed").is_err());
    }
}

#[test]
fn explicit_window_ordinals_and_source_ownership_are_checked() {
    let (mut inventory, mut probes) = collect(
        json!({"idlparsed":{
            "idlNames":{"Box":{"type":"interface","name":"Box","extAttrs":[{"name":"Exposed","rhs":{"type":"*"}}],
                "members":[{"type":"attribute","name":"width"}]}},
            "idlExtendedNames":{}
        }}),
        false,
    );
    probes.reverse();
    let (rows, stats) = index(&inventory, &probes).expect("reordered probes");
    assert_eq!(stats["unmatchedWindowLinks"], json!([]));
    let width = probes
        .iter()
        .position(|p| p.target.name == "width")
        .expect("probe");
    for global in ["Window", "Shared", "Dedicated"] {
        assert_eq!(
            check(&rows, global, "Box", "prototype", "width")["windowProbe"],
            width
        );
    }
    let source = "feature#/idlparsed/idlNames/Box/members/0";
    inventory.rows.get_mut(source).expect("member").details["owner"] = json!("Other");
    assert!(
        index(&inventory, &probes)
            .expect_err("wrong declaration")
            .to_string()
            .contains(source)
    );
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
    let nested = check(&rows, "Window", "Utils", "static", "Box");
    assert_eq!(nested["paths"].as_array().expect("three links").len(), 3);
    assert_eq!(nested["windowProbe"], constructors[0]["windowProbes"][0]);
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

#[test]
fn a_shared_owner_can_add_just_one_member_in_one_global() {
    let (rows, stats) = run(json!({"idlparsed":{
        "idlNames":{"Box":{"type":"interface","name":"Box","extAttrs":[
            {"name":"Exposed","rhs":{"type":"*"}},attr("LegacyWindowAlias","OldBox")],
            "members":[
                {"type":"constructor"},{"type":"constructor","arguments":[{"name":"size"}]},
                {"type":"operation","name":"open","special":"static"},
                {"type":"operation","name":"open"},
                {"type":"attribute","name":"fixed","extAttrs":[{"name":"LegacyUnforgeable"}]}
            ]}},
        "idlExtendedNames":{"Box":[{"type":"interface","name":"Box","partial":true,
            "extAttrs":[exposed("DedicatedWorker"),{"name":"SecureContext"}],"members":[
                {"type":"operation","name":"write"},
                {"type":"operation","name":"write","arguments":[{"name":"value"}]}
            ]}]}
    }}));
    let extra = check(&rows, "Dedicated", "Box", "prototype", "write");
    assert_eq!(extra.get("windowProbe"), Some(&Value::Null));
    let paths = extra["paths"].as_array().expect("overloads");
    assert_eq!(paths.len(), 2);
    assert_ne!(paths[0]["source"], paths[1]["source"]);
    assert_eq!(paths[1]["conditions"], json!(["SecureContext"]));
    assert_eq!(
        check(&rows, "Shared", "", "global", "Box")["paths"]
            .as_array()
            .expect("constructors")
            .len(),
        3
    );
    assert_eq!(
        check(&rows, "Shared", "Box", "instance", "fixed")["requiresInstance"],
        true
    );
    assert_eq!(
        check(&rows, "Dedicated", "Box", "prototype", "open")["requiresInstance"],
        false
    );
    assert!(check(&rows, "Dedicated", "Box", "static", "open")["windowProbe"].is_number());
    assert_eq!(
        rows.globals
            .iter()
            .filter(|r| r["name"] == "OldBox")
            .count(),
        1
    );
    let workers = &stats["byGlobal"];
    assert_eq!(workers["Dedicated"]["checks"], 7);
    assert_eq!(workers["Dedicated"]["sharedWithWindow"], 4);
    assert_eq!(workers["Dedicated"]["additionalToWindow"], 3);
    assert_eq!(workers["Dedicated"]["additionalOnWindowHosts"], 1);
    assert_eq!(workers["Dedicated"]["conditions"]["SecureContext"], 2);
    assert_eq!(workers["Shared"]["additionalOnWindowHosts"], 0);
    assert_eq!(stats["nonWindowChecks"], 13);
    assert_eq!(stats["additionalToWindow"], 5);
    assert_eq!(stats["distinctAdditionalLocations"], 4);
    assert_eq!(stats["constraints"], json!([]));
}

#[test]
fn inherited_access_keeps_the_declaring_receiver_and_the_exposed_descendants() {
    let (rows, stats) = run(json!({"idlparsed":{
        "idlNames":{
            "Base":{"type":"interface","name":"Base","extAttrs":[exposed("Worker")],"members":[
                {"type":"attribute","name":"fixed","extAttrs":[{"name":"LegacyUnforgeable"}]},
                {"type":"operation","special":"static","name":"parse"}]},
            "Middle":{"type":"interface","name":"Middle","inheritance":"Base","extAttrs":[exposed("Worker")]},
            "Service":{"type":"interface","name":"Service","inheritance":"Middle","extAttrs":[
                {"name":"Global","rhs":{"type":"identifier-list","value":[{"value":"Worker"},{"value":"ServiceWorker"}]}},
                exposed("ServiceWorker")]},
            "Actions":{"type":"interface mixin","name":"Actions","members":[{"type":"operation","name":"send"}]}
        },
        "idlExtendedNames":{"Base":[{"type":"includes","target":"Base","includes":"Actions"}]}
    }}));
    let middle = "feature#/idlparsed/idlNames/Middle";
    let service = "feature#/idlparsed/idlNames/Service";
    for (place, name) in [
        ("prototype", "send"),
        ("static", "parse"),
        ("instance", "fixed"),
    ] {
        let inherited = check(&rows, "Service", "Base", place, name);
        assert_eq!(inherited["inheritedBy"], json!([middle, service]));
        assert_eq!(
            check(&rows, "Dedicated", "Base", place, name)["inheritedBy"],
            json!([middle])
        );
        assert!(
            !rows
                .globals
                .iter()
                .any(|r| r["name"] == name && r["receiver"] != "Base")
        );
    }
    assert_eq!(
        check(&rows, "Service", "", "global", "Base")["inheritedBy"],
        json!([])
    );
    assert_eq!(stats["byGlobal"]["Service"]["inheritedOnGlobal"], 2);
    assert_eq!(stats["constraints"], json!([]));
}

#[test]
fn unknown_exposures_survive_intersection_and_unattached_mixins() {
    let (rows, stats) = run(json!({"idlparsed":{
        "idlNames":{
            "Mixin":{"type":"interface mixin","name":"Mixin","extAttrs":[exposed("MissingRealm")],
                "members":[{"type":"operation","name":"load"}]},
            "Detached":{"type":"interface mixin","name":"Detached","members":[
                {"type":"attribute","name":"orphan","extAttrs":[exposed("OtherMissing")]}]}
        },
        "idlExtendedNames":{"Dedicated":[{"type":"includes","target":"Dedicated","includes":"Mixin"}]}
    }}));
    let mixin = "feature#/idlparsed/idlNames/Mixin";
    assert_eq!(
        stats["unknownGlobalNames"],
        json!(["MissingRealm", "OtherMissing"])
    );
    assert_eq!(
        stats["unknownGlobalNameSources"]["MissingRealm"],
        json!([mixin])
    );
    assert_eq!(
        stats["unknownGlobalNameSources"]["OtherMissing"],
        json!(["feature#/idlparsed/idlNames/Detached/members/0"])
    );
    let source = rows.iter().find(|r| r["source"] == mixin).expect("mixin");
    assert_eq!(source["ownExposed"], json!(["MissingRealm"]));
    assert_eq!(source["exposed"], json!([]));
    let member = rows
        .iter()
        .find(|r| r["declaration"] == mixin)
        .expect("member");
    assert_eq!(member["reason"], "empty-exposure");
    assert_eq!(member["constraints"][mixin], json!(["unknown-global"]));
    assert!(member["global"].is_null());
    assert!(!rows.globals.iter().any(|r| r["name"] == "load"));
}

#[test]
fn mixins_intersect_names_before_global_aliases_expand() {
    let (rows, stats) = run(json!({"idlparsed":{
        "idlNames":{"OnlyWorker":{"type":"interface mixin","name":"OnlyWorker",
            "extAttrs":[exposed("Worker")],"members":[{"type":"operation","name":"load"}]}},
        "idlExtendedNames":{
            "Dedicated":[{"type":"includes","target":"Dedicated","includes":"OnlyWorker"}],
            "WorkerBase":[{"type":"includes","target":"WorkerBase","includes":"OnlyWorker"}]
        }
    }}));
    let member = "feature#/idlparsed/idlNames/OnlyWorker/members/0";
    let excluded = rows
        .iter()
        .find(|r| r["source"] == member && r["host"] == "roots#/idlparsed/idlNames/Dedicated")
        .expect("excluded edge");
    assert_eq!(excluded["reason"], "empty-exposure");
    assert_eq!(excluded["exposed"], json!([]));
    assert_eq!(stats["unknownGlobalNames"], json!([]));
    for global in ["Dedicated", "Shared"] {
        assert_eq!(
            check(&rows, global, "WorkerBase", "prototype", "load")["paths"][0]["source"],
            member
        );
    }
    assert!(
        !rows
            .globals
            .iter()
            .any(|r| r["name"] == "load" && r["receiver"] == "Dedicated")
    );
}

#[test]
fn wider_members_and_children_cannot_invent_a_receiver() {
    let (rows, stats) = run(json!({"idlparsed":{
        "idlNames":{
            "Only":{"type":"interface","name":"Only","extAttrs":[exposed("DedicatedWorker")],
                "members":[{"type":"attribute","name":"flag","extAttrs":[exposed("SharedWorker")]}]},
            "Child":{"type":"interface","name":"Child","inheritance":"Only","extAttrs":[exposed("SharedWorker")]}
        },"idlExtendedNames":{}
    }}));
    let flag = "feature#/idlparsed/idlNames/Only/members/0";
    assert_eq!(
        stats["constraints"],
        json!([
            ["feature#/idlparsed/idlNames/Child", "wider-child-exposure"],
            [flag, "wider-member-exposure"]
        ])
    );
    let path = rows
        .iter()
        .find(|r| r["source"] == flag)
        .expect("conflicting member");
    assert_eq!(path["global"], "Shared");
    assert_eq!(path["reason"], "receiver-not-exposed");
    assert_eq!(path["targets"], json!([]));
    assert_eq!(
        stats["byGlobal"]["Shared"]["unresolved"]["receiver-not-exposed"],
        1
    );
    assert!(!rows.globals.iter().any(|r| r["name"] == "flag"));
}

#[test]
fn disjoint_and_inconsistently_gated_overloads_keep_all_signature_paths() {
    let (rows, stats) = run(json!({"idlparsed":{
        "idlNames":{"Box":{"type":"interface","name":"Box","extAttrs":[exposed("Worker")],
            "members":[
                {"type":"operation","name":"read","extAttrs":[exposed("DedicatedWorker")]},
                {"type":"operation","name":"read","extAttrs":[exposed("SharedWorker")]},
                {"type":"operation","name":"read","special":"static"},
                {"type":"operation","name":"write","extAttrs":[{"name":"SecureContext"}]},
                {"type":"operation","name":"write","extAttrs":[{"name":"CrossOriginIsolated"}]},
                {"type":"operation","name":"reset","extAttrs":[exposed("Worker")]},
                {"type":"operation","name":"reset"}
            ]}},"idlExtendedNames":{}
    }}));
    let id = |i| format!("feature#/idlparsed/idlNames/Box/members/{i}");
    let exposure = "inconsistent-overload-exposure";
    let conditions = "inconsistent-overload-conditions";
    assert_eq!(
        stats["constraints"],
        json!([
            [id(0), exposure],
            [id(1), exposure],
            [id(3), conditions],
            [id(4), conditions],
            [id(5), exposure],
            [id(6), exposure]
        ])
    );
    for (global, i) in [("Dedicated", 0), ("Shared", 1)] {
        let read = check(&rows, global, "Box", "prototype", "read");
        assert_eq!(read["paths"][0]["constraints"][id(i)], json!([exposure]));
        let write = check(&rows, global, "Box", "prototype", "write");
        assert_eq!(write["paths"][0]["conditions"], json!(["SecureContext"]));
        assert_eq!(
            write["paths"][1]["conditions"],
            json!(["CrossOriginIsolated"])
        );
    }
}

#[test]
fn cycles_and_missing_parents_do_not_fabricate_inheritance() {
    let (rows, stats) = run(json!({"idlparsed":{
        "idlNames":{
            "A":{"type":"interface","name":"A","inheritance":"B","extAttrs":[exposed("Worker")],
                "members":[{"type":"operation","name":"call"},
                    {"type":"attribute","name":"fixed","extAttrs":[{"name":"LegacyUnforgeable"}]}]},
            "B":{"type":"interface","name":"B","inheritance":"A","extAttrs":[exposed("Worker")]},
            "C":{"type":"interface","name":"C","inheritance":"Missing","extAttrs":[exposed("Worker")]}
        },"idlExtendedNames":{}
    }}));
    assert_eq!(
        stats["constraints"],
        json!([
            ["feature#/idlparsed/idlNames/A", "inheritance-cycle"],
            ["feature#/idlparsed/idlNames/B", "inheritance-cycle"],
            ["feature#/idlparsed/idlNames/C", "unknown-parent"]
        ])
    );
    assert_eq!(
        check(&rows, "Dedicated", "A", "prototype", "call")["inheritedBy"],
        json!([])
    );
    assert_eq!(
        check(&rows, "Dedicated", "A", "instance", "fixed")["derivedReceivers"],
        json!([])
    );
}

#[test]
fn split_overloads_do_not_taint_an_unrelated_mixin_host() {
    let (rows, _) = run(json!({"idlparsed":{
        "idlNames":{
            "Mixin":{"type":"interface mixin","name":"Mixin","members":[{"type":"operation","name":"send"}]},
            "A":{"type":"interface","name":"A","extAttrs":[exposed("Worker")],"members":[
                {"type":"operation","name":"send","extAttrs":[{"name":"SecureContext"}]}]},
            "B":{"type":"interface","name":"B","extAttrs":[exposed("Worker")]}
        },"idlExtendedNames":{
            "A":[{"type":"includes","target":"A","includes":"Mixin"}],
            "B":[{"type":"includes","target":"B","includes":"Mixin"}]
        }
    }}));
    let a = check(&rows, "Dedicated", "A", "prototype", "send");
    for path in a["paths"].as_array().expect("both signatures") {
        let source = path["source"].as_str().expect("IDL pointer");
        assert_eq!(
            path["constraints"][source],
            json!(["inconsistent-overload-conditions", "split-overload"])
        );
    }
    let b = check(&rows, "Dedicated", "B", "prototype", "send");
    assert!(b["paths"][0].get("constraints").is_none());
}

#[test]
fn missing_receivers_do_not_create_global_properties() {
    let (rows, stats) = run(json!({"idlparsed":{
        "idlNames":{
            "Utils":{"type":"namespace","name":"Utils","extAttrs":[exposed("DedicatedWorker")]},
            "Box":{"type":"interface","name":"Box","extAttrs":[exposed("Worker"),attr("LegacyNamespace","Utils")]},
            "Unknown":{"type":"interface","name":"Unknown","extAttrs":[exposed("Worker"),attr("LegacyNamespace","Missing")]},
            "Extension":{"type":"interface","name":"Extension","extAttrs":[exposed("Worker"),{"name":"LegacyNoInterfaceObject"}],
                "members":[{"type":"operation","name":"useExtension"}]},
            "Ops":{"type":"interface mixin","name":"Ops","extAttrs":[{"name":"SecureContext"}],
                "members":[{"type":"operation","name":"fetch"}]}
        },"idlExtendedNames":{"Absent":[{"type":"includes","target":"Absent","includes":"Ops"}]}
    }}));
    let gaps = &stats["byGlobal"]["Shared"]["unresolved"];
    assert_eq!(
        gaps,
        &json!({"legacy-no-interface-object":2, "missing-namespace":1, "receiver-not-exposed":1})
    );
    assert_eq!(
        rows.globals.iter().filter(|r| r["name"] == "Box").count(),
        1
    );
    assert!(check(&rows, "Dedicated", "Utils", "static", "Box")["windowProbe"].is_null());
    let path = rows
        .iter()
        .find(|r| r["source"] == "feature#/idlparsed/idlNames/Ops/members/0")
        .expect("missing host member");
    assert_eq!(path["reason"], "missing-host");
    assert_eq!(path["conditions"], json!(["SecureContext"]));
    assert_eq!(
        path["includes"],
        "feature#/idlparsed/idlExtendedNames/Absent/0"
    );
    assert_eq!(path["declaration"], "feature#/idlparsed/idlNames/Ops");
}

#[test]
fn condition_diagnostics_keep_the_exact_partial_or_member() {
    let (rows, stats) = run(json!({"idlparsed":{
        "idlNames":{"Isolated":{"type":"interface","name":"Isolated",
            "extAttrs":[exposed("Worker"),{"name":"CrossOriginIsolated"}]}},
        "idlExtendedNames":{
            "Isolated":[{"type":"interface","name":"Isolated","partial":true,"members":[
                {"type":"attribute","name":"key","extAttrs":[{"name":"CrossOriginIsolated"}]}]}],
            "WorkerBase":[{"type":"interface","name":"WorkerBase","partial":true,"members":[
                {"type":"operation","name":"run","extAttrs":[{"name":"SecureContext"}]}]}]
        }
    }}));
    assert_eq!(
        stats["constraints"],
        json!([
            [
                "feature#/idlparsed/idlExtendedNames/Isolated/0/members/0",
                "duplicate-member-isolated"
            ],
            [
                "feature#/idlparsed/idlExtendedNames/WorkerBase/0/members/0",
                "duplicate-member-secure"
            ]
        ])
    );
    let key = check(&rows, "Shared", "Isolated", "prototype", "key");
    assert_eq!(
        key["paths"][0]["conditions"],
        json!(["CrossOriginIsolated"])
    );
}

#[test]
fn derived_instances_need_their_own_acquisition_with_every_gate_and_origin() {
    let (rows, stats) = run(json!({"idlparsed":{
        "idlNames":{
            "Base":{"type":"interface","name":"Base","extAttrs":[{"name":"Exposed","rhs":{"type":"*"}}],
                "members":[
                    {"type":"operation","name":"read","extAttrs":[{"name":"LegacyUnforgeable"},{"name":"CrossOriginIsolated"}]},
                    {"type":"operation","name":"read","arguments":[{"name":"size"}],
                     "extAttrs":[{"name":"LegacyUnforgeable"},{"name":"CrossOriginIsolated"}]},
                    {"type":"attribute","name":"ordinary"}]},
            "Middle":{"type":"interface","name":"Middle","inheritance":"Base",
                "extAttrs":[exposed("Worker"),{"name":"SecureContext"}]},
            "Leaf":{"type":"interface","name":"Leaf","inheritance":"Middle",
                "extAttrs":[exposed("DedicatedWorker")]},
            "Page":{"type":"interface","name":"Page","inheritance":"Base","extAttrs":[exposed("Window")]}
        },"idlExtendedNames":{}
    }}));
    let id = |name: &str| format!("feature#/idlparsed/idlNames/{name}");
    let base = check(&rows, "Dedicated", "Base", "instance", "read");
    let receivers = base["derivedReceivers"].as_array().expect("own properties");
    assert_eq!(receivers.len(), 2);
    let leaf = receivers
        .iter()
        .find(|r| r["receiver"] == "Leaf")
        .expect("leaf");
    assert_eq!(leaf["global"], "Dedicated");
    assert_eq!(leaf["place"], "instance");
    assert_eq!(leaf["name"], "read");
    assert_eq!(leaf["receiverId"], id("Leaf"));
    assert_eq!(leaf["originId"], id("Base"));
    assert_eq!(
        leaf["inheritance"],
        json!([id("Leaf"), id("Middle"), id("Base")])
    );
    assert_eq!(
        leaf["conditions"],
        json!(["SecureContext", "CrossOriginIsolated"])
    );
    assert_eq!(leaf["paths"].as_array().expect("overloads").len(), 2);
    for (i, path) in leaf["paths"].as_array().expect("paths").iter().enumerate() {
        assert_eq!(path["source"], format!("{}/members/{i}", id("Base")));
        assert_eq!(path["conditions"], leaf["conditions"]);
        assert_eq!(path["realmRow"], base["paths"][i]["realmRow"]);
    }
    assert!(base["windowProbe"].is_number());
    assert_eq!(leaf["originWindowProbe"], base["windowProbe"]);
    assert!(leaf.get("windowProbe").is_none());
    assert_eq!(stats["derivedReceiverChecks"], 4);
    assert_eq!(stats["nonWindowDerivedReceiverChecks"], 3);
    assert_eq!(
        stats["derivedReceiverConditions"],
        json!({"SecureContext":3, "CrossOriginIsolated":4})
    );
    assert_eq!(stats["byGlobal"]["Dedicated"]["derivedReceiverChecks"], 2);
    assert_eq!(stats["byGlobal"]["Shared"]["derivedReceiverChecks"], 1);
    assert_eq!(stats["byGlobal"]["Window"]["derivedReceiverChecks"], 1);
    assert_eq!(stats["constraints"], json!([[id("Leaf"), "secure-parent"]]));
    assert!(
        rows.globals
            .iter()
            .all(|r| r["name"] != "read" || r["receiver"] == "Base")
    );
    assert!(
        check(&rows, "Dedicated", "Base", "prototype", "ordinary")
            .get("derivedReceivers")
            .is_none()
    );
}

#[test]
fn derived_mixin_paths_respect_namespace_visibility_and_individual_overload_gates() {
    let (rows, stats) = run(json!({"idlparsed":{
        "idlNames":{
            "Ops":{"type":"interface mixin","name":"Ops","members":[
                {"type":"operation","name":"read","extAttrs":[{"name":"LegacyUnforgeable"}]},
                {"type":"operation","name":"read","extAttrs":[{"name":"LegacyUnforgeable"},{"name":"CrossOriginIsolated"}]}
            ]},
            "Base":{"type":"interface","name":"Base","extAttrs":[exposed("Worker")]},
            "Safe":{"type":"namespace","name":"Safe","extAttrs":[exposed("DedicatedWorker"),{"name":"SecureContext"}]},
            "Child":{"type":"interface","name":"Child","inheritance":"Base","extAttrs":[exposed("Worker"),attr("LegacyNamespace","Safe")]},
            "Missing":{"type":"interface","name":"Missing","inheritance":"Base","extAttrs":[exposed("Worker"),attr("LegacyNamespace","Absent")]},
            "Hidden":{"type":"interface","name":"Hidden","inheritance":"Base","extAttrs":[exposed("Worker"),{"name":"LegacyNoInterfaceObject"}]}
        },"idlExtendedNames":{"Base":[{"type":"includes","target":"Base","includes":"Ops"}]}
    }}));
    let dedicated = check(&rows, "Dedicated", "Base", "instance", "read");
    let derived = &dedicated["derivedReceivers"][0];
    assert_eq!(derived["receiver"], "Safe.Child");
    assert_eq!(derived["namespace"], "feature#/idlparsed/idlNames/Safe");
    assert_eq!(derived.get("originWindowProbe"), Some(&Value::Null));
    assert_eq!(derived["originId"], "feature#/idlparsed/idlNames/Base");
    assert_eq!(derived["paths"][0]["conditions"], json!(["SecureContext"]));
    assert_eq!(
        derived["paths"][1]["conditions"],
        json!(["SecureContext", "CrossOriginIsolated"])
    );
    for path in derived["paths"].as_array().expect("both overloads") {
        assert_eq!(
            path["includes"],
            "feature#/idlparsed/idlExtendedNames/Base/0"
        );
        assert_eq!(path["declaration"], "feature#/idlparsed/idlNames/Ops");
        let id = path["source"].as_str().expect("signature");
        assert_eq!(
            path["constraints"][id],
            json!(["inconsistent-overload-conditions"])
        );
    }
    let shared = check(&rows, "Shared", "Base", "instance", "read");
    assert_eq!(
        shared["inheritedBy"].as_array().expect("provenance").len(),
        3
    );
    assert_eq!(shared["derivedReceivers"], json!([]));
    assert_eq!(stats["derivedReceiverChecks"], 1);
    assert_eq!(
        stats["derivedReceiverConditions"],
        json!({"SecureContext":1,"CrossOriginIsolated":1})
    );
    assert_eq!(
        stats["byGlobal"]["Shared"]["unresolved"],
        json!({"legacy-no-interface-object":1,"missing-namespace":1,"receiver-not-exposed":1})
    );
}

#[test]
fn missing_mixin_original_keeps_all_known_host_paths_and_overload_conflicts() {
    let (rows, stats) = run(json!({"idlparsed":{
        "idlNames":{
            "Plain":{"type":"interface","name":"Plain","extAttrs":[exposed("Worker")]},
            "Safe":{"type":"interface","name":"Safe","extAttrs":[exposed("Worker"),{"name":"SecureContext"}]}
        },"idlExtendedNames":{
            "Ops":[{"type":"interface mixin","name":"Ops","partial":true,"members":[
                {"type":"operation","name":"read"},
                {"type":"operation","name":"read","extAttrs":[{"name":"CrossOriginIsolated"}]}]}],
            "Plain":[{"type":"includes","target":"Plain","includes":"Ops"}],
            "Safe":[{"type":"includes","target":"Safe","includes":"Ops"}]
        }
    }}));
    let decl = "feature#/idlparsed/idlExtendedNames/Ops/0";
    let members: Vec<_> = rows.iter().filter(|r| r["declaration"] == decl).collect();
    assert_eq!(members.len(), 4);
    for host in ["Plain", "Safe"] {
        for i in 0..2 {
            let id = format!("{decl}/members/{i}");
            let row = members
                .iter()
                .find(|r| {
                    r["source"] == id && r["host"] == format!("feature#/idlparsed/idlNames/{host}")
                })
                .expect("host");
            assert_eq!(
                row["includes"],
                format!("feature#/idlparsed/idlExtendedNames/{host}/0")
            );
            assert_eq!(row["reason"], "missing-original");
            assert!(row["global"].is_null() && row.get("original").is_none());
            let edge = row["includes"].as_str().expect("includes edge");
            assert_eq!(row["constraints"][edge], json!(["unresolved-includes"]));
            let gates = row["conditions"].as_array().expect("gates");
            assert_eq!(gates.contains(&json!("SecureContext")), host == "Safe");
            assert_eq!(gates.contains(&json!("CrossOriginIsolated")), i == 1);
            assert_eq!(
                row["constraints"][&id],
                json!(["inconsistent-overload-conditions"])
            );
        }
    }
    assert_eq!(stats["unlinkedMembers"]["missing-original"], 2);
    assert!(!rows.globals.iter().any(|r| r["name"] == "read"));
}

#[test]
fn mixin_own_exposure_containment_uses_names_for_members_and_partials() {
    let (rows, stats) = run(json!({"idlparsed":{
        "idlNames":{"Ops":{"type":"interface mixin","name":"Ops","extAttrs":[exposed("Worker")],
            "members":[{"type":"attribute","name":"value","extAttrs":[exposed("DedicatedWorker")]}]}},
        "idlExtendedNames":{
            "Ops":[{"type":"interface mixin","name":"Ops","partial":true,"extAttrs":[exposed("DedicatedWorker")],
                "members":[{"type":"operation","name":"load"}]}],
            "Dedicated":[{"type":"includes","target":"Dedicated","includes":"Ops"}]
        }
    }}));
    let part = "feature#/idlparsed/idlExtendedNames/Ops/0";
    let member = "feature#/idlparsed/idlNames/Ops/members/0";
    assert_eq!(
        stats["constraints"],
        json!([
            [part, "wider-partial-exposure"],
            [member, "wider-member-exposure"]
        ])
    );
    let load = check(&rows, "Dedicated", "Dedicated", "global", "load");
    assert_eq!(
        load["paths"][0]["constraints"][part],
        json!(["wider-partial-exposure"])
    );
}

#[test]
fn wildcard_mixin_allows_narrow_names_but_finite_parents_reject_wildcards() {
    let wildcard = json!({"name":"Exposed","rhs":{"type":"*"}});
    let (rows, stats) = run(json!({"idlparsed":{
        "idlNames":{
            "Open":{"type":"interface mixin","name":"Open","extAttrs":[wildcard],
                "members":[{"type":"attribute","name":"narrow","extAttrs":[exposed("DedicatedWorker")]}]},
            "Limited":{"type":"interface mixin","name":"Limited","extAttrs":[exposed("Worker")],
                "members":[{"type":"attribute","name":"wide","extAttrs":[wildcard]}]}
        },"idlExtendedNames":{"Dedicated":[
            {"type":"includes","target":"Dedicated","includes":"Open"},
            {"type":"includes","target":"Dedicated","includes":"Limited"}
        ]}
    }}));
    let wide = "feature#/idlparsed/idlNames/Limited/members/0";
    assert_eq!(
        stats["constraints"],
        json!([[wide, "wider-member-exposure"]])
    );
    for name in ["narrow", "wide"] {
        let link = &check(&rows, "Dedicated", "Dedicated", "global", name)["paths"][0];
        assert_eq!(link["exposed"], json!(["DedicatedWorker"]));
        assert_eq!(link.get("constraints").is_some(), name == "wide");
    }
}

#[test]
fn global_constants_keep_global_static_and_prototype_locations() {
    let (rows, _) = run(json!({"idlparsed":{"idlNames":{}, "idlExtendedNames":{
        "Dedicated":[{"type":"interface","name":"Dedicated","partial":true,
            "members":[{"type":"const","name":"READY"}]}]
    }}}));
    for place in ["global", "static", "prototype"] {
        let r = check(&rows, "Dedicated", "Dedicated", place, "READY");
        assert_eq!(
            r["paths"][0]["source"],
            "feature#/idlparsed/idlExtendedNames/Dedicated/0/members/0"
        );
    }
}

#[test]
fn a_new_window_constant_location_cannot_borrow_an_existing_ordinal() {
    let (inventory, probes) = collect(
        json!({"idlparsed":{"idlNames":{}, "idlExtendedNames":{
            "Window":[{"type":"interface","name":"Window","partial":true,
                "members":[{"type":"const","name":"READY"}]}]
        }}}),
        false,
    );
    let (rows, stats) = index(&inventory, &probes).expect("all constant locations");
    let source = "feature#/idlparsed/idlExtendedNames/Window/0/members/0";
    assert_eq!(stats["unmatchedWindowLinks"], json!([]));
    assert_eq!(
        stats["missingWindowTargets"],
        json!([[source,
        {"receiver":"Window","place":"prototype","name":"READY"}]])
    );
    for place in ["global", "static"] {
        let check = check(&rows, "Window", "Window", place, "READY");
        let index = check["windowProbe"].as_u64().expect("existing ordinal") as usize;
        assert_eq!(json!(probes[index].target.place), place);
        assert!(probes[index].sources.contains(source));
    }
    let prototype = check(&rows, "Window", "Window", "prototype", "READY");
    assert_eq!(prototype.get("windowProbe"), Some(&Value::Null));
}

#[test]
fn nested_receivers_require_the_declared_namespace_gates() {
    let (rows, stats) = run(json!({"idlparsed":{"idlNames":{
        "Safe":{"type":"namespace","name":"Safe","extAttrs":[exposed("Worker"),{"name":"SecureContext"}]},
        "Box":{"type":"interface","name":"Box","extAttrs":[exposed("Worker"),attr("LegacyNamespace","Safe")],
            "members":[{"type":"constructor"},{"type":"operation","name":"run","extAttrs":[{"name":"CrossOriginIsolated"}]}]}
    },"idlExtendedNames":{}}}));
    let object = check(&rows, "Shared", "Safe", "static", "Box");
    for path in object["paths"].as_array().expect("owner and constructor") {
        assert_eq!(path["conditions"], json!(["SecureContext"]));
        assert_eq!(path["namespace"], "feature#/idlparsed/idlNames/Safe");
    }
    let method = check(&rows, "Shared", "Safe.Box", "prototype", "run");
    assert_eq!(
        method["paths"][0]["conditions"],
        json!(["SecureContext", "CrossOriginIsolated"])
    );
    assert_eq!(
        stats["byGlobal"]["Shared"]["conditions"]["SecureContext"],
        4
    );
}
