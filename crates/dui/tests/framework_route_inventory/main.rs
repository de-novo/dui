mod evaluation;
mod navigation;
mod prerender;
mod runtime_targets;

use dui_core::source_model as m;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/route-inventory")
        .join(name)
}

fn map_project(project: &Path, home: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dui"))
        .args(["map", project.to_str().expect("utf8 path")])
        .env("HOME", home)
        .env("DUI_CHROMIUM", home.join("no-browser"))
        .output()
        .expect("run dui map")
}

fn successful_archive(project: &Path) -> (Value, m::SourceModel, Value, Option<Value>) {
    let temp = tempfile::tempdir().expect("temp home");
    let output = map_project(project, temp.path());
    assert!(
        output.status.success(),
        "dui map failed: status={:?}\nstderr={}\nstdout={}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout),
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("map report json");
    assert_eq!(report["browser"], Value::Null);
    assert_eq!(report["sourceModel"], "source-model.json");
    let artifact_dir = PathBuf::from(report["output"].as_str().expect("output directory"));
    let model_bytes = fs::read(artifact_dir.join("source-model.json")).expect("source-model.json");
    let model: m::SourceModel = serde_json::from_slice(&model_bytes).expect("parse source model");
    m::validate(&model).expect("extracted source model validates");
    let graph: Value =
        serde_json::from_slice(&fs::read(artifact_dir.join("graph.json")).expect("graph.json"))
            .expect("graph json");
    let inputs = fs::read(artifact_dir.join("source-inputs.json"))
        .ok()
        .map(|bytes| serde_json::from_slice(&bytes).expect("source inputs json"));
    (report, model, graph, inputs)
}

fn successful_model(project: &Path) -> (Value, m::SourceModel, Value) {
    let (report, model, graph, _) = successful_archive(project);
    (report, model, graph)
}

#[test]
fn generated_filesystem_route_manifest_maps_routes_groups_templates_and_layouts() {
    let (_report, model, graph, inputs) = successful_archive(&fixture_dir("sveltekit"));
    let inputs = inputs.expect("generated session source inputs");
    assert_eq!(model.screens.len(), 3);
    assert!(model.diagnostics.is_empty());
    assert!(
        model
            .files
            .iter()
            .filter(|file| file.path.ends_with(".svelte"))
            .all(|file| file.language == m::Language::Svelte)
    );
    for path in [
        "src/lib/auth/session.svelte.ts",
        "src/lib/session-config.ts",
    ] {
        assert!(
            model
                .files
                .iter()
                .any(|file| { file.path == path && file.language == m::Language::Typescript }),
            "TypeScript program file {path} is model evidence: {:?}",
            model.files
        );
    }
    let session_module = model
        .files
        .iter()
        .find(|file| file.path == "src/lib/auth/session.svelte.ts")
        .expect("session module file");
    assert_eq!(
        session_module.imports,
        ["src/lib/session-config.ts"],
        "compiler module resolution supplies project imports: {session_module:?}"
    );

    let home = model
        .screens
        .iter()
        .find(|screen| screen.route.as_deref() == Some("/"))
        .expect("home screen");
    assert_eq!(home.component, "src/routes/(app)/+page.svelte#+page");
    assert_eq!(
        home.layout_chain,
        [
            "src/routes/+layout.svelte#+layout",
            "src/routes/(app)/+layout.svelte#+layout",
        ]
    );
    let detail = model
        .screens
        .iter()
        .find(|screen| screen.route_template.as_deref() == Some("/users/[id]"))
        .expect("dynamic user screen");
    assert_eq!(detail.route, None);
    assert_eq!(
        detail.component,
        "src/routes/(app)/users/[id]/+page.svelte#+page"
    );
    assert!(
        model
            .components
            .iter()
            .all(|component| !component.id.starts_with("unresolved-route:")),
        "fixture routes resolve to provable component files"
    );
    assert_eq!(graph["nodes"].as_array().expect("graph nodes").len(), 3);
    assert!(
        graph["nodes"]
            .as_array()
            .expect("graph nodes")
            .iter()
            .any(|node| {
                node["routeTemplate"] == "/users/[id]" && node["label"] == "/users/[id]"
            }),
        "dynamic graph node keeps its route template: {graph}"
    );

    let write = model
        .session_writes
        .iter()
        .find(|write| write.key == "synthetic:session")
        .unwrap_or_else(|| panic!("compiler writer fact: {:?}", model.session_writes));
    assert_eq!(write.mechanism, m::SessionReadMechanism::LocalStorage);
    assert_eq!(write.origin, m::Origin::Compiler);
    assert_eq!(write.location.file, "src/lib/auth/session.svelte.ts");
    assert_eq!(write.value_shape["kind"], "object", "{write:?}");
    for field in ["id", "name", "nick"] {
        assert!(
            write.value_shape["fields"]
                .as_array()
                .expect("writer shape fields")
                .iter()
                .any(|entry| entry["name"] == field),
            "ambient framework type participates in writer shape field {field}: {write:?}"
        );
    }
    let read = model
        .session_reads
        .iter()
        .find(|read| read.key.as_deref() == Some("synthetic:session"))
        .unwrap_or_else(|| panic!("compiler reader fact: {:?}", model.session_reads));
    assert_eq!(read.origin, m::Origin::Compiler);
    assert_eq!(
        read.consumer_shape.as_ref().expect("reader shape")["kind"],
        "object"
    );
    assert_eq!(
        read.consumer_shape_proof
            .as_ref()
            .expect("reader proof")
            .kind,
        m::SessionShapeProofKind::TypeGuard
    );

    let seed = inputs
        .pointer("/states/mock:authenticated-session/execution/storage/synthetic:session")
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("generated writer-shape seed: {inputs}"));
    let seed: Value = serde_json::from_str(seed).expect("canonical seed json");
    assert_eq!(
        seed,
        serde_json::json!({"id":"mock id","name":"mock name","nick":"mock nick"})
    );
    let provenance = inputs
        .pointer(
            "/states/mock:authenticated-session/provenance/execution/storage/synthetic:session",
        )
        .and_then(Value::as_str)
        .expect("seed provenance");
    assert!(
        provenance.starts_with("mock: compiler writer shape at src/lib/auth/session.svelte.ts:"),
        "{provenance}"
    );
}

#[test]
fn executable_lazy_route_configuration_maps_components_templates_and_diagnostics() {
    let (_report, model, graph) = successful_model(&fixture_dir("angular"));
    assert_eq!(model.screens.len(), 3);
    assert!(
        model
            .components
            .iter()
            .all(|component| !component.id.starts_with("unresolved-route:")),
        "fixture lazy routes resolve to provable component files"
    );

    let dashboard = model
        .screens
        .iter()
        .find(|screen| screen.route.as_deref() == Some("/dashboard"))
        .expect("dashboard screen");
    assert_eq!(
        dashboard.component,
        "src/app/dashboard.component.ts#DashboardComponent"
    );
    assert_eq!(
        dashboard.layout_chain,
        ["src/app/layout/app-shell.component.ts#AppShellComponent"]
    );
    let detail = model
        .screens
        .iter()
        .find(|screen| screen.route_template.as_deref() == Some("/library/:id"))
        .expect("parameterized detail screen");
    assert_eq!(detail.route, None);
    assert_eq!(
        detail.component,
        "src/app/library/detail.component.ts#DetailComponent"
    );

    let mut redirects: Vec<_> = model
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == "redirect-route")
        .map(|diagnostic| diagnostic.message.as_str())
        .collect();
    redirects.sort_unstable();
    assert_eq!(
        redirects,
        [
            "/ redirects to /dashboard",
            "/legacy redirects to /dashboard",
            "/library redirects to /library/list",
        ]
    );
    assert!(
        model.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "unsupported-route" && diagnostic.message.contains("/**")
        }),
        "wildcard route remains an explicit diagnostic: {:?}",
        model.diagnostics
    );
    assert!(
        model.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "compiler-oracle-unavailable"
                && diagnostic.message == "TypeScript program facts unavailable: tsconfig.json does not exist at the project root"
        }),
        "missing tsconfig is a precise compiler diagnostic: {:?}",
        model.diagnostics
    );
    assert_eq!(graph["nodes"].as_array().expect("graph nodes").len(), 3);

    // Declared redirects are edges, not screens, and resolve to their target screen.
    let edges: Vec<_> = model
        .redirect_edges
        .iter()
        .map(|edge| {
            (
                edge.from.as_str(),
                match &edge.to {
                    dui_core::source_model::RedirectTarget::Route { route } => route.as_str(),
                    dui_core::source_model::RedirectTarget::Unresolved { reason } => {
                        reason.as_str()
                    }
                },
            )
        })
        .collect();
    assert_eq!(
        edges,
        [
            ("/", "/dashboard"),
            ("/legacy", "/dashboard"),
            ("/library", "/library/list"),
        ]
    );
    assert!(
        model
            .redirect_edges
            .iter()
            .all(|edge| edge.evidence.contains("redirectTo")),
        "the stack rule names the declaring field: {:?}",
        model.redirect_edges
    );
    assert_eq!(
        dui_core::source_model::resolve_redirect(&model, "/"),
        dui_core::source_model::RedirectResolution::Screen {
            chain: vec!["/".into(), "/dashboard".into()],
            screen: "route:/dashboard".into(),
        }
    );
    let redirect_edges: Vec<_> = graph["edges"]
        .as_array()
        .expect("graph edges")
        .iter()
        .filter(|edge| edge["kind"] == "redirectsTo")
        .map(|edge| {
            (
                edge["from"].as_str().unwrap_or_default(),
                edge["target"].clone(),
            )
        })
        .collect();
    assert_eq!(redirect_edges.len(), 3, "{graph}");
    assert!(redirect_edges.contains(&("/", serde_json::json!("route:/dashboard"))));
}

#[test]
fn vue_discovery_and_model_use_declared_urls_and_the_same_index_file() {
    // Use the workspace compiler installed for the adapters.
    let project = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).expect("project");
    let root = project.path();
    fs::create_dir_all(root.join("src/pages/reports")).expect("pages");
    fs::write(root.join("package.json"), r#"{"dependencies":{"vue":"3"}}"#).expect("package");
    fs::write(
        root.join("tsconfig.json"),
        r#"{"files":["src/route-map.d.ts"]}"#,
    )
    .expect("tsconfig");
    for name in ["reports", "reports/index", "extra", "other"] {
        fs::write(
            root.join(format!("src/pages/{name}.vue")),
            "<template><main>Report</main></template>",
        )
        .expect("page");
    }
    let map = root.join("src/route-map.d.ts");
    for (quote, reverse) in [("'", false), ("\"", true)] {
        let mut rows = [
            "'/reports': RouteRecordInfo<'/reports', '/public', {}, {}>;",
            "'/reports/': RouteRecordInfo<'/reports/', '/public', {}, {}>;",
            "'/extra': RouteRecordInfo<'/extra', '/extra/', {}, {}>;",
            "'/other': RouteRecordInfo<'/other', '/item/:id', {}, {}>;",
            "'/a': RouteRecordInfo<'/a', '/conflict', {}, {}>;",
            "'/b': RouteRecordInfo<'/b', '/conflict', {}, {}>;",
        ];
        if reverse {
            rows.reverse();
        }
        let source = format!(
            "export interface RouteNamedMap {{\n{}\n}}\n",
            rows.join("\n")
        );
        fs::write(&map, source.replace('\'', quote)).expect("routes");
        let home = tempfile::tempdir().expect("home");
        let out = map_project(root, home.path());
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
        let report: Value = serde_json::from_slice(&out.stdout).expect("report");
        let archive = Path::new(report["output"].as_str().expect("archive"));
        let model: Value =
            serde_json::from_slice(&fs::read(archive.join("source-model.json")).expect("model"))
                .expect("json");
        let discovery = &report["screenDiscovery"];
        assert_eq!(
            discovery["sources"]["/public"],
            "src/pages/reports/index.vue"
        );
        assert_eq!(
            discovery["unresolved"],
            serde_json::json!(["/conflict", "/item/:id"])
        );
        let expected = vec!["/extra/", "/public"];
        for list in [&report["cells"], &model["screens"]] {
            let mut paths: Vec<_> = list
                .as_array()
                .expect("rows")
                .iter()
                .map(|row| {
                    row["path"]
                        .as_str()
                        .or_else(|| row["route"].as_str())
                        .expect("URL")
                })
                .collect();
            paths.sort_unstable();
            paths.dedup();
            assert_eq!(paths, expected);
        }
        for screen in model["screens"].as_array().expect("screens") {
            let route = screen["route"].as_str().expect("URL");
            assert_eq!(screen["location"]["file"], discovery["sources"][route]);
        }
    }
    // File conventions still apply to discovery without a generated table.
    fs::remove_file(map).expect("remove fixture routes");
    fs::write(root.join("src/app.ts"), "export {};").expect("entry");
    fs::write(root.join("tsconfig.json"), r#"{"files":["src/app.ts"]}"#).expect("config");
    let home = tempfile::tempdir().expect("home");
    let out = map_project(root, home.path());
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let report: Value = serde_json::from_slice(&out.stdout).expect("report");
    assert_eq!(
        report["screenDiscovery"]["sources"]["/extra"],
        "src/pages/extra.vue"
    );
    assert_eq!(
        report["screenDiscovery"]["sources"]["/reports"],
        "src/pages/reports/index.vue"
    );
}
