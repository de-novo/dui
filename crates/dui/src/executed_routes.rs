//! Execution-assisted React Router discovery for the browserless source map.
//!
//! Static extraction remains the fallback. This shell code builds the already declared router
//! module graph with the project's own build tool through its public API, executes the temporary
//! artifact in the existing confined worker, and converts only the resulting route-table evidence
//! into source-model data.

mod candidates;
mod components;
mod locations;
mod merge;
mod probe;
pub(crate) use probe::bridge as route_bridge;
pub(crate) use probe::build::{SCAN as SCAN_INPUTS, scan as scan_inputs};
mod route_paths;
mod route_table;
mod shape;
pub(crate) use shape::{Shapes, shape, shapes};
#[cfg(test)]
pub(crate) mod test_support;

use candidates::{names_a_router, reachable_router_candidates, router_candidates};
use dui_core::source_model as sm;
use merge::merge_executed_routes;
use probe::{execute_probe, generated::Generated};
use serde_json::{Value, json};
use std::path::Path;

/// Whether a save of `file` can change how long the router takes or what it answers, so that a run
/// that ended at a limit is worth another try. A module or a style sheet of the app is one of
/// many that the build reads, and the next run takes as long.
pub(crate) fn can_help_a_slow_router(
    source_root: &Path,
    model: &sm::SourceModel,
    file: &str,
) -> bool {
    let is_of_the_app = model.files.iter().any(|known| {
        known.path == file && matches!(known.language, sm::Language::Typescript | sm::Language::Css)
    });
    if !is_of_the_app || file.contains(".config.") {
        return true;
    }
    // A file that is gone no longer costs anything.
    std::fs::read_to_string(source_root.join(file)).map_or(true, |src| names_a_router(&src))
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ExecutedRouteReport {
    pub attempted: bool,
    pub executed: bool,
    pub reason: Option<String>,
    /// The router did not fail. A limit of dui ended it.
    pub hit_limit: bool,
    pub screens: usize,
    pub unresolved: usize,
    pub redirects: usize,
    /// The patterns of the routes that are no screen of the map.
    pub others: Vec<String>,
    pub parameter_inputs: Vec<Value>,
    pub capture_summaries: Vec<Value>,
    pub session_input_provenance: Vec<(String, String)>,
}

/// Replace static React Router screens with executed route-table evidence when the probe is
/// available. Failure leaves the already extracted static model untouched.
pub(crate) fn apply(
    project: &Path,
    source_root: &Path,
    entry: &Path,
    model: &mut sm::SourceModel,
) -> ExecutedRouteReport {
    let candidates = reachable_router_candidates(
        source_root,
        entry,
        model,
        router_candidates(source_root, model),
    );
    if candidates.is_empty() {
        return ExecutedRouteReport::default();
    }
    let mut report = ExecutedRouteReport {
        attempted: true,
        ..ExecutedRouteReport::default()
    };
    let mut generated = Vec::new();
    let merged = execute_probe(
        project,
        source_root,
        entry,
        model,
        &candidates,
        &mut generated,
    )
    .and_then(|probe| {
        let merged = merge_executed_routes(&probe, model, source_root)?;
        Ok((probe, merged))
    });
    match merged {
        Ok((probe, merged)) => {
            report.executed = true;
            report.screens = merged.screens;
            report.unresolved = merged.unresolved;
            report.redirects = merged.redirects;
            report.others = merged.others;
            report.parameter_inputs = parameter_inputs(&probe);
            report.capture_summaries = capture_summaries(&probe);
            report.session_input_provenance = session_input_provenance(&probe);
            let unseen = generated_sources(&generated, false);
            if !unseen.is_empty() {
                model.diagnostics.push(sm::Diagnostic {
                    code: "unsupported-dynamic-route-generator".into(),
                    message: format!(
                        "Routes from {unseen} can be missing: no source imports it by name, and `import.meta.glob` does not find it. {ONLY_THE_BUILD}"
                    ),
                    location: None,
                });
            }
        }
        Err(reason) => {
            let is_limit = dui_render_browserless::budget::resource_limit_of(&reason).is_some();
            let missing = generated_sources(&generated, true);
            let reason = if missing.is_empty() || is_limit {
                reason
            } else {
                format!("missing generated source: {missing}. {ONLY_THE_BUILD} ({reason})")
            };
            model.diagnostics.push(sm::Diagnostic {
                code: "route-execution-unavailable".into(),
                message: format!("Using static route discovery: {reason}"),
                location: None,
            });
            report.reason = Some(reason);
            report.hit_limit = is_limit;
        }
    }
    report
}

const ONLY_THE_BUILD: &str = "Only the project's build writes it, and dui writes nothing into the project. Run the project's build or development server once, then map again.";

fn generated_sources(generated: &[Generated], is_imported: bool) -> String {
    let chosen = generated
        .iter()
        .filter(|one| one.is_imported == is_imported);
    let paths: Vec<_> = chosen.map(|one| one.path.as_str()).collect();
    paths.join(", ")
}

/// The navigations that needed an invented route parameter value.
fn parameter_inputs(probe: &Value) -> Vec<Value> {
    probe
        .pointer("/result/exploration/navigations")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|navigation| navigation.get("parameterValue").is_some())
        .cloned()
        .collect()
}

fn capture_summaries(probe: &Value) -> Vec<Value> {
    probe
        .pointer("/result/captures")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|capture| {
            let mut paths = Vec::new();
            for route in capture
                .get("routes")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                collect_paths(route, &mut paths);
            }
            json!({
                "factory": capture.get("factory").cloned().unwrap_or(Value::Null),
                "base": capture.get("base").cloned().unwrap_or(Value::Null),
                "paths": paths,
            })
        })
        .collect()
}

fn collect_paths<'a>(route: &'a Value, paths: &mut Vec<&'a str>) {
    paths.extend(route.get("path").and_then(Value::as_str));
    for child in route
        .get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        collect_paths(child, paths);
    }
}

fn session_input_provenance(probe: &Value) -> Vec<(String, String)> {
    probe
        .pointer("/result/mockSessionInputs/provenance")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_owned())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{
        apply,
        test_support::{write_named_router_fixture, write_router_fixture},
    };
    use dui_core::source_model as sm;
    use std::path::Path;

    #[test]
    fn executed_route_table_resolves_helpers_wrappers_lazy_and_redirects() {
        let dir = tempfile::tempdir().expect("fixture");
        if !write_router_fixture(dir.path(), true) {
            eprintln!("skipping executed route test: repository Vite dependency is not installed");
            return;
        }
        let mut model = dui_lang_typescript::extract(dir.path(), Path::new("src/main.tsx"))
            .expect("static extraction");
        let report = apply(
            dir.path(),
            dir.path(),
            Path::new("src/main.tsx"),
            &mut model,
        );
        assert!(report.executed, "execution failed: {:?}", report.reason);
        assert_eq!(
            report.unresolved, 1,
            "diagnostics: {:#?}",
            model.diagnostics
        );
        assert_eq!(report.redirects, 1);
        sm::validate(&model).expect("executed source model remains valid");
        let mut routes: Vec<_> = model
            .screens
            .iter()
            .filter_map(|screen| screen.route.as_deref())
            .collect();
        routes.sort_unstable();
        assert_eq!(
            routes,
            vec![
                "/",
                "/broken-lazy",
                "/direct-component",
                "/guarded",
                "/lazy",
                "/lazy/panel",
                "/legacy",
                "/orders",
                "/react-lazy"
            ]
        );
        let screen = |route: &str| {
            model
                .screens
                .iter()
                .find(|screen| screen.route.as_deref() == Some(route))
                .expect(route)
        };
        assert_eq!(screen("/orders").component, "src/pages/Orders.tsx#Orders");
        assert_eq!(
            screen("/orders").layout_chain,
            vec!["src/pages/Shell.tsx#Shell"]
        );
        assert_eq!(
            screen("/guarded").component,
            "src/pages/Guarded.tsx#Guarded"
        );
        assert_eq!(
            screen("/guarded").layout_chain,
            vec![
                "src/pages/Shell.tsx#Shell",
                "src/pages/SessionGate.tsx#SessionGate"
            ]
        );
        assert_eq!(
            screen("/lazy").component,
            "src/pages/LazyPanel.tsx#LazyPanel"
        );
        assert_eq!(
            screen("/lazy/panel").component,
            "src/pages/LazyChild.tsx#LazyChild"
        );
        assert_eq!(
            screen("/lazy/panel").layout_chain,
            vec![
                "src/pages/Shell.tsx#Shell",
                "src/pages/LazyPanel.tsx#LazyPanel"
            ]
        );
        assert_eq!(
            screen("/react-lazy").component,
            "src/pages/Reports.tsx#Reports"
        );
        assert_eq!(
            screen("/direct-component").component,
            "src/pages/Orders.tsx#Orders"
        );
        assert!(
            !model
                .components
                .iter()
                .any(|component| component.id.starts_with("executed-route:")),
            "executed discovery must not synthesize route composition components"
        );
        let broken = screen("/broken-lazy");
        assert!(broken.name.contains("unresolved"));
        let broken_component = model
            .component(&broken.component)
            .expect("broken route component");
        assert!(matches!(broken_component.root, sm::Node::Placeholder(_)));
        assert_eq!(screen("/legacy").component, "src/pages/Legacy.tsx#Legacy");
        assert!(
            model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "redirect-route"
                    && diagnostic.message == "/old-orders redirects to /orders")
        );
        assert!(
            model
                .screens
                .iter()
                .all(|screen| screen.route.as_deref() != Some("/old-orders")),
            "a declared redirect is not a screen"
        );
        assert_eq!(
            sm::resolve_redirect(&model, "/old-orders"),
            sm::RedirectResolution::Screen {
                chain: vec!["/old-orders".into(), "/orders".into()],
                screen: "route:/orders".into(),
            }
        );
        sm::validate(&model).expect("redirect edges validate");
    }

    type Files = std::collections::BTreeMap<std::path::PathBuf, (Vec<u8>, std::time::SystemTime)>;

    /// Every file below `root` with its content and the time of its last change.
    fn files(root: &Path) -> Files {
        let mut found = std::collections::BTreeMap::new();
        let mut folders = vec![root.to_path_buf()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).expect("folder") {
                let path = entry.expect("entry").path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let content = std::fs::read(&path).expect("file");
                    let changed = std::fs::metadata(&path).and_then(|facts| facts.modified());
                    found.insert(path, (content, changed.expect("time")));
                }
            }
        }
        found
    }

    /// Tailwind CSS 3 finds its configuration in the working directory. Other plugins write
    /// files there.
    #[test]
    fn two_router_runs_work_in_the_project_and_change_nothing_there() {
        let dir = tempfile::tempdir().expect("fixture");
        if !write_router_fixture(dir.path(), true) {
            eprintln!("skipping router build test: repository Vite dependency is not installed");
            return;
        }
        std::fs::write(dir.path().join("brand.txt"), "teal").expect("input");
        std::fs::write(
            dir.path().join("vite.config.mjs"),
            r#"import fs, { existsSync, readFileSync, writeFileSync } from "node:fs";
import { appendFile, mkdir, rename, writeFile } from "node:fs/promises";
import { execFileSync } from "node:child_process";
import { register } from "node:module";
import { join } from "node:path";
import { Worker } from "node:worker_threads";
const expect = (what, right) => { if (!right) throw Error(`the plugin did not find ${what}`); };
export default { plugins: [{
  name: "writes-beside-the-sources",
  async configResolved({ root }) {
    expect("its input in the working directory", readFileSync("brand.txt", "utf8").startsWith("teal"));
    writeFileSync("report.html", "report");
    expect("its report", readFileSync("report.html", "utf8") === "report");
    await mkdir(join(root, "src/generated"), { recursive: true });
    await writeFile(join(root, "src/generated/types.d.ts.tmp"), "types");
    await rename(join(root, "src/generated/types.d.ts.tmp"), join(root, "src/generated/types.d.ts"));
    expect("its declarations", existsSync("src/generated/types.d.ts"));
    await appendFile("brand.txt", " and more");
    expect("what it added", readFileSync("brand.txt", "utf8").endsWith(" and more"));
    fs.rmSync("src/pages/Legacy.tsx");
    writeFileSync("src/helpers.tsx", readFileSync("helpers.txt"));
    writeFileSync("src/generated/found.ts", "export const found = true;");
    await new Promise((done) => fs.createWriteStream("stream.txt").end("stream", done));
    const code = (name) => `require("fs").writeFileSync("${name}.txt", "${name}")`;
    execFileSync(process.execPath, ["-e", code("child")]);
    await new Promise((done) => new Worker(code("worker"), { eval: true }).on("exit", done));
    expect("the file of its worker", readFileSync("worker.txt", "utf8") === "worker");
    // Node runs the module hooks of a plugin in a thread of its own.
    const hooks = "export const initialize = () => fs.writeFileSync('hooks.txt', 'hooks');";
    register(`data:text/javascript,import fs from "node:fs"; ${hooks}`);
    expect("the file of its hooks", readFileSync("hooks.txt", "utf8") === "hooks");
  },
  buildEnd(error) {
    const ids = [...this.getModuleIds()];
    if (!error) expect("src/helpers.tsx in the build", ids.some((id) => id.endsWith("src/helpers.tsx")));
  },
}] };
"#,
        )
        .expect("config");
        // Only the build writes this source, which the router imports.
        let helpers = dir.path().join("src/helpers.tsx");
        std::fs::rename(&helpers, dir.path().join("helpers.txt")).expect("generated source");
        let before = files(dir.path());
        // The viewer runs the router again after each save. A change here would start it again.
        for run in ["first", "second"] {
            let mut model = dui_lang_typescript::extract(dir.path(), Path::new("src/main.tsx"))
                .expect("static extraction");
            let report = apply(
                dir.path(),
                dir.path(),
                Path::new("src/main.tsx"),
                &mut model,
            );
            assert!(report.executed, "{run} run failed: {:?}", report.reason);
            assert!(report.screens > 1, "{run}: {report:?}");
            let note = "Routes from src/generated/found.ts can be missing";
            let mut notes = model.diagnostics.iter();
            assert!(notes.any(|one| one.message.starts_with(note)), "{run}");
            assert!(
                files(dir.path()) == before,
                "the {run} run changed the project: {:?}",
                files(dir.path()).keys()
            );
        }
    }

    /// The routes of the fixture in `root`, which has to execute, each with its component.
    fn executed_routes(root: &Path) -> Vec<String> {
        let entry = Path::new("src/main.tsx");
        let mut model = dui_lang_typescript::extract(root, entry).expect("static extraction");
        let report = apply(root, root, entry, &mut model);
        assert!(report.executed, "execution failed: {:?}", report.reason);
        let screens = model.screens.into_iter();
        let mut routes: Vec<_> = screens
            .filter_map(|screen| Some(format!("{} {:?}", screen.route?, screen.component)))
            .collect();
        routes.sort_unstable();
        routes
    }

    /// With pnpm a project can import only what it lists.
    #[test]
    fn a_router_behind_the_package_that_the_project_lists_is_found() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        if !write_router_fixture(root, true) {
            eprintln!("skipping router build test: repository Vite dependency is not installed");
            return;
        }
        let expected = executed_routes(root);
        let listed = root.join("node_modules/react-router-dom");
        std::fs::create_dir_all(listed.join("node_modules")).expect("package");
        std::fs::rename(
            root.join("node_modules/react-router"),
            listed.join("node_modules/react-router"),
        )
        .expect("hidden router");
        let package = r#"{"name":"react-router-dom","type":"module","exports":"./index.mjs"}"#;
        std::fs::write(listed.join("package.json"), package).expect("manifest");
        std::fs::write(listed.join("index.mjs"), "export * from 'react-router';").expect("entry");
        for file in ["src/main.tsx", "src/router.tsx"] {
            let source = std::fs::read_to_string(root.join(file)).expect("source");
            let source = source.replace("\"react-router\"", "\"react-router-dom\"");
            std::fs::write(root.join(file), source).expect("source");
        }
        assert_eq!(executed_routes(root), expected);
    }

    /// The build for the routes has no page and no other output of the application.
    #[test]
    fn output_steps_of_the_projects_plugins_do_not_run_and_their_modules_stay() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        if !write_router_fixture(root, true) {
            eprintln!("skipping router build test: repository Vite dependency is not installed");
            return;
        }
        let expected = executed_routes(root);
        let router = root.join("src/router.tsx");
        let source = std::fs::read_to_string(&router).expect("router");
        let source = source.replace("\"./helpers\"", "\"virtual:helpers\"");
        std::fs::write(router, source).expect("router");
        std::fs::remove_file(root.join("src/helpers.tsx")).expect("helpers");
        std::fs::write(
            root.join("vite.config.mjs"),
            r#"const missing = (name) => () => { throw Error(`${name} requires the built index.html`); };
class OnItsClass {
  name = "on-its-class";
  closeBundle() { missing("closeBundle of a class")(); }
}
export default {
  plugins: [
    { name: "service-worker", generateBundle: { order: "post", handler: missing("generateBundle") } },
    [Promise.resolve([{ name: "report", writeBundle: missing("writeBundle") }]), false],
    { name: "closes", closeBundle: missing("closeBundle") },
    new OnItsClass(),
    {
      name: "own-module",
      resolveId: (id) => id === "virtual:helpers" ? "\0virtual:helpers" : null,
      load: (id) => id === "\0virtual:helpers"
        ? "export const routeElement = (element) => element;" : null,
    },
  ],
  build: { rollupOptions: { plugins: [{ name: "late", closeBundle: missing("a late closeBundle") }] } },
};
"#,
        )
        .expect("config");
        assert_eq!(executed_routes(root), expected);
    }

    /// A plugin can build a file of the project that never runs in the page, such as a service
    /// worker. The lazy routes are read after all files.
    #[test]
    fn a_file_that_cannot_run_in_the_page_keeps_the_lazy_routes() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        if !write_router_fixture(root, true) {
            eprintln!("skipping router build test: repository Vite dependency is not installed");
            return;
        }
        let expected = executed_routes(root);
        std::fs::write(
            root.join("src/worker.ts"),
            "export const cache = caches.of.the.worker;\n",
        )
        .expect("worker");
        std::fs::write(
            root.join("vite.config.mjs"),
            r#"export default { plugins: [{
  name: "service-worker",
  buildStart() {
    this.emitFile({ type: "chunk", id: "./src/worker.ts", fileName: "worker.js" });
  },
}] };
"#,
        )
        .expect("config");
        assert_eq!(executed_routes(root), expected);
    }

    /// React renders after the modules have run, and only then does the component of a router give
    /// its routes.
    #[test]
    fn a_router_that_renders_later_loads_its_lazy_pages() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        if !write_router_fixture(root, true) {
            eprintln!("skipping router build test: repository Vite dependency is not installed");
            return;
        }
        let write = |file: &str, text: &str| std::fs::write(root.join(file), text).expect("source");
        let client = "node_modules/react-dom/client.mjs";
        let at_once = std::fs::read_to_string(root.join(client)).expect("client");
        let later = at_once.replace("      render();", "      setTimeout(render, 5);");
        assert_ne!(later, at_once);
        write(client, &later);
        write(
            "src/main.tsx",
            r#"import { createRoot } from "react-dom/client";
import App from "./App";
createRoot(document.getElementById("root")!).render(<App />);
"#,
        );
        write(
            "src/App.tsx",
            r#"import { lazy } from "react";
import { BrowserRouter, Route, Routes } from "react-router";
const Live = lazy(() => import("./Live"));
const Review = lazy(() => import("./Review"));
const Guard = () => <p>Sign in first</p>;
export default function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route element={<Guard />}>
          <Route index element={<Live />} />
          <Route path="/review" element={<Review />} />
        </Route>
      </Routes>
    </BrowserRouter>
  );
}
"#,
        );
        for page in ["Live", "Review"] {
            let text = format!("export default function {page}() {{ return <h1>{page}</h1>; }}");
            write(&format!("src/{page}.tsx"), &text);
        }
        let entry = Path::new("src/main.tsx");
        let mut model = dui_lang_typescript::extract(root, entry).expect("static extraction");
        let report = apply(root, root, entry, &mut model);
        assert!(report.executed, "execution failed: {:?}", report.reason);
        let mut found: Vec<_> = (model.screens.iter())
            .filter_map(|screen| Some((screen.route.as_deref()?, screen.component.as_str())))
            .collect();
        found.sort_unstable();
        let expected = [
            ("/", "src/Live.tsx#Live"),
            ("/review", "src/Review.tsx#Review"),
        ];
        assert_eq!(found, expected, "diagnostics: {:#?}", model.diagnostics);
    }

    /// A compiler among the plugins can take most of the time of a build. The file list of the first
    /// build is all that the second one adds.
    #[test]
    fn the_second_build_converts_no_file_again() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        if !write_router_fixture(root, true) {
            eprintln!("skipping router build test: repository Vite dependency is not installed");
            return;
        }
        let expected = executed_routes(root);
        std::fs::write(
            root.join("vite.config.mjs"),
            r#"import { Worker } from "node:worker_threads";
const converted = globalThis.converted ??= new Set();
const notes = new Map();
export default { plugins: [
  {
    name: "slow-compiler",
    enforce: "pre",
    // Its last step would stop this thread.
    buildStart() { this.worker = new Worker("setInterval(() => {}, 1000)", { eval: true }); },
    closeBundle() { this.worker.terminate(); },
    transform: { filter: { id: /[/]src[/]/ }, async handler(code, id) {
      if (converted.has(id)) throw Error(`${id} was converted again`);
      converted.add(id);
      return { code: `${code}\n;`, map: null };
    } },
  },
  {
    name: "notes-what-it-loads",
    enforce: "pre",
    transform(code, id) {
      if (!id.endsWith("/src/router.tsx")) return null;
      notes.set("note", "export const note = true;");
      return `import "virtual:note";\n${code}`;
    },
    resolveId: (id) => id === "virtual:note" ? "\0virtual:note" : null,
    load(id) {
      if (id !== "\0virtual:note") return null;
      if (!notes.has("note")) throw Error("the note is missing");
      return notes.get("note");
    },
  },
] };
"#,
        )
        .expect("config");
        assert_eq!(executed_routes(root), expected);
    }

    #[test]
    fn a_map_without_routes_names_the_source_that_only_the_build_writes() {
        let dir = tempfile::tempdir().expect("fixture");
        if !write_router_fixture(dir.path(), true) {
            eprintln!("skipping router build test: repository Vite dependency is not installed");
            return;
        }
        std::fs::remove_file(dir.path().join("src/helpers.tsx")).expect("generated source");
        std::fs::write(
            dir.path().join("vite.config.mjs"),
            r#"import { writeFileSync } from "node:fs";
export default { plugins: [{ name: "generates", buildStart() {
  writeFileSync("src/helpers.tsx", "export {};");
  writeFileSync("src/other.ts", "export {};");
} }] };
"#,
        )
        .expect("config");
        let mut model = dui_lang_typescript::extract(dir.path(), Path::new("src/main.tsx"))
            .expect("static extraction");
        let report = apply(
            dir.path(),
            dir.path(),
            Path::new("src/main.tsx"),
            &mut model,
        );
        assert!(!report.executed, "{report:?}");
        let reason = report.reason.expect("reason");
        let expected = "missing generated source: src/helpers.tsx. ";
        assert!(reason.starts_with(expected), "{reason}");
        assert!(!dir.path().join("src/helpers.tsx").exists());
    }

    #[test]
    fn runtime_registered_routes_are_enumerated_with_mock_inputs_and_unsupported_reasons() {
        let dir = tempfile::tempdir().expect("fixture");
        if !write_named_router_fixture(dir.path(), "react-router-runtime", true) {
            eprintln!("skipping runtime route test: repository Vite dependency is not installed");
            return;
        }
        let mut model = dui_lang_typescript::extract(dir.path(), Path::new("src/main.tsx"))
            .expect("static extraction");
        let report = apply(
            dir.path(),
            dir.path(),
            Path::new("src/main.tsx"),
            &mut model,
        );
        assert!(report.executed, "execution failed: {:?}", report.reason);
        sm::validate(&model).expect("executed source model remains valid");
        let mut concrete: Vec<_> = model
            .screens
            .iter()
            .filter_map(|screen| screen.route.as_deref())
            .collect();
        concrete.sort_unstable();
        assert_eq!(
            concrete,
            vec!["/orders", "/orders/create", "/reviews", "/segments"]
        );
        let mut templates: Vec<_> = model
            .screens
            .iter()
            .filter_map(|screen| screen.route_template.as_deref())
            .collect();
        templates.sort_unstable();
        assert_eq!(templates, vec!["/orders/:id", "/orders/:id/edit"]);
        assert!(
            model.diagnostics.iter().any(|diagnostic| {
                diagnostic.code == "unsupported-dynamic-route-generator"
                    && diagnostic
                        .message
                        .contains("route path is not enumerable as a string")
            }),
            "missing unsupported dynamic generator diagnostic: {:#?}",
            model.diagnostics
        );
        let screen = |route: &str| {
            model
                .screens
                .iter()
                .find(|screen| {
                    screen.route.as_deref() == Some(route)
                        || screen.route_template.as_deref() == Some(route)
                })
                .expect(route)
        };
        assert_eq!(
            screen("/orders").component,
            "src/pages/OrderList.tsx#OrderList"
        );
        assert_eq!(
            screen("/orders/:id").component,
            "src/pages/OrderDetail.tsx#OrderDetail"
        );
    }

    #[test]
    fn execution_failure_preserves_static_route_fallback() {
        let dir = tempfile::tempdir().expect("fixture");
        assert!(write_router_fixture(dir.path(), false));
        let mut model = dui_lang_typescript::extract(dir.path(), Path::new("src/main.tsx"))
            .expect("static extraction");
        let before = model.screens.clone();
        let report = apply(
            dir.path(),
            dir.path(),
            Path::new("src/main.tsx"),
            &mut model,
        );
        assert!(report.attempted);
        assert!(!report.executed);
        assert_eq!(model.screens, before);
        assert!(
            model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "route-execution-unavailable")
        );
    }
}
