use super::prerender::archive_prerender;
use super::{
    RouteInventory, attach_to_runtime_archive, enrich_web_manifest, extract,
    package_declares_framework, probe_budget,
};
use crate::{analysis, ports::Renderer};
use dui_core::source_model::SourceModel;
use dui_render_browserless::budget::ProcessBudget;
use serde_json::{Value, json};
use std::{error::Error, fs, path::Path, time::Duration};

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

/// A route table is live code: reading one entry of it can fail like any other call.
#[test]
fn a_route_table_that_breaks_while_it_is_read_says_so() {
    let fixtures =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/framework-route-inventory-tests");
    fs::create_dir_all(&fixtures).expect("fixture parent");
    let project = tempfile::Builder::new()
        .prefix("broken-")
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
            r#"export const routes = [{ path: "first" }];
Object.defineProperty(routes, 1, { get() { throw new Error("no second route"); } });
"#,
        ),
    ] {
        fs::write(project.path().join(path), text).expect("project file");
    }
    let (code, body) = extract(project.path(), probe_budget()).expect_err("a broken table");
    assert_eq!(code, 3);
    let reason = "framework route inventory failed: \
                  framework route inventory execution failed: no second route";
    assert_eq!(body["reason"], reason, "{body}");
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
    let map = |package: &str| {
        let project = tempfile::tempdir().expect("project");
        fs::write(project.path().join("package.json"), package).expect("write package.json");
        extract(project.path(), probe_budget())
    };
    let message = |package: &str| {
        let (code, body) = map(package).expect_err("no routes");
        assert_eq!(code, 3);
        body["reason"].as_str().expect("reason").to_owned()
    };

    // Unrelated project -> unsupported
    let plain = map(r#"{"name":"plain","dependencies":{"react":"^19.0.0"}}"#);
    assert!(plain.expect("no error").is_none());

    // SvelteKit project without build artifacts -> SvelteKit strategy selected via stacks.toml
    let message_of_kit = message(r#"{"name":"kit","devDependencies":{"@sveltejs/kit":"^2.0.0"}}"#);
    assert!(
        message_of_kit.contains(".svelte-kit/output/server/manifest.js")
            && message_of_kit.contains(".svelte-kit/generated/build/client/app.js"),
        "unexpected sveltekit message: {message_of_kit}"
    );

    // Angular project without route config -> Angular strategy selected via stacks.toml
    let message = message(r#"{"name":"ng","dependencies":{"@angular/router":"^21.0.0"}}"#);
    assert!(
        message.contains("no route configuration entry was found"),
        "unexpected angular message: {message}"
    );
}

/// A project beside the workspace packages, so that it finds a bundler.
fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
    let parent =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/framework-route-inventory-tests");
    fs::create_dir_all(&parent).expect("fixture parent");
    let project = tempfile::tempdir_in(parent).expect("fixture directory");
    for (path, text) in files {
        let path = project.path().join(path);
        fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        fs::write(path, text).expect("project file");
    }
    project
}

#[test]
fn a_long_route_table_keeps_every_route_and_a_default_export() {
    let project = project(&[
        (
            "package.json",
            r#"{"dependencies":{"@angular/router":"21"}}"#,
        ),
        (
            "src/app/app.routes.ts",
            r#"export const routes = [
  { path: "default", loadComponent: () => import("./whole.component") },
  { path: "named", loadComponent: () => import("./named.component").then((m) => m.Named) },
  ...Array.from({ length: 600 }, (_, index) => ({ path: "page" + index })),
];"#,
        ),
        (
            "src/app/whole.component.ts",
            "export default class Whole {}\n",
        ),
        (
            "src/app/named.component.ts",
            "// 가\nexport class Named {}\n",
        ),
    ]);
    let (model, _) = extract(project.path(), probe_budget())
        .expect("a map")
        .expect("a router");
    assert_eq!(model.screens.len(), 602);
    let component = |route: &str| {
        let mut screens = model.screens.iter();
        let screen = screens.find(|screen| screen.route.as_deref() == Some(route));
        let screen = screen.expect("screen");
        let at = &screen.location;
        (screen.component.as_str(), at.line, at.column, at.start)
    };
    let whole = "src/app/whole.component.ts#whole.component";
    assert_eq!(component("/default"), (whole, 1, 1, 0));
    // The Korean letter has three bytes.
    let named = "src/app/named.component.ts#Named";
    assert_eq!(component("/named"), (named, 2, 1, 7));
}

#[test]
fn only_a_route_with_a_pattern_has_a_matcher() {
    let project = project(&[
        (
            "package.json",
            r#"{"devDependencies":{"@sveltejs/kit":"3"}}"#,
        ),
        ("src/routes/+page.svelte", "<main></main>"),
        (
            ".svelte-kit/output/server/manifest.js",
            r#"export const manifest = { routes: [
  { id: "/", page: { leaf: 1 } },
  { id: "/[id]", pattern: /^\/([^/]+?)$/, params: [{ name: "id" }], page: { leaf: 2 } },
] };"#,
        ),
    ]);
    let (model, discovery) = extract(project.path(), probe_budget())
        .expect("a map")
        .expect("a route table");
    assert_eq!(model.screens.len(), 2);
    let matcher =
        json!({"regex":r"^\/([^/]+?)$","flags":"","params":[{"name":"id"}],"page":"/[id]"});
    assert_eq!(discovery["routeMatchers"], json!({"/[id]":matcher}));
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

/// Records the paths it was asked to capture.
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

/// Two routes, one route with a parameter, a link, an opaque navigation and a redirect.
fn navigation_model() -> Value {
    json!({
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
    })
}

#[test]
fn capture_mode_exercises_all_concrete_inventory_routes_and_attaches_navigation_evidence() {
    let dir = tempfile::tempdir().expect("tempdir");
    let app = dir.path().join("app");
    let out = dir.path().join("out");
    fs::create_dir_all(&app).expect("app dir");
    fs::create_dir_all(&out).expect("out dir");
    let model = SourceModel::from_json(&navigation_model().to_string()).expect("valid model");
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
