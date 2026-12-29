//! Map the SwiftUI fixture on macOS with Xcode and compare every declaration and relation.
//! Rules: docs/en/roadmap.md#swiftui-screen-discovery.
use super::{Case, Path, Result, Value, array, env, json, overview, path, read, sorted, string};
use std::collections::BTreeMap;

/// Declarations as `name#type file line state`, all below the fixture's one target.
const SCREENS: [&str; 14] = [
    "Flows.swift#DoneView 43 dynamic: finished",
    "Flows.swift#IntroView 39 dynamic: !(finished)",
    "HomeView.swift#HomeView 5 static",
    "LegacyViewController.swift#LegacyViewController 5 static",
    "RootView.swift#RootView 3 static",
    "Screens.swift#ComposeView 16 static",
    "Screens.swift#DetailView 3 static",
    "Screens.swift#HelpView 46 static",
    "Screens.swift#HostedView 40 static",
    "Screens.swift#ItemView 11 static",
    "Screens.swift#LoginView 24 dynamic: !(signedIn)",
    "Screens.swift#ProfileView 7 static",
    "Screens.swift#SettingsView 28 static",
    "Screens.swift#WelcomeView 20 dynamic: signedIn",
];
const EDGES: [&str; 10] = [
    "HomeView->ComposeView present HomeView.swift:31 unconditional",
    "HomeView->DetailView link HomeView.swift:13 unconditional",
    "HomeView->HelpView present HomeView.swift:44 unconditional",
    "HomeView->ItemView navigate HomeView.swift:28 unconditional",
    "HomeView->LoginView present HomeView.swift:37 !(signedIn)",
    "HomeView->ProfileView link HomeView.swift:16 unconditional",
    "HomeView->WelcomeView present HomeView.swift:37 signedIn",
    "LegacyViewController->HostedView present LegacyViewController.swift:7 unconditional",
    "RootView->HomeView link RootView.swift:6 unconditional",
    "RootView->SettingsView link RootView.swift:9 unconditional",
];
const TARGET: &str = "Sources/SwiftUIMapFixture/";

/// A source path relative to the fixture's target.
fn file(value: &Value) -> Result<&str> {
    string(value)
        .strip_prefix(TARGET)
        .ok_or_else(|| format!("unexpected source {value}").into())
}

pub(super) fn check(c: &Case) -> Result<Value> {
    let fixture = env::current_dir()?.join("fixtures/swiftui-map");
    let run = c.run(&["map", path(&fixture)])?;
    let graph = read(Path::new(string(&run["output"])).join("graph.json"))?;
    verify(&run, &graph)
}

fn verify(run: &Value, graph: &Value) -> Result<Value> {
    assert_eq!(
        run["coverage"],
        json!({"planned":0,"captured":0,"verified":0,"capturedRenderable":0,
            "attempted":0,"renderable":0,"unrenderable":0})
    );
    let mut screens = Vec::new();
    let mut names = BTreeMap::new();
    for node in array(&graph["nodes"]) {
        let source = &node["nativeSource"];
        let name = string(&node["label"])
            .strip_prefix("SwiftUIMapFixture/")
            .ok_or_else(|| format!("unexpected label {node}"))?;
        assert!(
            name.starts_with(&format!("{}#", file(&source["source"])?)),
            "{node}"
        );
        let state = if source["dynamic"] == true {
            format!("dynamic: {}", string(&source["condition"]))
        } else {
            "static".into()
        };
        screens.push(format!("{name} {} {state}", source["line"]));
        names.insert(string(&node["id"]), string(&source["name"]));
    }
    screens.sort();
    assert_eq!(screens, SCREENS);
    let discovery = &run["screenDiscovery"];
    assert_eq!(
        discovery["limitations"],
        json!([
            format!("{TARGET}HomeView.swift:23: destination is type-erased with AnyView."),
            format!(
                "{TARGET}HomeView.swift:51: destination is returned by `FactoryView.make`, whose result type the index does not record."
            ),
        ])
    );
    assert_eq!(discovery["kind"], "native-source");

    let name = |id: &Value| {
        id.as_str()
            .and_then(|id| names.get(id))
            .copied()
            .ok_or_else(|| format!("unknown screen {id}"))
    };
    let mut edges = Vec::new();
    for edge in array(&graph["edges"]) {
        assert_eq!(edge["kind"], "linksTo");
        assert_eq!(edge["provenance"], "extracted");
        let evidence = &edge["evidence"][0];
        edges.push(format!(
            "{}->{} {} {}:{} {}",
            name(&edge["source"])?,
            name(&edge["target"])?,
            string(&edge["navigationKind"]),
            file(&evidence["source"])?,
            evidence["line"],
            evidence["condition"].as_str().unwrap_or("unconditional"),
        ));
    }
    edges.sort();
    assert_eq!(edges, EDGES);
    assert_eq!(discovery["resolvedRelations"], edges.len());
    let unresolved = array(&discovery["unresolvedRelations"])
        .iter()
        .map(|item| {
            Ok(format!(
                "{}:{}:{}:{}",
                name(&item["from"])?,
                file(&item["source"])?,
                item["line"],
                string(&item["reason"])
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    let unresolved = sorted(unresolved);
    assert_eq!(
        unresolved,
        [
            "HomeView:HomeView.swift:23:type-erased-destination",
            "HomeView:HomeView.swift:51:opaque-destination",
        ]
    );
    let decoded = overview::decode(graph)?;
    assert_eq!(array(&decoded["screens"]).len(), screens.len());
    assert_eq!(array(&decoded["links"]).len(), edges.len());
    Ok(json!({
        "status": "ok",
        "declarations": screens.len(),
        "sourceProvenEdges": edges.len(),
        "unresolvedRelations": unresolved.len(),
        "limitations": 2,
        "captures": 0,
    }))
}
