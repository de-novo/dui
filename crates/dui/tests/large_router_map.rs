use dui_core::source_model as m;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/large-router")
}

fn screen_of(edge: &m::Edge) -> Option<&str> {
    match &edge.to {
        m::EdgeTarget::Screen { screen } => Some(screen),
        m::EdgeTarget::Route { .. } | m::EdgeTarget::Opaque { .. } => None,
    }
}

/// Every link on the static cards has a node: from its edge, or for the items of a list from an
/// address that a screen has.
fn links_lead_to_their_nodes(archive: &Path, source: &m::SourceModel) {
    let to = |line: &str| {
        let edge = source.edges.iter().find(|edge| {
            let at = &edge.location;
            let text = fs::read(fixture_dir().join(&at.file)).expect("source");
            String::from_utf8_lossy(&text[at.start as usize..at.end as usize]).contains(line)
        });
        screen_of(edge.expect(line)).map(str::to_owned)
    };
    for (address, screen) in [
        (
            "/workspace/orders/ord-1001",
            "route-template:/workspace/orders/:orderId",
        ),
        (
            "/workspace/catalog/item-101",
            "route-template:/workspace/catalog/:itemId",
        ),
        ("/workspace/orders/open", "route:/workspace/orders/open"),
    ] {
        assert_eq!(to(address).as_deref(), Some(screen), "{address}");
    }
    let unresolved: Vec<_> = (source.edges.iter())
        .filter(|edge| screen_of(edge).is_none())
        .collect();
    assert_eq!(
        unresolved.len(),
        1,
        "only the computed address: {unresolved:?}"
    );

    let bytes = fs::read(archive.join("expanded-model.json")).expect("expanded-model.json");
    let model: m::SourceModel = serde_json::from_slice(&bytes).expect("expanded model");
    let mut links = 0;
    let mut lost = Vec::new();
    for screen in &model.screens {
        let component = model.component(&screen.component).expect("component");
        let mut nodes = vec![&component.root];
        while let Some(node) = nodes.pop() {
            nodes.extend(node.children());
            let m::Node::Element(element) = node else {
                continue;
            };
            let address = element.props.get("to").or(element.props.get("href"));
            let Some(m::Expr::Literal { value }) = address else {
                continue;
            };
            links += 1;
            let by_edge = (model.edges.iter())
                .any(|edge| edge.from == element.id && screen_of(edge).is_some());
            let by_address =
                (model.screens.iter()).any(|screen| screen.route.as_deref() == value.as_str());
            if !by_edge && !by_address {
                lost.push(value.clone());
            }
        }
    }
    assert_eq!((links, lost), (460, Vec::new()));
}

#[test]
fn large_router_fixture_maps_without_browser_and_degrades_mutated_locals() {
    let temp = tempfile::tempdir().expect("temp home");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .args(["map", fixture_dir().to_str().expect("utf8 path")])
        .env("HOME", temp.path())
        .env("DUI_CHROMIUM", temp.path().join("no-browser"))
        .output()
        .expect("run dui map");
    assert!(
        output.status.success(),
        "dui map failed: status={:?}\nstderr={}\nstdout={}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout),
    );

    let report: Value = serde_json::from_slice(&output.stdout).expect("map report json");
    assert!(
        report["browser"].is_null(),
        "default dui map must not launch a browser: {report}"
    );
    // CI installs this fixture. A labelled static fallback is valid without
    // Vite, but must not conceal a failed scanner launch in a real CLI build.
    let installed = fixture_dir()
        .join("node_modules/vite/package.json")
        .is_file();
    if installed {
        let discovery = &report["screenDiscovery"]["routeExecution"];
        assert_eq!(discovery["executed"], true, "{discovery}");
        assert_eq!(discovery["screens"], 36, "{discovery}");
        assert_eq!(discovery["redirects"], 4, "{discovery}");
        assert_eq!(discovery["unresolved"], 0, "{discovery}");
    }
    let artifact_dir = PathBuf::from(report["output"].as_str().expect("output directory"));
    let model_bytes = fs::read(artifact_dir.join("source-model.json")).expect("source-model.json");
    let model: m::SourceModel = serde_json::from_slice(&model_bytes).expect("parse source model");
    m::validate(&model).expect("extracted source model validates");
    if installed {
        links_lead_to_their_nodes(&artifact_dir, &model);
        let catalog = model
            .screens
            .iter()
            .find(|screen| screen.id == "route:/workspace/catalog")
            .expect("registered catalog");
        assert_eq!(
            catalog.component,
            "src/pages/CatalogPages.tsx#CatalogIndexPage"
        );
        assert_eq!(catalog.location.file, "src/pages/CatalogPages.tsx");
        let graph = fs::read(artifact_dir.join("graph.json")).expect("graph");
        let graph: Value = serde_json::from_slice(&graph).expect("graph json");
        let nodes = graph["nodes"].as_array().expect("nodes");
        let templates = nodes
            .iter()
            .filter(|node| node["routeTemplate"].is_string());
        let labels: Vec<_> = templates.map(|node| &node["label"]).collect();
        assert_eq!(
            labels,
            ["/workspace/catalog/:itemId", "/workspace/orders/:orderId"]
        );
    }

    assert!(
        !model.screens.is_empty(),
        "expected at least one screen from large-router fixture"
    );
    let parse_errors: Vec<_> = model
        .diagnostics
        .iter()
        .filter(|d| d.code == "parse-error")
        .collect();
    assert!(
        parse_errors.is_empty(),
        "expected zero parse-error diagnostics: {parse_errors:?}"
    );
    let unresolved_imports: Vec<_> = model
        .diagnostics
        .iter()
        .filter(|d| d.code == "unresolved-import")
        .collect();
    assert!(
        unresolved_imports.is_empty(),
        "expected zero unresolved-import diagnostics: {unresolved_imports:?}"
    );
    assert!(
        model.files.iter().any(|f| f.path == "src/types/index.ts"),
        "expected src/types/index.ts to remain in model files"
    );
    assert!(
        model.files.iter().any(|f| f.path == "src/types/records.ts"),
        "expected src/types/records.ts to resolve through the compiler"
    );
    assert!(
        model.files.iter().any(|f| {
            f.path == "src/components/RouteChrome.tsx"
                && f.imports.iter().any(|imp| imp == "src/types/session.d.ts")
        }),
        "expected @/types/session to resolve to src/types/session.d.ts"
    );
    assert!(
        model.components.iter().any(|c| c.name == "StatusPage"),
        "expected healthy page components to survive"
    );

    let stacked_bars = model
        .components
        .iter()
        .find(|c| c.name == "StackedBars")
        .expect("StackedBars component");
    for slot_name in ["offset", "inlineOffset", "rects"] {
        let slot = stacked_bars
            .slots
            .iter()
            .find(|s| s.name == slot_name)
            .expect(slot_name);
        assert!(
            slot.initial.is_none(),
            "StackedBars.{slot_name} must remain unresolved: {:?}",
            slot.initial
        );
    }

    let summary_stats = model
        .components
        .iter()
        .find(|c| c.name == "SummaryStats")
        .expect("SummaryStats component");
    for slot_name in ["total", "values"] {
        let slot = summary_stats
            .slots
            .iter()
            .find(|s| s.name == slot_name)
            .expect(slot_name);
        assert!(
            slot.initial.is_none(),
            "SummaryStats.{slot_name} must remain unresolved: {:?}",
            slot.initial
        );
    }

    let mutation_diags: Vec<_> = model
        .diagnostics
        .iter()
        .filter(|d| d.code == "unrepresentable-mutation")
        .collect();
    assert!(
        mutation_diags.len() >= 4,
        "expected diagnostics for mutated locals in MetricsChart.tsx: {mutation_diags:?}"
    );
    assert!(
        mutation_diags.iter().all(|d| {
            d.location
                .as_ref()
                .is_some_and(|loc| loc.file == "src/components/MetricsChart.tsx" && loc.line > 0)
        }),
        "diagnostics must name file and location: {mutation_diags:?}"
    );
}
