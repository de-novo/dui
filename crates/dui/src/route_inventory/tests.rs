use super::prerender::archive_prerender;
use super::{extract, package_declares_framework, probe_budget, run_inventory_step};
use dui_render_browserless::budget::ProcessBudget;
use serde_json::json;
use std::{fs, path::Path, time::Duration};

#[test]
fn route_evaluation_past_its_work_budget_fails_with_a_labelled_resource_limit() {
    let fixtures =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/framework-route-inventory-tests");
    fs::create_dir_all(&fixtures).expect("fixture parent");
    let project = tempfile::Builder::new()
        .prefix("budget-")
        .tempdir_in(fixtures)
        .expect("fixture directory");
    fs::create_dir_all(project.path().join("src/app")).expect("project src");
    for (path, text) in [
        (
            "package.json",
            r#"{"private":true,"type":"module","dependencies":{"@angular/router":"0.0.0"}}"#,
        ),
        (
            "src/app/app.config.ts",
            r#"import { routes } from "./app.routes";
declare function provideRouter(input: unknown): unknown;
export const appConfig = { providers: [provideRouter(routes)] };
"#,
        ),
        (
            "src/app/app.routes.ts",
            "while (true) {}\nexport const routes = [];\n",
        ),
    ] {
        fs::write(project.path().join(path), text).expect("project file");
    }
    // The module never ends, so half a second of work shows what ten show. The limit on the
    // wall clock stays that of every map: a loaded machine may need many times half a second
    // to give the worker that much work.
    let budget = ProcessBudget {
        cpu: Duration::from_millis(500),
        ..probe_budget()
    };
    let (code, body) = extract(project.path(), budget).expect_err("the budget is spent");
    assert_eq!(code, 3);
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
fn package_declares_framework_matches_stacks_metadata() {
    let cases = [
        (
            "sveltekit in dependencies",
            Some(json!({ "dependencies": { "@sveltejs/kit": "^2.0.0" } })),
            true,
        ),
        (
            "sveltekit in devDependencies",
            Some(json!({ "devDependencies": { "@sveltejs/kit": "^2.0.0" } })),
            true,
        ),
        (
            "angular router in peerDependencies",
            Some(json!({ "peerDependencies": { "@angular/router": "^21.0.0" } })),
            true,
        ),
        (
            "non-string version ignored",
            Some(json!({ "dependencies": { "@angular/router": true } })),
            false,
        ),
        (
            "unrelated web packages ignored",
            Some(json!({
                "dependencies": { "react": "^19.0.0", "react-router-dom": "^7.0.0" },
                "devDependencies": { "vite": "^7.0.0", "typescript": "^5.0.0" }
            })),
            false,
        ),
        ("missing package.json", None, false),
    ];

    for (label, manifest, expected) in cases {
        let project = tempfile::tempdir().expect("temp project");
        if let Some(body) = manifest {
            fs::write(
                project.path().join("package.json"),
                serde_json::to_vec(&body).expect("encode package.json"),
            )
            .expect("write package.json");
        }
        assert_eq!(
            package_declares_framework(project.path()),
            expected,
            "{label}"
        );
    }
}

#[test]
fn route_inventory_adapter_reads_compiled_stacks_metadata() {
    let work = tempfile::tempdir().expect("temp work");
    let script = work.path().join("inventory.mjs");
    fs::write(
        &script,
        include_str!(concat!(env!("OUT_DIR"), "/route-inventory/inventory.mjs")),
    )
    .expect("write inventory.mjs");
    fs::write(
        work.path().join("navigation.mjs"),
        include_str!(concat!(env!("OUT_DIR"), "/route-inventory/navigation.mjs")),
    )
    .expect("write navigation.mjs");
    fs::write(
        work.path().join("server-contracts.json"),
        include_str!("../../../../rules/server-render.json"),
    )
    .expect("write server-contracts.json");
    fs::write(
        work.path().join("stacks-metadata.json"),
        crate::stacks::METADATA_JSON,
    )
    .expect("write stacks-metadata.json");
    fs::write(
        work.path().join("build-configs.json"),
        include_str!(concat!(env!("OUT_DIR"), "/stacks-build-configs.json")),
    )
    .expect("write build-configs.json");
    fs::write(
        work.path().join("route-records.json"),
        include_str!(concat!(env!("OUT_DIR"), "/stacks-route-records.json")),
    )
    .expect("write route-records.json");

    // Unrelated project -> unsupported
    let plain = tempfile::tempdir().expect("plain project");
    fs::write(
        plain.path().join("package.json"),
        r#"{"name":"plain","dependencies":{"react":"^19.0.0"}}"#,
    )
    .expect("write plain package.json");
    let body = run_inventory_step(&script, plain.path(), work.path(), "prepare")
        .expect("run prepare on plain project");
    assert_eq!(body["status"], "unsupported");

    // SvelteKit project without build artifacts -> SvelteKit strategy selected via stacks.toml
    let svelte = tempfile::tempdir().expect("svelte project");
    fs::write(
        svelte.path().join("package.json"),
        r#"{"name":"kit","devDependencies":{"@sveltejs/kit":"^2.0.0"}}"#,
    )
    .expect("write svelte package.json");
    let body = run_inventory_step(&script, svelte.path(), work.path(), "prepare")
        .expect("run prepare on svelte project");
    assert_eq!(body["status"], "error");
    let message = body["message"].as_str().unwrap_or("");
    assert!(
        message.contains(".svelte-kit/output/server/manifest.js")
            && message.contains(".svelte-kit/generated/build/client/app.js"),
        "unexpected sveltekit message: {message}"
    );

    // Angular project without route config -> Angular strategy selected via stacks.toml
    let angular = tempfile::tempdir().expect("angular project");
    fs::write(
        angular.path().join("package.json"),
        r#"{"name":"ng","dependencies":{"@angular/router":"^21.0.0"}}"#,
    )
    .expect("write angular package.json");
    let body = run_inventory_step(&script, angular.path(), work.path(), "prepare")
        .expect("run prepare on angular project");
    assert_eq!(body["status"], "error");
    let message = body["message"].as_str().unwrap_or("");
    assert!(
        message.contains("no route configuration entry was found"),
        "unexpected angular message: {message}"
    );
}

#[test]
fn static_documents_stay_in_the_build_and_share_a_byte_budget() {
    let project = tempfile::tempdir().expect("fixture");
    let archive = tempfile::tempdir().expect("archive");
    let pages = project.path().join("pages");
    fs::create_dir(&pages).expect("pages");
    fs::write(project.path().join("outside.html"), "bad").expect("outside");
    fs::write(pages.join("one.html"), "one").expect("one");
    fs::write(pages.join("two.html"), "two").expect("two");
    #[cfg(unix)]
    std::os::unix::fs::symlink(
        project.path().join("outside.html"),
        pages.join("linked.html"),
    )
    .expect("link");
    let mut budget = 5;
    let mut read =
        |route| archive_prerender(project.path(), "pages", route, archive.path(), &mut budget);
    for route in [
        "/missing",
        "/linked",
        "/../outside",
        "/%2e%2e/outside",
        "//one",
        "/one?x",
        "/one#x",
    ] {
        assert!(read(route).is_err(), "{route}");
    }
    assert!(read("/one").is_ok());
    assert!(read("/two").expect_err("limit").contains("byte limit"));
    assert_eq!(budget, 2);
    assert_eq!(fs::read_dir(archive.path()).expect("archive").count(), 1);
}

#[test]
fn capture_mode_exercises_all_concrete_inventory_routes_and_attaches_navigation_evidence() {
    use super::{RouteInventory, attach_to_runtime_archive, enrich_web_manifest};
    use crate::{analysis, ports::Renderer};
    use dui_core::source_model::SourceModel;
    use serde_json::Value;
    use std::error::Error;
    use std::path::Path;

    struct RecordingRenderer(Vec<String>);
    impl Renderer for RecordingRenderer {
        fn capture(
            &mut self,
            spec: &Value,
            _input: &Value,
            width: u32,
            image: &Path,
        ) -> Result<Value, Box<dyn Error>> {
            let path = spec["path"].as_str().unwrap_or("/").to_owned();
            self.0.push(path.clone());
            fs::write(image, [137, 80, 78, 71, 13, 10, 26, 10])?;
            Ok(json!({
                "ready": true,
                "settled": true,
                "selectorVisible": true,
                "path": path,
                "width": width,
                "links": [],
                "renderTree": [{"tag": "main"}],
                "assertions": [],
                "slots": {},
                "responseChecks": {},
                "apiErrors": {},
            }))
        }
    }

    let dir = tempfile::tempdir().expect("tempdir");
    let app = dir.path().join("app");
    let out = dir.path().join("out");
    fs::create_dir_all(&app).expect("app dir");
    fs::create_dir_all(&out).expect("out dir");
    let model_json = json!({
        "schemaVersion": 1,
        "extractor": {"name": "dui-route-inventory-angular", "version": "1"},
        "files": [
            {"path": "src/app/app.routes.ts", "language": "typescript", "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},
            {"path": "src/app/dashboard.component.ts", "language": "typescript", "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"},
            {"path": "src/app/detail.component.ts", "language": "typescript", "sha256": "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"},
            {"path": "src/app/library.component.ts", "language": "typescript", "sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"}
        ],
        "screens": [
            {
                "id": "route:/dashboard",
                "name": "Dashboard",
                "route": "/dashboard",
                "component": "src/app/dashboard.component.ts#DashboardComponent",
                "origin": "syntax",
                "location": {"file": "src/app/dashboard.component.ts", "line": 1, "column": 1, "start": 0, "end": 0}
            },
            {
                "id": "route:/library",
                "name": "Library",
                "route": "/library",
                "component": "src/app/library.component.ts#LibraryComponent",
                "origin": "syntax",
                "location": {"file": "src/app/library.component.ts", "line": 1, "column": 1, "start": 0, "end": 0}
            },
            {
                "id": "route:/library/:id",
                "name": "Detail",
                "routeTemplate": "/library/:id",
                "component": "src/app/detail.component.ts#DetailComponent",
                "origin": "syntax",
                "location": {"file": "src/app/detail.component.ts", "line": 1, "column": 1, "start": 0, "end": 0}
            }
        ],
        "components": [
            {
                "id": "src/app/dashboard.component.ts#DashboardComponent",
                "name": "DashboardComponent",
                "location": {"file": "src/app/dashboard.component.ts", "line": 1, "column": 1, "start": 0, "end": 0},
                "slots": [],
                "root": {"kind": "placeholder", "id": "src/app/dashboard.component.ts#DashboardComponent@0", "reason": "placeholder", "subject": "unexpanded component", "location": {"file": "src/app/dashboard.component.ts", "line": 1, "column": 1, "start": 0, "end": 0}}
            },
            {
                "id": "src/app/detail.component.ts#DetailComponent",
                "name": "DetailComponent",
                "location": {"file": "src/app/detail.component.ts", "line": 1, "column": 1, "start": 0, "end": 0},
                "slots": [],
                "root": {"kind": "placeholder", "id": "src/app/detail.component.ts#DetailComponent@0", "reason": "placeholder", "subject": "unexpanded component", "location": {"file": "src/app/detail.component.ts", "line": 1, "column": 1, "start": 0, "end": 0}}
            },
            {
                "id": "src/app/library.component.ts#LibraryComponent",
                "name": "LibraryComponent",
                "location": {"file": "src/app/library.component.ts", "line": 1, "column": 1, "start": 0, "end": 0},
                "slots": [],
                "root": {"kind": "placeholder", "id": "src/app/library.component.ts#LibraryComponent@0", "reason": "placeholder", "subject": "unexpanded component", "location": {"file": "src/app/library.component.ts", "line": 1, "column": 1, "start": 0, "end": 0}}
            }
        ],
        "edges": [
            {
                "id": "src/app/dashboard.component.ts#DashboardComponent@0:link.1",
                "from": "src/app/dashboard.component.ts#DashboardComponent@0",
                "kind": "link",
                "to": {"kind": "screen", "screen": "route:/library"},
                "origin": "syntax",
                "location": {"file": "src/app/dashboard.component.ts", "line": 3, "column": 5, "start": 10, "end": 30}
            },
            {
                "id": "src/app/dashboard.component.ts#DashboardComponent@0:navigate.1",
                "from": "src/app/dashboard.component.ts#DashboardComponent@0",
                "kind": "navigate",
                "to": {"kind": "opaque", "expr": {"kind": "opaque", "text": "this.router.navigate(['/library', id])"}},
                "origin": "syntax",
                "location": {"file": "src/app/dashboard.component.ts", "line": 6, "column": 5, "start": 40, "end": 78}
            }
        ],
        "redirectEdges": [
            {
                "id": "redirect:/legacy",
                "from": "/legacy",
                "to": {"kind": "route", "route": "/dashboard"},
                "origin": "syntax",
                "evidence": "redirectTo",
                "location": {"file": "src/app/app.routes.ts", "line": 1, "column": 1, "start": 0, "end": 0}
            }
        ],
        "diagnostics": []
    });
    let model = SourceModel::from_json(&model_json.to_string()).expect("valid model");
    let inventory = RouteInventory {
        app: app.clone(),
        model,
        discovery: json!({
            "kind": "framework-route-inventory",
            "evidence": "src/app/app.routes.ts",
            "execution": "confined-browserless-worker",
            "navigation": {"declared": 2, "resolved": 1, "unresolved": 1}
        }),
    };
    let mut manifest = json!({
        "surface": "universal-web",
        "host": "static",
        "root": "dist",
        "path": "/dashboard",
        "readySelector": "main",
        "widths": [1280],
        "routeSelector": "a[href]",
        "capture": true,
        "discoverOverlays": false
    });
    enrich_web_manifest(&mut manifest, &inventory);
    let manifest_path = dir.path().join("map.json");
    fs::write(
        &manifest_path,
        serde_json::to_vec(&manifest).expect("encode"),
    )
    .expect("write");

    let mut renderer = RecordingRenderer(Vec::new());
    let facts = json!({"facts": [], "diagnostics": [], "autoMocks": {}});
    let mut report = analysis::exercise_with_renderer(
        Some(&mut renderer),
        facts,
        &manifest_path,
        Some(&app),
        &out,
        Some(json!({"product": "test-chromium"})),
        true,
    )
    .expect("capture verified");
    attach_to_runtime_archive(&out, &inventory, &mut report).expect("attach inventory");

    assert_eq!(renderer.0, vec!["/dashboard", "/library"]);
    assert_eq!(report["screenDiscovery"]["mode"], "route-inventory+links");
    assert_eq!(report["sourceModel"], "source-model.json");
    assert_eq!(report["coverage"]["captured"], 2);
    assert_eq!(report["coverage"]["verified"], 2);
    assert_eq!(
        report["screenDiscovery"]["unresolvedRelations"]
            .as_array()
            .expect("unresolved")
            .len(),
        1
    );

    let graph: Value =
        serde_json::from_slice(&fs::read(out.join("graph.json")).expect("graph")).expect("json");
    assert!(
        graph["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .any(|node| node["id"] == "route:/library/:id"
                && node["routeTemplate"] == "/library/:id")
    );
    assert!(
        graph["edges"]
            .as_array()
            .expect("edges")
            .iter()
            .any(|edge| {
                edge["kind"] == "linksTo"
                    && edge["source"] == "route:/dashboard"
                    && edge["target"] == "route:/library"
                    && edge["origin"] == "syntax"
                    && edge["location"]["file"] == "src/app/dashboard.component.ts"
            })
    );
    assert!(
        graph["edges"]
            .as_array()
            .expect("edges")
            .iter()
            .any(|edge| {
                edge["kind"] == "redirectsTo"
                    && edge["from"] == "/legacy"
                    && edge["target"] == "route:/dashboard"
            })
    );
}
