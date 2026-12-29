use super::{Inventory, Value, index, json, reconcile};

fn specs() -> Inventory {
    let mut inventory = Inventory::default();
    let specs = json!([
        {"shortname":"parent","tests":{"repository":"wpt","testPaths":["html","html/a"],"excludePaths":["html/a/private","html/a/private"]}},
        {"shortname":"child","tests":{"repository":"wpt","testPaths":["html/a/private","html/missing","helpers"]}},
        {"shortname":"other","tests":{"repository":"other","testPaths":["html"]}},
        {"shortname":"uncatalogued"}
    ]);
    let input = json!({"stats":{"errors":0, "crawled":4},"results":specs});
    inventory
        .read("index.json", &input)
        .expect("test specifications");
    inventory
}

fn source() -> Value {
    let id = "a".repeat(40);
    json!({"url_base":"/","version":9,"items":{
        "testharness":{
            "html":{
                "a":{
                    "query.any.js":[id,["html/a/query.any.html?one",{}],["html/a/query.any.worker.html?two",{}]],
                    "private":{"check.html":[id,[null,{}]]},
                    "private-more":{"included.html":[id,[null,{}]]}
                }
            },
            "html-other":{"no-match.html":[id,[null,{}]]},
            "HTML":{"different-case.html":[id,[null,{}]]}
        },
        "reftest":{"html":{"layout.html":[id,[null,[["/html/ref.html","=="],["/html/alt.html","!="]],{}]]}},
        "support":{"helpers":{"helper.js":[id,[]]}}
    }})
}

fn pin() -> Value {
    json!({"manifest":9, "repository":"wpt"})
}

#[test]
fn item_variants_and_scoped_exclusions_keep_both_directions() {
    let (files, report) = reconcile(&specs(), &source(), &pin()).expect("reconciled manifest");
    assert_eq!(
        report["totals"],
        json!({"files":7,"items":7,"linkedFiles":4,"linkedItems":5})
    );
    assert_eq!(report["unlinkedItems"], 2);
    assert_eq!(report["associations"], 5);
    assert_eq!(report["exclusionReferences"], 2);
    assert_eq!(report["distinctExclusions"], 1);
    assert_eq!(report["webrefSpecs"], 2);
    assert_eq!(report["missingPaths"], json!(["html/missing"]));
    assert_eq!(report["supportOnlyPaths"], json!(["helpers"]));
    assert_eq!(
        report["otherRepositories"]["other"],
        json!(["index.json#/results/2"])
    );
    assert_eq!(
        report["specsWithoutPaths"],
        json!(["index.json#/results/3"])
    );
    assert_eq!(report["executed"], 0);
    assert_eq!(report["qualification"], "blocked");
    assert!(report["supportDenominator"].is_null());
    let file = |suffix: &str| {
        files
            .iter()
            .find(|f| f.source.ends_with(suffix))
            .expect("file")
    };
    let private = file("private/check.html");
    assert!(private.specs.contains("index.json#/results/1"));
    assert!(private.excluded_by.contains("index.json#/results/0"));
    assert_eq!(private.specs.len(), 1);
    assert_eq!(private.urls, ["/html/a/private/check.html"]);
    assert!(file("no-match.html").specs.is_empty());
    assert!(file("different-case.html").specs.is_empty());
    assert!(
        file("included.html")
            .specs
            .contains("index.json#/results/0")
    );
    assert_eq!(
        file("query.any.js").urls,
        [
            "/html/a/query.any.html?one",
            "/html/a/query.any.worker.html?two"
        ]
    );
    assert!(file("helper.js").urls.is_empty());
    assert_eq!(file("layout.html").urls.len(), 1);
}

#[test]
fn manifest_identity_shape_and_url_variants_are_bound_to_the_report() {
    let inventory = specs();
    assert!(index(&inventory, b"{}").is_err());
    let manifest = source();
    let (_, original) = reconcile(&inventory, &manifest, &pin()).expect("original");
    let mut changed = manifest.clone();
    changed["items"]["testharness"]["html"]["a"]["query.any.js"][1][0] =
        json!("html/a/query.any.html?other");
    let (_, modified) = reconcile(&inventory, &changed, &pin()).expect("changed");
    assert_ne!(
        original["associationsSha256"],
        modified["associationsSha256"]
    );
    for (pointer, value) in [
        ("/version", json!(8)),
        ("/url_base", json!("/other/")),
        ("/items", json!({"unknown":{}})),
        ("/items", json!({"testharness":{"..":{}}})),
        ("/items/support/helpers/helper.js/1", json!([null, {}])),
        ("/items/reftest/html/layout.html/1", json!([null, {}])),
        ("/items/testharness/html/a/query.any.js/0", json!("abc")),
        ("/items/testharness/html/a/query.any.js/1/0", json!(false)),
    ] {
        let mut invalid = manifest.clone();
        *invalid.pointer_mut(pointer).expect("existing field") = value;
        assert!(
            reconcile(&inventory, &invalid, &pin()).is_err(),
            "{pointer}"
        );
    }
}
