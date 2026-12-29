//! The bounded evaluation of a route module.

use super::{map_project, successful_model};
use serde_json::Value;
use std::fs;
use std::path::Path;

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

/// A project whose route file has a guard. The packages stand in for those of Angular: npm has
/// them partially compiled, so `@angular/core` needs the compiler while it is imported.
fn guarded_project(project: &Path, has_compiler: bool, routes: &str) {
    let write = |path: &str, text: &str| {
        let path = project.join(path);
        fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        fs::write(path, text).expect("file");
    };
    write(
        "package.json",
        r#"{"private":true,"type":"module","dependencies":{"@angular/router":"0.0.0"}}"#,
    );
    let package = r#"{"type":"module","version":"0.0.0","exports":{".":"./index.js"}}"#;
    write("node_modules/@angular/core/package.json", package);
    write(
        "node_modules/@angular/core/index.js",
        "if (!globalThis.ng?.compiler) throw new Error(\"needs the JIT compiler\");\n\
         export const inject = (token) => token;\n",
    );
    if has_compiler {
        write("node_modules/@angular/compiler/package.json", package);
        write(
            "node_modules/@angular/compiler/index.js",
            "globalThis.ng = { compiler: true };\n",
        );
    }
    write(
        "src/app/app.config.ts",
        "import { routes } from \"./app.routes\";\n\
         declare function provideRouter(input: unknown): unknown;\n\
         export const appConfig = { providers: [provideRouter(routes)] };\n",
    );
    write("src/app/app.routes.ts", routes);
    write(
        "src/app/profile/profile.routes.ts",
        "import { ProfileComponent } from \"./profile.component\";\n\
         const routes = [{ path: \":name\", component: ProfileComponent }];\n\
         export default routes;\n",
    );
    write(
        "src/app/profile/profile.component.ts",
        "import { inject } from \"@angular/core\";\n\
         export class ProfileComponent { user = inject(\"user\"); }\n",
    );
    write(
        "src/app/home.component.ts",
        "export class HomeComponent {}\n",
    );
}

fn guarded_fixture() -> tempfile::TempDir {
    let parent =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/framework-route-inventory-tests");
    fs::create_dir_all(&parent).expect("fixture parent");
    tempfile::Builder::new()
        .prefix("guarded-")
        .tempdir_in(parent)
        .expect("fixture directory")
}

#[test]
fn routes_with_injected_guards_load_after_the_compiler_of_the_project() {
    let fixture = guarded_fixture();
    let routes = r#"import { inject } from "@angular/core";
const home = () => import("./home.component").then((m) => m.HomeComponent);
export const routes = [
  { path: "settings", loadComponent: home, canActivate: [() => inject("user")] },
  { path: "profile", loadChildren: () => import("./profile/profile.routes") },
];
"#;
    guarded_project(fixture.path(), true, routes);
    let (_, model, _) = successful_model(fixture.path());
    let mut found: Vec<_> = (model.screens.iter())
        .filter_map(|screen| screen.route.as_deref().or(screen.route_template.as_deref()))
        .collect();
    found.sort_unstable();
    assert_eq!(found, ["/profile/:name", "/settings"]);

    fs::remove_dir_all(fixture.path().join("node_modules/@angular/compiler")).expect("removed");
    let reason = failure_reason(fixture.path());
    let named = "@angular/compiler is not installed in the project: ";
    assert!(reason.contains(named), "{reason}");
}

#[test]
fn one_route_that_needs_a_missing_compiler_leaves_the_others() {
    let fixture = guarded_fixture();
    let routes = r#"const home = () => import("./home.component").then((m) => m.HomeComponent);
export const routes = [
  { path: "home", loadComponent: home },
  { path: "profile", loadChildren: () => import("./profile/profile.routes") },
];
"#;
    guarded_project(fixture.path(), false, routes);
    let (_, model, _) = successful_model(fixture.path());
    let home = (model.screens.iter()).find(|screen| screen.route.as_deref() == Some("/home"));
    let home = home.expect("a route that needs no compiler");
    assert_eq!(home.component, "src/app/home.component.ts#HomeComponent");
    let unresolved: Vec<_> = (model.diagnostics.iter())
        .filter(|diagnostic| diagnostic.code == "unresolved-route")
        .collect();
    assert_eq!(unresolved.len(), 1, "{unresolved:?}");
    assert!(unresolved[0].message.starts_with("/profile: "));
    let named = "@angular/compiler is not installed in the project: ";
    assert!(unresolved[0].message.contains(named), "{unresolved:?}");
}

/// The place of its import makes a file a route file, however it exports the routes.
#[test]
fn lazy_route_files_are_followed_in_every_form_of_export() {
    const LIST: &str = r#"[{ path: ":id", loadComponent: () => import("./page.component") }]"#;
    let forms = [
        ("inline", format!("export default {LIST};"), ""),
        (
            "satisfies",
            format!("export default {LIST} satisfies Routes;"),
            "",
        ),
        ("as", format!("export default {LIST} as Routes;"), ""),
        (
            "other-name",
            format!("const pages: Routes = {LIST};\nexport default pages;"),
            "",
        ),
        (
            "named",
            format!("export const routes: Routes = {LIST};"),
            ".then((m) => m.routes)",
        ),
        (
            "named-otherwise",
            format!("export const adminRoutes: Routes = {LIST};"),
            ".then((m) => m.adminRoutes)",
        ),
    ];
    let fixture = guarded_fixture();
    let app = fixture.path().join("src/app");
    let mut routes = String::from(
        "const shared = () => import(\"./shared/shared.routes\");\nexport const routes = [\n",
    );
    for (name, _, then) in &forms {
        routes += &format!(
            "  {{ path: \"{name}\", loadChildren: () => import(\"./{name}/{name}.routes\"){then} }},\n"
        );
    }
    routes += r#"  { path: "waits", loadChildren: async () => { const m = await import("./inline/inline.routes"); return m.default; } },
  { path: "shared", loadChildren: shared },
  { path: "page", loadComponent: () => import("./page.component") },
  { path: "module", loadChildren: () => import("./admin.module").then((m) => m.AdminModule) },
];
"#;
    guarded_project(fixture.path(), true, &routes);
    let shared = ("shared", format!("export default {LIST};"), "");
    for (name, text, _) in forms.iter().chain([&shared]) {
        let folder = app.join(name);
        fs::create_dir_all(&folder).expect("folder");
        let text = format!("type Routes = unknown[];\n{text}\n");
        fs::write(folder.join(format!("{name}.routes.ts")), text).expect("routes");
        fs::write(
            folder.join("page.component.ts"),
            "export default class Page {}\n",
        )
        .expect("page");
    }
    // A lazy component stays an import. Neither file would load.
    let broken = "import \"a-package-that-is-not-installed\";\n";
    let page = format!("{broken}export default class Page {{}}\n");
    fs::write(app.join("page.component.ts"), page).expect("page");
    let module = format!("{broken}@NgModule({{}})\nexport class AdminModule {{}}\n");
    fs::write(app.join("admin.module.ts"), module).expect("module");

    let (_, model, _) = successful_model(fixture.path());
    let found: std::collections::BTreeMap<_, _> = (model.screens.iter())
        .filter_map(|screen| {
            let address = screen
                .route
                .as_deref()
                .or(screen.route_template.as_deref())?;
            Some((address.to_owned(), screen.component.as_str()))
        })
        .collect();
    let file_of = |address: &str| found.get(address).and_then(|id| id.split('#').next());
    for (name, _, _) in forms.iter().chain([&shared]) {
        let file = format!("src/app/{name}/page.component.ts");
        assert_eq!(
            file_of(&format!("/{name}/:id")),
            Some(file.as_str()),
            "{found:?}"
        );
    }
    assert_eq!(
        file_of("/waits/:id"),
        Some("src/app/inline/page.component.ts")
    );
    assert_eq!(file_of("/page"), Some("src/app/page.component.ts"));
    // The route with a module is in the map, with its reason.
    assert_eq!(file_of("/module"), Some("unresolved-route:/module"));
    let unresolved: Vec<_> = (model.diagnostics.iter())
        .filter(|diagnostic| diagnostic.code == "unresolved-route")
        .map(|diagnostic| diagnostic.message.as_str())
        .collect();
    let reason =
        "/module: the route loads an NgModule, and dui does not read the routes of an NgModule";
    assert_eq!(unresolved, [reason]);
    assert_eq!(found.len(), forms.len() + 4, "{found:?}");
}
