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
pub(crate) use probe::build::{SCAN as SCAN_INPUTS, scan as scan_inputs};
mod route_paths;
mod route_table;
#[cfg(test)]
mod test_support;

use candidates::{reachable_router_candidates, router_candidates};
use dui_core::source_model as sm;
use merge::merge_executed_routes;
use probe::execute_probe;
use serde_json::{Value, json};
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub(crate) struct ExecutedRouteReport {
    pub attempted: bool,
    pub executed: bool,
    pub reason: Option<String>,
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
    let merged = execute_probe(project, source_root, entry, model, &candidates).and_then(|probe| {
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
        }
        Err(reason) => {
            model.diagnostics.push(sm::Diagnostic {
                code: "route-execution-unavailable".into(),
                message: format!("Using static route discovery: {reason}"),
                location: None,
            });
            report.reason = Some(reason);
        }
    }
    report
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

    /// Every file below `root` with its content.
    fn files(root: &Path) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
        let mut found = std::collections::BTreeMap::new();
        let mut folders = vec![root.to_path_buf()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).expect("folder") {
                let path = entry.expect("entry").path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let content = std::fs::read(&path).expect("file");
                    found.insert(path, content);
                }
            }
        }
        found
    }

    /// Tailwind CSS 3 finds its configuration in the working directory. Other plugins write
    /// files there.
    #[test]
    fn the_router_build_works_in_the_project_and_leaves_nothing_there() {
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
import { join } from "node:path";
import { Worker } from "node:worker_threads";
const expect = (what, right) => { if (!right) throw Error(`the plugin did not find ${what}`); };
export default { plugins: [{
  name: "writes-beside-the-sources",
  async configResolved({ root }) {
    expect("its input in the working directory", readFileSync("brand.txt", "utf8") === "teal");
    writeFileSync("report.html", "report");
    expect("its report", readFileSync("report.html", "utf8") === "report");
    await mkdir(join(root, "src/generated"), { recursive: true });
    await writeFile(join(root, "src/generated/types.d.ts.tmp"), "types");
    await rename(join(root, "src/generated/types.d.ts.tmp"), join(root, "src/generated/types.d.ts"));
    expect("its declarations", existsSync("src/generated/types.d.ts"));
    await appendFile("brand.txt", " and more");
    expect("what it added", readFileSync("brand.txt", "utf8") === "teal and more");
    fs.rmSync("src/main.tsx");
    await new Promise((done) => fs.createWriteStream("stream.txt").end("stream", done));
    const code = (name) => `require("fs").writeFileSync("${name}.txt", "${name}")`;
    execFileSync(process.execPath, ["-e", code("child")]);
    await new Promise((done) => new Worker(code("worker"), { eval: true }).on("exit", done));
    expect("the file of its worker", readFileSync("worker.txt", "utf8") === "worker");
  },
}] };
"#,
        )
        .expect("config");
        let before = files(dir.path());
        let mut model = dui_lang_typescript::extract(dir.path(), Path::new("src/main.tsx"))
            .expect("static extraction");
        let report = apply(
            dir.path(),
            dir.path(),
            Path::new("src/main.tsx"),
            &mut model,
        );
        assert!(report.executed, "execution failed: {:?}", report.reason);
        assert!(report.screens > 1, "{report:?}");
        assert!(
            files(dir.path()) == before,
            "the build changed the project: {:?}",
            files(dir.path()).keys()
        );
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
