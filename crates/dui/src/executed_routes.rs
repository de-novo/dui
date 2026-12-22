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
mod route_paths;
mod route_table;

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
    match execute_probe(project, source_root, entry, model, &candidates) {
        Ok(probe) => match merge_executed_routes(&probe, model, source_root) {
            Ok((screens, unresolved, redirects)) => {
                report.executed = true;
                report.screens = screens;
                report.unresolved = unresolved;
                report.redirects = redirects;
                report.parameter_inputs = probe
                    .pointer("/result/exploration/navigations")
                    .and_then(Value::as_array)
                    .map(|navigations| {
                        navigations
                            .iter()
                            .filter(|navigation| navigation.get("parameterValue").is_some())
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default();
                report.capture_summaries = probe
                    .pointer("/result/captures")
                    .and_then(Value::as_array)
                    .map(|captures| {
                        captures
                            .iter()
                            .map(|capture| {
                                let mut paths = Vec::new();
                                fn scan(route: &Value, paths: &mut Vec<String>) {
                                    if let Some(path) = route.get("path").and_then(Value::as_str) {
                                        paths.push(path.to_owned());
                                    }
                                    if let Some(children) = route.get("children").and_then(Value::as_array) {
                                        for child in children {
                                            scan(child, paths);
                                        }
                                    }
                                }
                                for route in capture
                                    .get("routes")
                                    .and_then(Value::as_array)
                                    .cloned()
                                    .unwrap_or_default()
                                {
                                    scan(&route, &mut paths);
                                }
                                json!({
                                    "factory":capture.get("factory").cloned().unwrap_or(Value::Null),
                                    "base":capture.get("base").cloned().unwrap_or(Value::Null),
                                    "paths":paths,
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                report.session_input_provenance = probe
                    .pointer("/result/mockSessionInputs/provenance")
                    .and_then(Value::as_object)
                    .map(|provenance| {
                        provenance
                            .iter()
                            .filter_map(|(key, value)| {
                                value.as_str().map(|value| (key.clone(), value.to_owned()))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
            }
            Err(reason) => {
                report.reason = Some(reason.clone());
                model.diagnostics.push(sm::Diagnostic {
                    code: "route-execution-unavailable".into(),
                    message: format!("Using static route discovery: {reason}"),
                    location: None,
                });
            }
        },
        Err(reason) => {
            report.reason = Some(reason.clone());
            model.diagnostics.push(sm::Diagnostic {
                code: "route-execution-unavailable".into(),
                message: format!("Using static route discovery: {reason}"),
                location: None,
            });
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::apply;
    use dui_core::source_model as sm;
    use std::{fs, path::Path};

    fn write(root: &Path, path: &str, text: &str) {
        let file = root.join(path);
        fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
        fs::write(file, text).expect(path);
    }

    fn copy_directory(source: &Path, target: &Path) {
        for entry in fs::read_dir(source).expect("read fixture directory") {
            let entry = entry.expect("fixture directory entry");
            let source_path = entry.path();
            let target_path = target.join(entry.file_name());
            if source_path.is_dir() {
                fs::create_dir_all(&target_path).expect("create copied fixture directory");
                copy_directory(&source_path, &target_path);
            } else {
                fs::copy(&source_path, &target_path).expect("copy fixture file");
            }
        }
    }

    fn write_router_fixture(root: &Path, vite_shim: bool) -> bool {
        write_named_router_fixture(root, "react-router-object", vite_shim)
    }

    fn write_named_router_fixture(root: &Path, fixture_name: &str, vite_shim: bool) -> bool {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(fixture_name)
            .canonicalize()
            .expect("react router fixture");
        fs::create_dir_all(root).expect("create fixture copy root");
        copy_directory(&fixture, root);
        write(
            root,
            "node_modules/react/package.json",
            r#"{"name":"react","type":"module","exports":{".":"./index.mjs","./jsx-runtime":"./jsx-runtime.mjs"}}"#,
        );
        write(
            root,
            "node_modules/react/index.mjs",
            r#"
export function lazy(loader) { return { fixtureLazy: true, loader }; }
export function createElement(type, props, ...children) { return { type, props: { ...(props ?? {}), children } }; }
export function createContext(defaultValue) {
  const context = { current: defaultValue };
  context.Provider = function Provider(props) {
    const previous = context.current;
    context.current = props?.value;
    try { return props?.children; } finally { context.current = previous; }
  };
  return context;
}
export function useContext(context) { return context.current; }
const api = { lazy, createElement, createContext, useContext };
export default api;
"#,
        );
        write(
            root,
            "node_modules/react/jsx-runtime.mjs",
            r#"
export const Fragment = Symbol.for('fixture.fragment');
export function jsx(type, props) { return { type, props: props ?? {} }; }
export const jsxs = jsx;
"#,
        );
        write(
            root,
            "node_modules/react-dom/package.json",
            r#"{"name":"react-dom","type":"module","exports":{"./client":"./client.mjs"}}"#,
        );
        write(
            root,
            "node_modules/react-dom/client.mjs",
            r#"
function renderElement(value) {
  if (Array.isArray(value)) return value.map(renderElement);
  if (value && typeof value === 'object' && 'type' in value && 'props' in value && typeof value.type === 'function') {
    return renderElement(value.type(value.props ?? {}));
  }
  return value;
}
export function createRoot() {
  return {
    render(element) {
      const render = () => renderElement(element);
      globalThis.__fixtureRender = render;
      render();
    },
  };
}
"#,
        );
        write(
            root,
            "node_modules/react-router/package.json",
            r#"{"name":"react-router","type":"module","exports":{".":"./index.mjs","./dom":"./index.mjs"}}"#,
        );
        write(
            root,
            "node_modules/react-router/index.mjs",
            r#"
let matchStack = [];
let listening = false;
function readLocation() {
  const hash = globalThis.window?.location?.hash ?? '';
  if (hash.startsWith('#/')) return hash.slice(1).split(/[?#]/)[0] || '/';
  return globalThis.window?.location?.pathname || '/';
}
function normalize(path) {
  let out = path || '/';
  if (!out.startsWith('/')) out = `/${out}`;
  while (out.includes('//')) out = out.replaceAll('//', '/');
  while (out.length > 1 && out.endsWith('/')) out = out.slice(0, -1);
  return out;
}
function join(base, child) {
  if (!child) return normalize(base);
  if (child.startsWith('/')) return normalize(child);
  return normalize((!base || base === '/') ? `/${child}` : `${base}/${child}`);
}
function childList(value, out = []) {
  if (Array.isArray(value)) value.forEach((item) => childList(item, out));
  else if (value && typeof value === 'object' && 'type' in value && 'props' in value) out.push(value);
  return out;
}
function renderElement(value) {
  if (Array.isArray(value)) return value.map(renderElement);
  if (value && typeof value === 'object' && 'type' in value && 'props' in value && typeof value.type === 'function') {
    return renderElement(value.type(value.props ?? {}));
  }
  return value;
}
function parts(path) { return normalize(path).split('/').filter(Boolean); }
function exactMatch(pattern, current) {
  const left = parts(pattern);
  const right = parts(current);
  if (left.length !== right.length) return false;
  return left.every((part, index) => part.startsWith(':') || part.startsWith('$') || part === right[index]);
}
function matchRoute(route, base, current) {
  const props = route.props ?? {};
  if (props.index === true) return exactMatch(base, current) ? { pathname: current, pathnameBase: normalize(base) } : null;
  if (typeof props.path !== 'string') return null;
  const full = join(base, props.path);
  if (/(^|\/)\*\??$/.test(full)) {
    const prefix = normalize(full.replace(/(^|\/)\*\??$/, ''));
    if (current === prefix || current.startsWith(`${prefix}/`)) return { pathname: current, pathnameBase: prefix };
    return null;
  }
  return exactMatch(full, current) ? { pathname: current, pathnameBase: full } : null;
}
export function useMatches() {
  const current = readLocation();
  return matchStack.length ? [...matchStack] : [{ pathname: current, pathnameBase: '/' }];
}
export function BrowserRouter(props) {
  if (!listening && globalThis.window?.addEventListener) {
    listening = true;
    globalThis.window.addEventListener('popstate', () => globalThis.__fixtureRender?.());
    globalThis.window.addEventListener('hashchange', () => globalThis.__fixtureRender?.());
  }
  return renderElement(props?.children);
}
export function HashRouter(props) { return BrowserRouter(props); }
export function MemoryRouter(props) { return BrowserRouter(props); }
export function Routes(props) {
  const current = readLocation();
  const parent = useMatches()[useMatches().length - 1];
  const base = parent?.pathnameBase || '/';
  for (const route of childList(props?.children)) {
    const match = matchRoute(route, base, current);
    if (!match) continue;
    matchStack.push(match);
    try { return renderElement(route.props?.element); } finally { matchStack.pop(); }
  }
  return null;
}
export function useRoutes(routes) { return Routes({ children: routes }); }
export function createBrowserRouter(routes) { return { routes }; }
export function createHashRouter(routes) { return { routes }; }
export function createMemoryRouter(routes) { return { routes }; }
export function Navigate() { return null; }
export function Outlet() { return null; }
export function Route() { return null; }
"#,
        );
        if !vite_shim {
            return true;
        }
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("repo root");
        let Some(vite) = [
            "fixtures/large-router/node_modules/vite/dist/node/index.js",
            "fixtures/toggle/node_modules/vite/dist/node/index.js",
        ]
        .into_iter()
        .map(|candidate| repo.join(candidate))
        .find(|path| path.is_file()) else {
            return false;
        };
        write(
            root,
            "node_modules/vite/package.json",
            r#"{"name":"vite","type":"module","exports":{".":"./index.mjs","./package.json":"./package.json"}}"#,
        );
        let vite_url = url::Url::from_file_path(&vite).expect("vite module file URL");
        write(
            root,
            "node_modules/vite/index.mjs",
            &format!(r#"export * from "{vite_url}";"#),
        );
        true
    }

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
