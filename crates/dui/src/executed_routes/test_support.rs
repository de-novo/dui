//! Writes the router projects the executed-route tests map.

use std::{fs, path::Path};

const REACT: &str = r#"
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
"#;

const REACT_JSX_RUNTIME: &str = r#"
export const Fragment = Symbol.for('fixture.fragment');
export function jsx(type, props) { return { type, props: props ?? {} }; }
export const jsxs = jsx;
"#;

const REACT_DOM_CLIENT: &str = r#"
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
"#;

const REACT_ROUTER: &str = r#"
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
"#;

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

pub(super) fn write_router_fixture(root: &Path, vite_shim: bool) -> bool {
    write_named_router_fixture(root, "react-router-object", vite_shim)
}

pub(super) fn write_named_router_fixture(root: &Path, fixture_name: &str, vite_shim: bool) -> bool {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(fixture_name)
        .canonicalize()
        .expect("react router fixture");
    fs::create_dir_all(root).expect("create fixture copy root");
    copy_directory(&fixture, root);
    write_react_and_router(root);
    !vite_shim || link_repository_vite(root)
}

/// Small stand-ins for the packages the fixture imports.
fn write_react_and_router(root: &Path) {
    write(
        root,
        "node_modules/react/package.json",
        r#"{"name":"react","type":"module","exports":{".":"./index.mjs","./jsx-runtime":"./jsx-runtime.mjs"}}"#,
    );
    write(root, "node_modules/react/index.mjs", REACT);
    write(
        root,
        "node_modules/react/jsx-runtime.mjs",
        REACT_JSX_RUNTIME,
    );
    write(
        root,
        "node_modules/react-dom/package.json",
        r#"{"name":"react-dom","type":"module","exports":{"./client":"./client.mjs"}}"#,
    );
    write(root, "node_modules/react-dom/client.mjs", REACT_DOM_CLIENT);
    write(
        root,
        "node_modules/react-router/package.json",
        r#"{"name":"react-router","type":"module","exports":{".":"./index.mjs","./dom":"./index.mjs"}}"#,
    );
    write(root, "node_modules/react-router/index.mjs", REACT_ROUTER);
}

/// Lets the fixture build with the Vite of this repository; false when it is not installed.
fn link_repository_vite(root: &Path) -> bool {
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
