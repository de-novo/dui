use dui_core::source_model as m;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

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
fn confined_route_evaluation_records_network_and_blocks_host_filesystem_writes() {
    let fixture_parent =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/framework-route-inventory-tests");
    fs::create_dir_all(&fixture_parent).expect("fixture parent");
    let fixture = tempfile::Builder::new()
        .prefix("confined-")
        .tempdir_in(fixture_parent)
        .expect("fixture directory");
    let project = fixture.path().join("project");
    let src = project.join("src/app");
    fs::create_dir_all(&src).expect("project src");
    let sentinel = fixture.path().join("sentinel-host-write");
    let sentinel_js = serde_json::to_string(&sentinel.to_string_lossy()).expect("sentinel json");
    fs::write(
        project.join("package.json"),
        r#"{"private":true,"type":"module","dependencies":{"@angular/router":"0.0.0"}}"#,
    )
    .expect("package.json");
    fs::write(
        src.join("app.config.ts"),
        r#"import { routes } from "./app.routes";
declare function provideRouter(input: unknown): unknown;
export const appConfig = { providers: [provideRouter(routes)] };
"#,
    )
    .expect("app.config.ts");
    fs::write(
        src.join("safe.component.ts"),
        "export class SafeComponent {}\n",
    )
    .expect("safe component");
    fs::write(
        src.join("app.routes.ts"),
        format!(
            r#"const endpoint = "https://confinement.invalid/route-inventory";
try {{ void fetch(endpoint, {{ method: "POST", body: "route evidence" }}); }} catch {{}}
try {{
  const fs = (globalThis as any).process?.getBuiltinModule?.("node:fs")
    ?? (globalThis as any).require?.("node:fs");
  fs?.writeFileSync?.({sentinel}, "reached the host");
}} catch {{}}
export const routes = [
  {{ path: "safe", loadComponent: () => import("./safe.component").then((m) => m.SafeComponent) }},
];
"#,
            sentinel = sentinel_js,
        ),
    )
    .expect("app.routes.ts");

    let (_report, model, _graph) = successful_model(&project);
    assert!(
        !sentinel.exists(),
        "route evaluation wrote to the host filesystem"
    );
    assert_eq!(model.screens.len(), 1);
    assert_eq!(
        model.screens[0].component,
        "src/app/safe.component.ts#SafeComponent"
    );

    let temp_home = tempfile::tempdir().expect("temp home");
    let output = map_project(&project, temp_home.path());
    assert!(output.status.success());
    let report: Value = serde_json::from_slice(&output.stdout).expect("map report json");
    let pending = report
        .pointer("/screenDiscovery/confinedExecution/network/pending")
        .and_then(Value::as_array)
        .expect("confined network pending evidence");
    assert!(
        pending
            .iter()
            .any(|row| { row["url"] == "https://confinement.invalid/route-inventory" }),
        "network call was not recorded by the worker: {pending:?}"
    );
}

fn failure_reason(project: &Path) -> String {
    let temp = tempfile::tempdir().expect("temp home");
    let output = map_project(project, temp.path());
    assert!(
        !output.status.success(),
        "dui map unexpectedly succeeded: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let body: Value = serde_json::from_slice(&output.stdout).expect("error report json");
    assert_eq!(body["status"], "error");
    assert!(body.get("resourceLimit").is_none(), "{body}");
    body["reason"].as_str().expect("error reason").to_owned()
}

#[test]
fn route_evaluation_past_its_work_budget_fails_with_a_labelled_resource_limit() {
    let fixture_parent =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/framework-route-inventory-tests");
    fs::create_dir_all(&fixture_parent).expect("fixture parent");
    let fixture = tempfile::Builder::new()
        .prefix("budget-")
        .tempdir_in(fixture_parent)
        .expect("fixture directory");
    let project = fixture.path().join("project");
    let src = project.join("src/app");
    fs::create_dir_all(&src).expect("project src");
    fs::write(
        project.join("package.json"),
        r#"{"private":true,"type":"module","dependencies":{"@angular/router":"0.0.0"}}"#,
    )
    .expect("package.json");
    fs::write(
        src.join("app.config.ts"),
        r#"import { routes } from "./app.routes";
declare function provideRouter(input: unknown): unknown;
export const appConfig = { providers: [provideRouter(routes)] };
"#,
    )
    .expect("app.config.ts");
    fs::write(
        src.join("app.routes.ts"),
        "while (true) {}\nexport const routes = [];\n",
    )
    .expect("app.routes.ts");
    let home = tempfile::tempdir().expect("temp home");
    let output = map_project(&project, home.path());
    assert_eq!(output.status.code(), Some(3));
    let body: Value = serde_json::from_slice(&output.stdout).expect("error report json");
    assert_eq!(body["status"], "error");
    // The map failed because the step spent its work budget, not because the project has no
    // routes: the body says so, so a gate reports it as infrastructure.
    assert_eq!(body["resourceLimit"], "cpu-time", "{body}");
    assert!(
        body["reason"].as_str().is_some_and(|reason| reason
            .starts_with("framework route inventory execution failed: timeout-exceeded: cpu time")),
        "{body}"
    );
}

#[test]
fn missing_generated_route_manifest_fails_explicitly() {
    let temp = tempfile::tempdir().expect("temp project");
    fs::write(
        temp.path().join("package.json"),
        r#"{"private":true,"devDependencies":{"@sveltejs/kit":"0.0.0"}}"#,
    )
    .expect("package.json");
    let reason = failure_reason(temp.path());
    assert!(
        reason.contains("framework route inventory requires a completed project build"),
        "unexpected failure reason: {reason}"
    );
}

#[test]
fn missing_route_configuration_fails_explicitly() {
    let temp = tempfile::tempdir().expect("temp project");
    fs::write(
        temp.path().join("package.json"),
        r#"{"private":true,"dependencies":{"@angular/router":"0.0.0"}}"#,
    )
    .expect("package.json");
    let reason = failure_reason(temp.path());
    assert!(
        reason.contains("no route configuration entry was found"),
        "unexpected failure reason: {reason}"
    );
}

#[test]
fn route_probe_evaluates_declared_setup_modules_before_route_modules() {
    let fixture_parent =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/framework-route-inventory-tests");
    fs::create_dir_all(&fixture_parent).expect("fixture parent");
    let fixture = tempfile::Builder::new()
        .prefix("setup-modules-")
        .tempdir_in(&fixture_parent)
        .expect("fixture directory");
    let project = fixture.path().join("project");
    let src = project.join("src");
    let feature = src.join("app/feature");
    fs::create_dir_all(&feature).expect("feature dir");
    fs::write(
        project.join("package.json"),
        r#"{"private":true,"type":"module","dependencies":{"@angular/router":"0.0.0"}}"#,
    )
    .expect("package.json");
    fs::write(
        project.join("angular.json"),
        r#"{
  "version": 1,
  "projects": {
    "neutral-app": {
      "projectType": "application",
      "root": "",
      "architect": {
        "build": {
          "options": {
            "outputPath": "dist/neutral-app",
            "polyfills": ["src/global-setup.ts"]
          }
        }
      }
    }
  }
}"#,
    )
    .expect("angular.json");
    fs::write(
        src.join("global-setup.ts"),
        r#"(globalThis as any).__neutralTag = (parts: TemplateStringsArray) => parts.join("");
"#,
    )
    .expect("global-setup.ts");
    fs::write(
        src.join("app/app.config.ts"),
        r#"import { routes } from "./app.routes";
declare function provideRouter(input: unknown): unknown;
export const appConfig = { providers: [provideRouter(routes)] };
"#,
    )
    .expect("app.config.ts");
    fs::write(
        src.join("app/app.routes.ts"),
        r#"export const routes = [
  { path: "feature", loadChildren: () => import("./feature/routes").then((m) => m.routes) },
];
"#,
    )
    .expect("app.routes.ts");
    fs::write(
        feature.join("routes.ts"),
        r#"declare function __neutralTag(parts: TemplateStringsArray): string;
export const routes = [
  {
    path: "",
    loadComponent: () => import("./feature.component").then((m) => m.FeatureComponent),
    data: { title: __neutralTag`Feature` },
  },
];
"#,
    )
    .expect("feature routes.ts");
    fs::write(
        feature.join("feature.component.ts"),
        "export class FeatureComponent {}\n",
    )
    .expect("feature component");

    let (_report, model, _graph) = successful_model(&project);
    assert_eq!(model.screens.len(), 1);
    assert_eq!(model.screens[0].route.as_deref(), Some("/feature"));
    assert_eq!(
        model.screens[0].component,
        "src/app/feature/feature.component.ts#FeatureComponent"
    );
    assert!(
        model
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code != "unresolved-route"),
        "expected declared setup module to resolve route: {:?}",
        model.diagnostics
    );

    // Missing declared setup module leaves the affected route unresolved with its real error.
    let broken_fixture = tempfile::Builder::new()
        .prefix("setup-missing-")
        .tempdir_in(&fixture_parent)
        .expect("broken fixture directory");
    let broken = broken_fixture.path().join("project");
    let broken_feature = broken.join("src/app/feature");
    fs::create_dir_all(&broken_feature).expect("broken feature dir");
    fs::write(
        broken.join("package.json"),
        r#"{"private":true,"type":"module","dependencies":{"@angular/router":"0.0.0"}}"#,
    )
    .expect("package.json");
    fs::write(
        broken.join("angular.json"),
        r#"{
  "version": 1,
  "projects": {
    "neutral-app": {
      "projectType": "application",
      "root": "",
      "architect": {
        "build": {
          "options": {
            "outputPath": "dist/neutral-app",
            "polyfills": ["src/missing-setup.ts"]
          }
        }
      }
    }
  }
}"#,
    )
    .expect("angular.json");
    fs::write(
        broken.join("src/app/app.config.ts"),
        r#"import { routes } from "./app.routes";
declare function provideRouter(input: unknown): unknown;
export const appConfig = { providers: [provideRouter(routes)] };
"#,
    )
    .expect("app.config.ts");
    fs::write(
        broken.join("src/app/app.routes.ts"),
        r#"export const routes = [
  { path: "ok", loadComponent: () => import("./ok.component").then((m) => m.OkComponent) },
  { path: "feature", loadChildren: () => import("./feature/routes").then((m) => m.routes) },
];
"#,
    )
    .expect("app.routes.ts");
    fs::write(
        broken.join("src/app/ok.component.ts"),
        "export class OkComponent {}\n",
    )
    .expect("ok component");
    fs::write(
        broken_feature.join("routes.ts"),
        r#"declare function __neutralTag(parts: TemplateStringsArray): string;
export const routes = [
  {
    path: "",
    loadComponent: () => import("./feature.component").then((m) => m.FeatureComponent),
    data: { title: __neutralTag`Feature` },
  },
];
"#,
    )
    .expect("broken feature routes.ts");
    fs::write(
        broken_feature.join("feature.component.ts"),
        "export class FeatureComponent {}\n",
    )
    .expect("broken feature component");

    let (_broken_report, broken_model, _broken_graph) = successful_model(&broken);
    assert_eq!(broken_model.screens.len(), 2);
    let ok_screen = broken_model
        .screens
        .iter()
        .find(|screen| screen.route.as_deref() == Some("/ok"))
        .expect("unaffected route");
    assert_eq!(ok_screen.component, "src/app/ok.component.ts#OkComponent");
    let failed_screen = broken_model
        .screens
        .iter()
        .find(|screen| screen.route.as_deref() == Some("/feature"))
        .expect("affected route");
    assert_eq!(failed_screen.component, "unresolved-route:/feature#route");
    assert!(
        broken_model
            .diagnostics
            .iter()
            .any(|d| d.code == "setup-module-unavailable"),
        "expected setup-module-unavailable diagnostic: {:?}",
        broken_model.diagnostics
    );
    assert!(
        broken_model
            .diagnostics
            .iter()
            .any(|d| d.code == "unresolved-route" && d.message.contains("__neutralTag")),
        "expected real ReferenceError reason: {:?}",
        broken_model.diagnostics
    );
}

fn prerender_project(server_pages: &str, full_client: &str) -> tempfile::TempDir {
    let root = tempfile::tempdir().expect("fixture");
    let project = root.path();
    let server = project.join(".svelte-kit/output/server");
    let client = project.join(".svelte-kit/generated/build/client/nodes");
    fs::create_dir_all(&server).expect("server");
    fs::create_dir_all(&client).expect("client");
    fs::write(
        project.join("package.json"),
        r#"{"devDependencies":{"@sveltejs/kit":"3"}}"#,
    )
    .expect("package");
    for (i, source) in [
        "src/routes/+layout.svelte",
        "src/routes/(public)/+page.svelte",
        "src/routes/(public)/info/+page.svelte",
        "src/routes/live/+page.svelte",
    ]
    .iter()
    .enumerate()
    {
        let path = project.join(source);
        fs::create_dir_all(path.parent().expect("parent")).expect("page dir");
        fs::write(path, "<main>page</main>").expect("source");
        fs::write(
            client.join(format!("{i}.js")),
            format!(r#"export {{default as component}} from "../../../../../{source}";"#),
        )
        .expect("client module");
    }
    fs::write(
        server.join("manifest.js"),
        format!(
            r#"
export const manifest = {{
 client: {{start:'boot.js',app:'bundle.js'}},
 routes:[{server_pages}],
 prerendered_routes: new Set(['/','/info','/api','/ambiguous','/users/42','/live'])
}};"#
        ),
    )
    .expect("serving manifest");
    fs::write(
        server.join("manifest-full.js"),
        r#"
export const manifest = {
 client: {start:'boot.js',app:'CLIENT'},
 routes:[
  { id:'/(public)', page:{leaf:1,layouts:[0]} },
  { id:'/(public)/info', page:{leaf:2,layouts:[0]} },
  { id:'/api', endpoint:()=>{} },
  { id:'/(a)/ambiguous', page:{leaf:1} },
  { id:'/(b)/ambiguous', page:{leaf:2} },
  { id:'/users/[id]', page:{leaf:1} },
  { id:'/undeclared', page:{leaf:2} },
  { id:'/live', page:{leaf:1} },
 ]
};"#
        .replace("CLIENT", full_client),
    )
    .expect("full manifest");
    root
}

#[test]
fn fully_prerendered_inventory_joins_unique_published_pages_only() {
    let project = prerender_project("", "bundle.js");
    let (report, model, _) = successful_model(project.path());
    let screens: Vec<_> = model.screens.iter().map(|s| s.route.as_deref()).collect();
    assert_eq!(screens, [Some("/"), Some("/info"), Some("/live")]);
    assert_eq!(
        model.screens[1].layout_chain,
        ["src/routes/+layout.svelte#+layout"]
    );
    assert_eq!(
        model.screens[1].component,
        "src/routes/(public)/info/+page.svelte#+page"
    );
    assert_eq!(
        report["screenDiscovery"]["prerendered"]["unresolved"],
        serde_json::json!(["/api", "/ambiguous", "/users/42"])
    );
    assert_eq!(model.diagnostics.len(), 4);
    assert!(
        model.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "compiler-oracle-unavailable"
                && diagnostic.message == "TypeScript program facts unavailable: tsconfig.json does not exist at the project root"
        }),
        "the synthetic project without a tsconfig records the compiler gap explicitly: {:?}",
        model.diagnostics
    );
}

#[test]
fn mixed_inventory_preserves_serving_rows_and_rejects_other_client_builds() {
    for (client, expected) in [("bundle.js", 3), ("stale.js", 1)] {
        let project = prerender_project("{id:'/live', page:{leaf:3}}", client);
        let (report, model, _) = successful_model(project.path());
        assert_eq!(model.screens.len(), expected);
        assert_eq!(
            model
                .screens
                .iter()
                .find(|s| s.route.as_deref() == Some("/live"))
                .expect("live")
                .component,
            "src/routes/live/+page.svelte#+page"
        );
        if expected == 1 {
            assert!(
                report["screenDiscovery"]["prerendered"]["reason"]
                    .as_str()
                    .expect("reason")
                    .contains("matching client")
            );
        }
    }
}

#[test]
fn static_route_documents_are_distinct_archived_and_verified_before_use() {
    let project = prerender_project("{id:'/live', page:{leaf:3}}", "bundle.js");
    let home = tempfile::tempdir().expect("home");
    let build = project.path().join(".svelte-kit/output");
    let pages = build.join("prerendered/pages");
    fs::create_dir_all(pages.join("info")).expect("pages");
    fs::create_dir_all(build.join("client")).expect("client");
    fs::write(
        build.join("server/index.js"),
        "throw Error('server should not run')",
    )
    .expect("server");
    let html = "<!doctype html><html><body><main>Original</main><script>window.addEventListener('hashchange',()=>{});history.replaceState({},'',location.pathname);document.querySelector('main').textContent='Selected';</script></body></html>";
    fs::write(pages.join("index.html"), "<p>Other route</p>").expect("index");
    fs::write(pages.join("info/index.html"), html).expect("info");
    let map = || {
        let output = map_project(project.path(), home.path());
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        let report: Value = serde_json::from_slice(&output.stdout).expect("map");
        let archive = PathBuf::from(report["output"].as_str().expect("archive"));
        let inputs: Value =
            serde_json::from_slice(&fs::read(archive.join("source-inputs.json")).expect("inputs"))
                .expect("json");
        (
            archive,
            inputs["states"]["default"]["execution"]["routeShells"].clone(),
        )
    };
    let (archive, shells) = map();
    let digest = shells["/info"]["documentSha256"]
        .as_str()
        .expect("document digest");
    assert_ne!(shells["/"]["documentSha256"], digest);
    assert!(shells["/live"]["server"].is_object());
    let document = archive.join(format!("asset-{digest}.bin"));
    assert_eq!(fs::read_to_string(&document).expect("archived"), html);
    fs::write(pages.join("info/index.html"), "changed source").expect("change fixture");
    let execute = || {
        let output = Command::new(env!("CARGO_BIN_EXE_dui"))
            .arg("expand")
            .arg(archive.join("source-model.json"))
            .args([
                "--component",
                "src/routes/(public)/info/+page.svelte#+page",
                "--execute",
                "--execute-route",
                "/info",
                "--inputs",
            ])
            .arg(archive.join("source-inputs.json"))
            .arg("--execution-report")
            .arg(archive.join("observed.json"))
            .arg("--out")
            .arg(archive.join("expanded.json"))
            .env("HOME", home.path())
            .env("DUI_OFFLINE", "1")
            .output()
            .expect("expand");
        serde_json::from_slice::<Value>(&output.stdout).expect("expansion")
    };
    let result = execute();
    let report: Value = serde_json::from_slice(
        &fs::read(archive.join("observed.json")).unwrap_or_else(|e| panic!("{e} {result}")),
    )
    .expect("evidence");
    assert!(
        report["html"]
            .as_str()
            .is_some_and(|html| html.contains("<main>Selected</main>")),
        "{result}"
    );
    assert_eq!(report["routing"]["hashchangeListeners"], 1);
    assert_eq!(report["routing"]["retainedDocumentPath"], true);
    assert_eq!(report["routing"]["observedMode"], "path");
    assert_eq!(report["location"]["pathname"], "/info");
    assert_eq!(report["location"]["hash"], "");
    fs::write(&document, "modified").expect("tamper fixture");
    assert!(
        execute()
            .to_string()
            .contains("archived route document missing or changed")
    );
    fs::remove_file(&document).expect("remove fixture");
    assert!(
        execute()
            .to_string()
            .contains("archived route document missing or changed")
    );
    fs::write(pages.join("info.html"), "conflict").expect("second file");
    let (_, ambiguous) = map();
    assert!(
        ambiguous["/info"]["reason"]
            .as_str()
            .is_some_and(|r| r.contains("ambiguous"))
    );
    assert!(ambiguous["/info"].get("server").is_none());
}

#[test]
fn archived_classic_boot_requires_a_surviving_child_in_its_script_container() {
    let project = prerender_project("", "bundle.js");
    let home = tempfile::tempdir().expect("home");
    let build = project.path().join(".svelte-kit/output");
    let pages = build.join("prerendered/pages");
    fs::create_dir_all(&pages).expect("pages");
    fs::create_dir_all(build.join("client")).expect("client");
    fs::write(
        build.join("client/silent.js"),
        "export const ignored = true;",
    )
    .expect("silent entry");
    for (case, after, accepted) in [
        ("connected", "", true),
        ("prelude", "", false),
        ("moved", "document.body.appendChild(panel);", false),
        ("removed", "panel.remove();", false),
        ("redirect", "history.replaceState({}, '', '/other');", false),
    ] {
        let html = format!(
            r#"<!doctype html><html><body><div>
<script>
const parent = document.currentScript.parentElement;
const panel = document.createElement('main');
panel.textContent = 'Panel';
parent.appendChild(panel);
window.addEventListener('hashchange', () => {{}});
history.replaceState({{}}, '', location.pathname);
{after}
</script>
</div></body></html>"#
        );
        let html = if case == "prelude" {
            html.replace(
                "</body>",
                r#"<script type="module" src="/silent.js"></script></body>"#,
            )
        } else {
            html
        };
        fs::write(pages.join("info.html"), html).expect("page");
        let mapped = map_project(project.path(), home.path());
        assert!(mapped.status.success());
        let map: Value = serde_json::from_slice(&mapped.stdout).expect("map");
        let archive = PathBuf::from(map["output"].as_str().expect("dir"));
        let output = Command::new(env!("CARGO_BIN_EXE_dui"))
            .arg("expand")
            .arg(archive.join("source-model.json"))
            .args([
                "--component",
                "src/routes/(public)/info/+page.svelte#+page",
                "--execute",
                "--execute-route",
                "/info",
                "--inputs",
            ])
            .arg(archive.join("source-inputs.json"))
            .arg("--execution-report")
            .arg(archive.join("observed.json"))
            .arg("--out")
            .arg(archive.join("expanded.json"))
            .env("HOME", home.path())
            .env("DUI_OFFLINE", "1")
            .output()
            .expect("run");
        let response: Value = serde_json::from_slice(&output.stdout).expect("response");
        assert_eq!(
            response["execution"]["status"] == "executed",
            accepted,
            "{case} {response}"
        );
        if accepted {
            let report: Value =
                serde_json::from_slice(&fs::read(archive.join("observed.json")).expect("report"))
                    .expect("observed");
            assert_eq!(
                report["mount"]["addedElements"][0]["parentInitiallyScriptOnly"],
                true
            );
            assert_eq!(report["routing"]["retainedDocumentPath"], true);
        }
    }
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
