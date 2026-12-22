//! Builds the route probe with the project's build tool and runs it in the confined worker.

use super::candidates::{RouterCandidate, application_root_candidate};
use crate::browserless_execution::{
    execute_browserless_probe_with_state, node_program, run_bounded,
};
use dui_core::source_model as sm;
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, time::Duration};

const PROBE_GLOBAL: &str = "__duiRouteProbe";
const VITE_MODULE_RESOLUTION: &str =
    include_str!(concat!(env!("OUT_DIR"), "/vite/module-resolution.mjs"));

fn write_probe_files(
    directory: &Path,
    source_root: &Path,
    entry: &Path,
    root_candidate: Option<&Path>,
    candidates: &[RouterCandidate],
) -> Result<(), String> {
    let Some((router_stack, router_exec)) = crate::stacks::route_execution_stacks().next() else {
        return Err("no route-execution stack is declared in stacks.toml".into());
    };
    let config = json!({
        "sourceRoot": source_root,
        "entry": entry,
        "rootCandidate": root_candidate,
        "router": {
            "stackId": router_stack.id,
            "packages": router_stack.packages,
            "primaryPackage": router_exec.primary_package,
            "domSubpath": router_exec.dom_subpath,
            "runtimePackage": router_exec.runtime_package,
            "domClientPackage": router_exec.dom_client_package,
            "factories": router_exec.factories,
            "pathFactories": router_exec.path_factories,
            "hashFactories": router_exec.hash_factories,
            "routesComponent": router_exec.routes_component,
            "routesHook": router_exec.routes_hook,
            "pathRouterComponents": router_exec.path_router_components,
            "hashRouterComponents": router_exec.hash_router_components,
            "routeComponent": router_exec.route_component,
            "redirectComponent": router_exec.redirect_component,
        },
        "routers": candidates.iter().map(|candidate| json!({
            "path": candidate.path,
            "absolute": candidate.absolute,
            "invokes": candidate.invokes,
        })).collect::<Vec<_>>()
    });
    fs::write(
        directory.join("probe-config.json"),
        serde_json::to_vec_pretty(&config).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        directory.join("index.html"),
        "<!doctype html><html><body><div id=\"root\"></div></body></html>",
    )
    .map_err(|e| e.to_string())?;
    fs::write(directory.join("probe-runtime.mjs"), PROBE_RUNTIME).map_err(|e| e.to_string())?;
    fs::write(
        directory.join("module-resolution.mjs"),
        VITE_MODULE_RESOLUTION,
    )
    .map_err(|e| e.to_string())?;
    fs::write(directory.join("build-probe.mjs"), PROBE_BUILD).map_err(|e| e.to_string())?;
    Ok(())
}

fn inventory_execution_state(model: &sm::SourceModel) -> (Value, Value) {
    let mut environment = json!({"language":"en-US"});
    let mut evidence = json!({});
    if let Some(derived) = crate::session_state::derive_storage_session(model) {
        if !derived.storage.is_empty() {
            environment["storage"] = json!(derived.storage);
        }
        if !derived.session_storage.is_empty() {
            environment["sessionStorage"] = json!(derived.session_storage);
        }
        if !derived.cookies.is_empty() {
            environment["cookies"] = json!(derived.cookies);
        }
        evidence = json!({"provenance":derived.provenance});
    }
    (json!({"environment":environment}), evidence)
}

pub(super) fn execute_probe(
    project: &Path,
    source_root: &Path,
    entry: &Path,
    model: &sm::SourceModel,
    candidates: &[RouterCandidate],
) -> Result<Value, String> {
    let directory = tempfile::tempdir().map_err(|e| e.to_string())?;
    let entry = if entry.is_absolute() {
        entry.to_path_buf()
    } else {
        source_root.join(entry)
    };
    let root_candidate = application_root_candidate(source_root, &entry, model, candidates);
    write_probe_files(
        directory.path(),
        source_root,
        &entry,
        root_candidate.as_deref(),
        candidates,
    )?;
    let build = directory.path().join("build-probe.mjs");
    let mut command = Command::new(node_program());
    command
        .arg(&build)
        .arg("--project")
        .arg(project)
        .arg("--config")
        .arg(directory.path().join("probe-config.json"))
        .arg("--out")
        .arg(directory.path().join("artifact"))
        .current_dir(directory.path())
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", directory.path());
    let output = run_bounded(&mut command, Duration::from_secs(20), "route probe build")?;
    if !output.status.success() {
        return Err(format!(
            "route probe build failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let artifact = directory.path().join("artifact");
    let html = directory.path().join("index.html");
    let (state, session_evidence) = inventory_execution_state(model);
    let execution = execute_browserless_probe_with_state(
        artifact,
        html,
        Some("/probe-entry.js".into()),
        Some(source_root.to_path_buf()),
        Some(PROBE_GLOBAL.into()),
        Duration::from_secs(30),
        state,
    )
    .map_err(|error| format!("route probe execution failed: {error}"))?;
    let mut probe = execution
        .output
        .get("probe")
        .cloned()
        .unwrap_or(Value::Null);
    if let Some(result) = probe.get_mut("result").and_then(Value::as_object_mut) {
        if !session_evidence
            .get("provenance")
            .and_then(Value::as_object)
            .is_none_or(|provenance| provenance.is_empty())
        {
            result.insert("mockSessionInputs".into(), session_evidence);
        }
        result.insert(
            "executionEvidence".into(),
            json!({
                "errors": execution.output.get("errors").cloned().unwrap_or(Value::Null),
                "moduleError": execution.output.get("moduleError").cloned().unwrap_or(Value::Null),
                "uncaughtErrors": execution.output.get("uncaughtErrors").cloned().unwrap_or(Value::Null),
                "missingBrowserApis": execution.output.get("missingBrowserApis").cloned().unwrap_or(Value::Null),
                "settled": execution.output.get("settled").cloned().unwrap_or(Value::Null),
                "completedWithoutFatalError": execution.output.get("completedWithoutFatalError").cloned().unwrap_or(Value::Null),
            }),
        );
    }
    Ok(probe)
}

const PROBE_RUNTIME: &str = r##"
const internal = {
  captures: [],
  captureSet: new WeakSet(),
  declarativeCaptures: [],
  declarativeKeys: new Set(),
  processedDeclarativeCaptures: 0,
  candidates: [],
  candidateSet: new Set(),
  visitedRoutes: new Set(),
  explorationStarted: false,
  unsupportedGenerators: [],
  unsupportedKeys: new Set(),
  navigations: [],
  routerMode: null,
  identities: new WeakMap(),
  libraryTypes: new WeakMap(),
  lazyLoaders: new WeakMap(),
  lazyResults: new WeakMap(),
  invocations: [],
  moduleErrors: [],
  renderAttempts: [],
  router: {
    pathFactories: [],
    hashFactories: [],
    routeComponent: '',
  },
};
const MAX_DECLARATIVE_CAPTURES = 96;
const MAX_ROUTE_NAVIGATIONS = 10;
const MOCK_PARAMETER_VALUE = 'mock';
const MOCK_PARAMETER_PROVENANCE = 'mock: deterministic route-template parameter value';
const probe = { status: 'running' };
globalThis.__duiRouteProbe = probe;
function registrable(value) {
  return (typeof value === 'function' || (value !== null && typeof value === 'object'));
}
function registerIdentity(value, module, exported) {
  if (!registrable(value) || internal.identities.has(value)) return;
  internal.identities.set(value, { module, export: exported });
}
export function registerModule(module, namespace) {
  if (!namespace || typeof namespace !== 'object') return;
  for (const key of Object.keys(namespace)) registerIdentity(namespace[key], module, key);
}
export function recordModuleError(module, error) {
  internal.moduleErrors.push({ module, error: error instanceof Error ? error.message : String(error) });
}
export function registerLibraryComponent(name, value) {
  if (!registrable(value)) return;
  internal.libraryTypes.set(value, name);
}
export function configureRouter(spec) {
  if (!spec || typeof spec !== 'object') return;
  if (Array.isArray(spec.pathFactories)) internal.router.pathFactories = spec.pathFactories;
  if (Array.isArray(spec.hashFactories)) internal.router.hashFactories = spec.hashFactories;
  if (typeof spec.routeComponent === 'string') internal.router.routeComponent = spec.routeComponent;
}
export function noteRouterMode(mode) {
  if (mode === 'hash' || mode === 'path') internal.routerMode = mode;
}
export function captureFactory(factory, args, stack) {
  if (internal.router.hashFactories.includes(factory)) noteRouterMode('hash');
  if (internal.router.pathFactories.includes(factory)) noteRouterMode('path');
  const routes = args[0];
  if ((typeof routes !== 'object' || routes === null) || internal.captureSet.has(routes)) return;
  internal.captureSet.add(routes);
  internal.captures.push({ factory, routes, stack });
}
export function captureLazy(type, loader) {
  if (registrable(type) && typeof loader === 'function') internal.lazyLoaders.set(type, loader);
}
export async function invokeFactory(label, fn) {
  try {
    await fn();
    internal.invocations.push({ label, status: 'ok' });
  } catch (error) {
    internal.invocations.push({ label, status: 'error', error: error instanceof Error ? error.message : String(error) });
  }
}
function isElement(value) {
  return value !== null && typeof value === 'object' && 'type' in value && 'props' in value;
}
function normalizeRoutePath(value) {
  let out = typeof value === 'string' && value.length ? value : '/';
  if (!out.startsWith('/')) out = `/${out}`;
  while (out.includes('//')) out = out.replaceAll('//', '/');
  while (out.length > 1 && out.endsWith('/')) out = out.slice(0, -1);
  return out;
}
function joinRoutePath(parent, child) {
  if (typeof child !== 'string' || child.length === 0) return normalizeRoutePath(parent || '/');
  if (child === '*' || child === '/*') {
    const base = normalizeRoutePath(parent || '/');
    return normalizeRoutePath(base === '/' ? '/*' : `${base}/*`);
  }
  if (child.startsWith('/')) return normalizeRoutePath(child);
  const base = normalizeRoutePath(parent || '/');
  return normalizeRoutePath(base === '/' ? `/${child}` : `${base}/${child}`);
}
function childList(value, out = []) {
  if (Array.isArray(value)) {
    for (const item of value) childList(item, out);
  } else if (isElement(value)) {
    out.push(value);
  }
  return out;
}
function unsupported(route, reason) {
  const key = `${route}\0${reason}`;
  if (internal.unsupportedKeys.has(key)) return;
  internal.unsupportedKeys.add(key);
  internal.unsupportedGenerators.push({ route: normalizeRoutePath(route), reason });
}
function isRouteElement(value) {
  if (!isElement(value)) return false;
  if (internal.router.routeComponent && internal.libraryTypes.get(value.type) === internal.router.routeComponent) return true;
  const props = value.props ?? {};
  return Object.prototype.hasOwnProperty.call(props, 'path') || props.index === true;
}
function declarativeRoutes(children, base, depth = 0) {
  if (depth > 40) {
    unsupported(base, 'route element nesting exceeded the deterministic enumeration bound');
    return [];
  }
  const out = [];
  for (const child of childList(children)) {
    const props = child.props ?? {};
    if (!isRouteElement(child)) {
      out.push(...declarativeRoutes(props.children, base, depth + 1));
      continue;
    }
    let full = normalizeRoutePath(base || '/');
    let valid = true;
    if (Object.prototype.hasOwnProperty.call(props, 'path')) {
      if (typeof props.path === 'string') full = joinRoutePath(base, props.path);
      else {
        valid = false;
        unsupported(full, 'route path is not enumerable as a string at runtime');
      }
    }
    if (props.index === true) full = normalizeRoutePath(base || '/');
    const route = {};
    if (valid && (typeof props.path === 'string' || props.index === true)) route.path = full;
    if (props.index === true) route.index = true;
    if (props.caseSensitive === true) route.caseSensitive = true;
    if (isElement(props.element)) route.element = props.element;
    if (typeof props.Component === 'function') route.Component = props.Component;
    const nested = declarativeRoutes(props.children, full, depth + 1);
    if (nested.length) route.children = nested;
    out.push(route);
  }
  return out;
}
function routePathSignature(routes, out = []) {
  for (const route of routes) {
    out.push(typeof route.path === 'string' ? route.path : route.index ? '(index)' : '(layout)');
    if (Array.isArray(route.children)) routePathSignature(route.children, out);
  }
  return out;
}
function routePatternMatches(pattern, location) {
  const patternParts = normalizeRoutePath(pattern).split('/').filter(Boolean);
  const locationParts = normalizeRoutePath(location).split('/').filter(Boolean);
  let index = 0;
  for (const part of patternParts) {
    if (part === '*' || part.startsWith('*')) return true;
    if (index >= locationParts.length) return false;
    if ((part.startsWith(':') || part.startsWith('$')) && part.length > 1) {
      if (!locationParts[index]) return false;
    } else if (part !== locationParts[index]) return false;
    index += 1;
  }
  return index === locationParts.length;
}
export function selectNestedRouteBase(routes, location, fallback = '/') {
  const matches = [];
  const scan = (items) => {
    for (const route of items) {
      if (typeof route.path === 'string' && routePatternMatches(route.path, location)) {
        const normalized = normalizeRoutePath(route.path);
        matches.push(normalized.endsWith('/*') ? normalizeRoutePath(normalized.slice(0, -2)) : normalized);
      }
      if (Array.isArray(route.children)) scan(route.children);
    }
  };
  scan(routes);
  matches.sort((a, b) => b.length - a.length || a.localeCompare(b));
  return matches[0] || normalizeRoutePath(fallback || '/');
}
function scanParentBases(routes, location, out) {
  for (const route of routes) {
    if (typeof route.path === 'string' && route.path.endsWith('/*') && routePatternMatches(route.path, location)) {
      const normalized = normalizeRoutePath(route.path);
      out.push(normalizeRoutePath(normalized.slice(0, -2)));
    }
    if (Array.isArray(route.children)) scanParentBases(route.children, location, out);
  }
}
function inferParentBase(location, excludeSignature, depth) {
  const matches = [];
  for (const capture of internal.captures) {
    if (capture.childSignature === excludeSignature) continue;
    if ((capture.depth ?? 0) >= depth) continue;
    if (Array.isArray(capture.routes)) scanParentBases(capture.routes, location, matches);
  }
  matches.sort((a, b) => b.length - a.length || a.localeCompare(b));
  return matches[0] || null;
}
function childSignature(value, out = []) {
  if (Array.isArray(value)) {
    for (const item of value) childSignature(item, out);
  } else if (isElement(value)) {
    const props = value.props ?? {};
    out.push(typeof props.path === 'string' ? props.path : props.index === true ? '(index)' : '(layout)');
    childSignature(props.children, out);
  }
  return out;
}
export function captureRoutes(children, context, stack, parent = { depth: 0, base: null }) {
  const contextBase = normalizeRoutePath(parent?.base || context?.pathnameBase || '/');
  const location = normalizeRoutePath(context?.location || globalThis.window?.location?.pathname || '/');
  const signature = childSignature(children).join('\0');
  const routes = declarativeRoutes(children, contextBase);
  const info = {
    routes,
    base: contextBase,
    childBase: selectNestedRouteBase(routes, location, contextBase),
    depth: parent?.depth || 0,
    location,
  };
  if (!routes.length) return info;
  if (internal.declarativeCaptures.length >= MAX_DECLARATIVE_CAPTURES) {
    unsupported(contextBase, 'runtime route registration exceeded the deterministic enumeration bound');
    return info;
  }
  const key = `${contextBase}\0${routePathSignature(routes).join('\0')}`;
  if (internal.declarativeKeys.has(key)) return info;
  internal.declarativeKeys.add(key);
  const capture = { factory: 'runtime-router', routes, stack, base: contextBase, location, childSignature: signature, depth: info.depth };
  internal.declarativeCaptures.push(capture);
  internal.captures.push(capture);
  return info;
}
function concreteCandidate(path) {
  const parts = normalizeRoutePath(path).split('/').filter(Boolean);
  const concrete = [];
  let wildcard = false;
  for (const part of parts) {
    if (part === '*' || part.startsWith('*')) {
      wildcard = true;
      break;
    }
    if ((part.startsWith(':') || part.startsWith('$')) && part.length > 1) concrete.push(MOCK_PARAMETER_VALUE);
    else concrete.push(part);
  }
  return {
    path: normalizeRoutePath(`/${concrete.join('/')}`),
    parameterized: parts.some((part) => (part.startsWith(':') || part.startsWith('$')) && part.length > 1),
    wildcard,
  };
}
function addCandidate(path) {
  const candidate = concreteCandidate(path);
  if (!candidate.path || internal.candidateSet.has(candidate.path)) return;
  internal.candidateSet.add(candidate.path);
  internal.candidates.push({
    path: candidate.path,
    template: normalizeRoutePath(path),
    parameterized: candidate.parameterized,
    wildcard: candidate.wildcard,
  });
}
function scanCandidates(routes) {
  for (const route of routes) {
    if (typeof route.path === 'string') addCandidate(route.path);
    if (Array.isArray(route.children)) scanCandidates(route.children);
  }
}
function processDeclarativeCaptures() {
  while (internal.processedDeclarativeCaptures < internal.declarativeCaptures.length) {
    const capture = internal.declarativeCaptures[internal.processedDeclarativeCaptures];
    internal.processedDeclarativeCaptures += 1;
    scanCandidates(capture.routes);
  }
}
function currentRoutePath() {
  const hash = globalThis.window?.location?.hash ?? '';
  if (hash.startsWith('#/')) return normalizeRoutePath(hash.slice(1).split(/[?#]/)[0] || '/');
  return normalizeRoutePath(globalThis.window?.location?.pathname || '/');
}
function dispatchNavigationEvents(hashMode) {
  try {
    globalThis.window?.dispatchEvent?.(new globalThis.window.Event('popstate'));
    if (hashMode) globalThis.window?.dispatchEvent?.(new globalThis.window.Event('hashchange'));
  } catch {
  }
}
function driveRouteExploration() {
  processDeclarativeCaptures();
  if (!internal.explorationStarted) {
    internal.explorationStarted = true;
    internal.visitedRoutes.add(currentRoutePath());
  }
  const pending = internal.candidates.filter((candidate) => !internal.visitedRoutes.has(candidate.path));
  pending.sort((a, b) => (b.wildcard - a.wildcard) || (a.parameterized - b.parameterized) || (a.path.split('/').length - b.path.split('/').length) || a.path.localeCompare(b.path));
  const next = pending[0];
  if (!next) return null;
  if (internal.navigations.length >= MAX_ROUTE_NAVIGATIONS) {
    unsupported(next.template, 'dynamic route generator exceeds the deterministic navigation bound');
    return null;
  }
  internal.visitedRoutes.add(next.path);
  const hashMode = internal.routerMode === 'hash';
  const url = hashMode ? `/#${next.path}` : next.path;
  try {
    globalThis.window?.history?.pushState?.({}, '', url);
    dispatchNavigationEvents(hashMode);
    internal.navigations.push({
      to: next.path,
      template: next.template,
      url,
      mode: hashMode ? 'hash' : 'path',
      ...(next.parameterized ? { parameterValue: MOCK_PARAMETER_VALUE, provenance: MOCK_PARAMETER_PROVENANCE } : {}),
    });
    return { to: next.path, mode: hashMode ? 'hash' : 'path' };
  } catch (error) {
    unsupported(next.template, `navigation to the deterministic route input failed: ${error instanceof Error ? error.message : String(error)}`);
    return null;
  }
}
export function renderApplication(React, createRoot, component) {
  if ((typeof component !== 'function' && (component === null || typeof component !== 'object')) || typeof createRoot !== 'function') return false;
  try {
    const host = globalThis.document?.createElement?.('div');
    if (!host || !globalThis.document?.body) return false;
    host.setAttribute('data-dui-route-probe-root', '');
    globalThis.document.body.appendChild(host);
    createRoot(host).render(React.createElement(component));
    internal.renderAttempts.push({ status: 'invoked' });
    return true;
  } catch (error) {
    internal.renderAttempts.push({ status: 'error', error: error instanceof Error ? error.message : String(error) });
    return false;
  }
}
async function collectLazy(value, found, seen, depth = 0) {
  if (!value || typeof value !== 'object' || seen.has(value) || depth > 40) return;
  seen.add(value);
  if (typeof value.lazy === 'function') found.add(value.lazy);
  if (isElement(value)) {
    const lazyLoader = internal.lazyLoaders.get(value.type);
    if (lazyLoader) found.add(lazyLoader);
    collectLazy(value.props?.children, found, seen, depth + 1);
  }
  if (Array.isArray(value)) for (const item of value) collectLazy(item, found, seen, depth + 1);
  else {
    if (isElement(value.element)) collectLazy(value.element, found, seen, depth + 1);
    if (Array.isArray(value.children)) for (const item of value.children) collectLazy(item, found, seen, depth + 1);
  }
  seen.delete(value);
}
async function resolveLazyLoaders() {
  const found = new Set();
  for (const capture of internal.captures) collectLazy(capture.routes, found, new Set());
  await Promise.all([...found].map(async (loader) => {
    try {
      const expired = Symbol('lazy-timeout');
      const value = await Promise.race([
        Promise.resolve().then(() => loader()),
        new Promise((resolve) => setTimeout(() => resolve(expired), 2000)),
      ]);
      if (value === expired) internal.lazyResults.set(loader, { status: 'error', error: 'lazy loader did not settle within the execution budget' });
      else internal.lazyResults.set(loader, { status: 'ok', value });
    } catch (error) {
      internal.lazyResults.set(loader, { status: 'error', error: error instanceof Error ? error.message : String(error) });
    }
  }));
}
function functionRef(value) {
  return { kind: 'function', name: value.name || '', source: Function.prototype.toString.call(value) };
}
function identityRef(value, identity) {
  const out = { kind: 'component', module: identity.module, export: identity.export };
  if (typeof value === 'function') {
    out.name = value.name || '';
    try { out.source = Function.prototype.toString.call(value); } catch { /* source stays absent */ }
  } else if (value !== null && typeof value === 'object') {
    if (typeof value.type === 'function') out.type = typeRef(value.type, 8);
    if (typeof value.render === 'function') out.render = typeRef(value.render, 8);
  }
  return out;
}
function typeRef(value, depth = 0) {
  if (typeof value === 'string') return { kind: 'intrinsic', name: value };
  if (typeof value === 'symbol') return { kind: 'symbol', name: String(value) };
  if (typeof value === 'function') {
    const library = internal.libraryTypes.get(value);
    if (library) return { kind: 'library', name: library };
    const identity = internal.identities.get(value);
    if (identity) return identityRef(value, identity);
    return functionRef(value);
  }
  if (value !== null && typeof value === 'object') {
    const library = internal.libraryTypes.get(value);
    if (library) return { kind: 'library', name: library };
    const identity = internal.identities.get(value);
    if (identity) return identityRef(value, identity);
    if (depth < 6 && typeof value.type === 'function') return { kind: 'memo', type: typeRef(value.type, depth + 1) };
    if (depth < 6 && typeof value.render === 'function') return { kind: 'forwardRef', render: typeRef(value.render, depth + 1) };
    const loader = internal.lazyLoaders.get(value);
    if (loader) return { kind: 'lazy', ...lazyResolution(loader) };
    return { kind: 'object', name: value.constructor?.name || 'object' };
  }
  return { kind: typeof value };
}
function moduleComponent(namespace) {
  if (!namespace || typeof namespace !== 'object') return { error: 'lazy loader did not return an object' };
  if ('Component' in namespace) return { component: typeRef(namespace.Component) };
  if ('default' in namespace) return { component: typeRef(namespace.default) };
  const exported = Object.keys(namespace).filter((key) => typeof namespace[key] === 'function');
  if (exported.length === 1) return { component: typeRef(namespace[exported[0]]) };
  return { error: exported.length ? `ambiguous lazy component exports: ${exported.join(', ')}` : 'lazy module exposes no component function' };
}
function lazyResolution(loader) {
  const result = internal.lazyResults.get(loader);
  if (!result) return { error: 'lazy loader was not evaluated' };
  if (result.status === 'error') return { error: result.error };
  return moduleComponent(result.value);
}
function simpleProps(props) {
  const out = {};
  for (const key of ['to', 'replace', 'caseSensitive', 'path', 'index']) {
    const value = props?.[key];
    if (['string', 'number', 'boolean'].includes(typeof value)) out[key] = value;
  }
  return out;
}
function serializeElement(value, seen, depth) {
  const children = [];
  const readChildren = (child) => {
    if (Array.isArray(child)) return child.forEach(readChildren);
    if (isElement(child) && depth < 40) children.push(serializeElement(child, seen, depth + 1));
  };
  readChildren(value.props?.children);
  return {
    kind: 'react-element',
    type: typeRef(value.type),
    props: simpleProps(value.props),
    children,
  };
}
function serializeRoute(route, seen = new Set(), depth = 0) {
  if (!route || typeof route !== 'object' || depth > 40) return { kind: 'invalid-route' };
  if (seen.has(route)) return { kind: 'circular-route' };
  seen.add(route);
  const out = {};
  if ('path' in route) out.path = typeof route.path === 'string' ? route.path : { kind: 'unresolved', text: String(route.path) };
  if ('index' in route) out.index = route.index === true;
  if ('caseSensitive' in route) out.caseSensitive = route.caseSensitive === true;
  if ('Component' in route) out.Component = typeRef(route.Component);
  if ('element' in route) out.element = isElement(route.element) ? serializeElement(route.element, seen, depth + 1) : { kind: 'non-element' };
  if ('lazy' in route) {
    out.lazy = typeof route.lazy === 'function' ? lazyResolution(route.lazy) : { error: 'lazy is not a function' };
  }
  if (Array.isArray(route.children)) out.children = route.children.map((child) => serializeRoute(child, seen, depth + 1));
  seen.delete(route);
  return out;
}
function publishProbe() {
  processDeclarativeCaptures();
  probe.status = 'ok';
  probe.result = {
    captures: internal.captures.map((capture) => ({
      factory: capture.factory,
      stack: capture.stack,
      base: capture.base,
      location: capture.location,
      routes: Array.isArray(capture.routes) ? capture.routes.map((route) => serializeRoute(route)) : [],
    })),
    invocations: internal.invocations,
    moduleErrors: internal.moduleErrors,
    unsupportedGenerators: internal.unsupportedGenerators,
    exploration: {
      navigations: internal.navigations,
      candidates: internal.candidates,
      bounded: MAX_ROUTE_NAVIGATIONS,
      renderAttempts: internal.renderAttempts,
    },
  };
}
export async function finishProbe() {
  try {
    await resolveLazyLoaders();
    publishProbe();
  } catch (error) {
    probe.status = 'error';
    probe.error = error instanceof Error ? error.message : String(error);
  }
}
Object.defineProperty(probe, '__duiProbeInternalDrive', { value: driveRouteExploration });
Object.defineProperty(probe, '__duiProbeInternalFinalize', { value: publishProbe });
"##;

const PROBE_BUILD: &str = r##"
import { createRequire } from 'node:module';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { resolveViteEntry } from './module-resolution.mjs';

function opt(name) {
  const index = process.argv.indexOf(name);
  return index >= 0 ? process.argv[index + 1] : undefined;
}
const project = path.resolve(opt('--project') ?? process.cwd());
const configPath = path.resolve(opt('--config') ?? 'probe-config.json');
const outdir = path.resolve(opt('--out') ?? 'artifact');
const config = JSON.parse(fs.readFileSync(configPath, 'utf8'));
const sourceRoot = path.resolve(config.sourceRoot ?? project);
const scratch = path.dirname(configPath);
const projectRequire = createRequire(path.join(project, 'package.json'));
function moduleSpecifier(file) {
  return pathToFileURL(file).href;
}
function bundleSpecifier(file) {
  return path.normalize(file).replaceAll('\\', '/');
}
function resolvePackage(spec) {
  try { return projectRequire.resolve(spec); } catch { return null; }
}
const routerSpec = config.router ?? {};
const routerRuntimeConfig = {
  pathFactories: Array.isArray(routerSpec.pathFactories) ? routerSpec.pathFactories : [],
  hashFactories: Array.isArray(routerSpec.hashFactories) ? routerSpec.hashFactories : [],
  routeComponent: typeof routerSpec.routeComponent === 'string' ? routerSpec.routeComponent : '',
};
function writeRouterFacade(file, original, domOriginal) {
  const runtime = bundleSpecifier(path.join(scratch, 'probe-runtime.mjs'));
  const originalModule = bundleSpecifier(original);
  const runtimePackage = routerSpec.runtimePackage;
  const routesComponent = routerSpec.routesComponent;
  const routesHook = routerSpec.routesHook;
  const libraryNames = [routerSpec.redirectComponent, routerSpec.routeComponent].filter((name) => typeof name === 'string' && name.length > 0);
  const libraryRegistrations = libraryNames
    .map((name) => `if (ns[${JSON.stringify(name)}]) registerLibraryComponent(${JSON.stringify(name)}, ns[${JSON.stringify(name)}]);`)
    .join('\n');
  const pathRouterExports = (Array.isArray(routerSpec.pathRouterComponents) ? routerSpec.pathRouterComponents : [])
    .map((name) => `export function ${name}(props) { noteRouterMode('path'); return ns[${JSON.stringify(name)}](props); }`)
    .join('\n');
  const hashRouterExports = (Array.isArray(routerSpec.hashRouterComponents) ? routerSpec.hashRouterComponents : [])
    .map((name) => `export function ${name}(props) { noteRouterMode('hash'); return ns[${JSON.stringify(name)}](props); }`)
    .join('\n');
  const factoryExports = (Array.isArray(routerSpec.factories) ? routerSpec.factories : [])
    .map((name) => `export function ${name}(...args) { return capture(${JSON.stringify(name)}, args); }`)
    .join('\n');
  const source = `import * as ns from ${JSON.stringify(originalModule)};
import * as RouterReact from ${JSON.stringify(runtimePackage)};
import { captureFactory, captureRoutes, configureRouter, noteRouterMode, registerLibraryComponent } from ${JSON.stringify(runtime)};
export * from ${JSON.stringify(originalModule)};
configureRouter(${JSON.stringify(routerRuntimeConfig)});
const RouteNestingContext = RouterReact.createContext({ depth: 0, base: null });
${libraryRegistrations}
function capture(factory, args) {
  captureFactory(factory, args, new Error().stack);
  return ns[factory](...args);
}
function routerContext() {
  const context = { pathnameBase: '/', location: globalThis.window?.location?.pathname || '/' };
  try {
    if (typeof ns.useMatches === 'function') {
      const matches = ns.useMatches() ?? [];
      const match = matches[matches.length - 1];
      if (match?.pathnameBase) context.pathnameBase = match.pathnameBase;
      if (match?.pathname) context.location = match.pathname;
    }
  } catch {
  }
  return context;
}
export function ${routesComponent}(props) {
  const parent = RouterReact.useContext(RouteNestingContext);
  const capture = captureRoutes(props?.children, routerContext(), new Error().stack, parent);
  const rendered = ns[${JSON.stringify(routesComponent)}](props);
  return RouterReact.createElement(
    RouteNestingContext.Provider,
    { value: { depth: (capture?.depth ?? parent.depth) + 1, base: capture?.childBase ?? parent.base } },
    rendered,
  );
}
export function ${routesHook}(routes, location) {
  const parent = RouterReact.useContext(RouteNestingContext);
  captureRoutes(routes, routerContext(), new Error().stack, parent);
  return ns[${JSON.stringify(routesHook)}](routes, location);
}
${pathRouterExports}
${hashRouterExports}
${factoryExports}
`;
  fs.writeFileSync(file, source);
}
function writeReactFacade(file, original) {
  const runtime = bundleSpecifier(path.join(scratch, 'probe-runtime.mjs'));
  const originalModule = bundleSpecifier(original);
  const source = `import * as ns from ${JSON.stringify(originalModule)};
import originalDefault from ${JSON.stringify(originalModule)};
import { captureLazy } from ${JSON.stringify(runtime)};
export * from ${JSON.stringify(originalModule)};
export function lazy(loader) {
  const type = ns.lazy(loader);
  captureLazy(type, loader);
  return type;
}
const defaultBase = originalDefault && (typeof originalDefault === 'object' || typeof originalDefault === 'function') ? originalDefault : ns;
const defaultExport = Object.assign(Object.create(Object.getPrototypeOf(defaultBase) ?? null), defaultBase, { lazy });
export default defaultExport;
`;
  fs.writeFileSync(file, source);
}
const facades = {};
function packageDirectory(file) {
  let current = path.dirname(file);
  while (current !== path.dirname(current)) {
    if (fs.existsSync(path.join(current, 'package.json'))) return current;
    current = path.dirname(current);
  }
  return null;
}
function addFacade(spec, file, original) {
  facades[spec] = file;
}
{
  const original = routerSpec.primaryPackage ? resolvePackage(routerSpec.primaryPackage) : null;
  if (original) {
    const file = path.join(scratch, 'facade-router.mjs');
    writeRouterFacade(file, original, routerSpec.domSubpath ? resolvePackage(routerSpec.domSubpath) : null);
    for (const spec of Array.isArray(routerSpec.packages) ? routerSpec.packages : []) addFacade(spec, file, original);
  }
}
{
  const original = routerSpec.runtimePackage ? resolvePackage(routerSpec.runtimePackage) : null;
  if (original) {
    const file = path.join(scratch, 'facade-react.mjs');
    writeReactFacade(file, original);
    addFacade(routerSpec.runtimePackage, file, original);
  }
  const domClient = routerSpec.domClientPackage ? resolvePackage(routerSpec.domClientPackage) : null;
  if (domClient) addFacade(routerSpec.domClientPackage, domClient, domClient);
}
function invokeStatements() {
  const lines = [];
  config.routers.forEach((router, index) => {
    for (const name of router.invokes) {
      lines.push(`if (Router${index} && typeof Router${index}[${JSON.stringify(name)}] === 'function') await invokeFactory(${JSON.stringify(`${router.path}#${name}`)}, () => Router${index}[${JSON.stringify(name)}]());`);
    }
  });
  return lines.join('\n');
}
function entrySource(registrations) {
  const runtime = bundleSpecifier(path.join(scratch, 'probe-runtime.mjs'));
  const routerImports = config.routers.map((router, index) => `let Router${index};
try { Router${index} = await import(${JSON.stringify(bundleSpecifier(router.absolute))}); }
catch (error) { recordModuleError(${JSON.stringify(router.path)}, error); }`).join('\n');
  const registerCalls = registrations.map((file) => `registerModule(${JSON.stringify(file.relative)}, await import(${JSON.stringify(bundleSpecifier(file.absolute))}));`).join('\n');
  const routerCalls = config.routers.map((router, index) => `if (Router${index}) registerModule(${JSON.stringify(router.path)}, Router${index});`).join('\n');
  const applicationImport = config.entry ? `let ApplicationEntry = null;
try { ApplicationEntry = await import(${JSON.stringify(bundleSpecifier(path.resolve(config.entry)))}); }
catch (error) { recordModuleError('application-entry', error); }` : 'let ApplicationEntry = null;';
  const rootCandidateImport = config.rootCandidate ? `let RootCandidate = null;
try { RootCandidate = await import(${JSON.stringify(bundleSpecifier(path.resolve(config.rootCandidate)))}); }
catch (error) { recordModuleError('application-root-candidate', error); }` : 'let RootCandidate = null;';
  return `import { configureRouter, finishProbe, invokeFactory, recordModuleError, registerModule, renderApplication } from ${JSON.stringify(runtime)};
import * as ProbeReact from ${JSON.stringify(routerSpec.runtimePackage)};
import { createRoot as probeCreateRoot } from ${JSON.stringify(routerSpec.domClientPackage)};
configureRouter(${JSON.stringify(routerRuntimeConfig)});
${applicationImport}
${rootCandidateImport}
${routerImports}
${routerCalls}
${registerCalls}
${invokeStatements()}
let rendered = false;
if (ApplicationEntry?.default) rendered = renderApplication(ProbeReact, probeCreateRoot, ApplicationEntry.default);
if (!rendered && RootCandidate?.default) renderApplication(ProbeReact, probeCreateRoot, RootCandidate.default);
await finishProbe();
`;
}
function decodeMappedSource(text) {
  try { return decodeURIComponent(text); } catch { return text; }
}
function mappedSourceFile(mapFile, source) {
  if (typeof source !== 'string' || !source || source.startsWith('\0')) return null;
  let text = decodeMappedSource(source);
  if (/^[a-z][a-z0-9+.-]*:\/\//i.test(text)) {
    try {
      if (!text.startsWith('file://')) return null;
      text = fileURLToPath(text);
    } catch {
      return null;
    }
  }
  text = text.replace(/^\.\//, '');
  if (!/\.(?:tsx?|mts|cts|mjs|cjs|jsx?)(?:\?.*)?$/.test(text)) return null;
  text = text.replace(/[?#].*$/, '');
  const absolute = path.isAbsolute(text) || /^[a-z]:[\\/]/i.test(text) || text.startsWith('\\\\')
    ? path.normalize(text)
    : path.resolve(path.dirname(mapFile), text);
  try { return fs.realpathSync(absolute); } catch { return null; }
}
function artifactSourceMaps(directory, depth = 0) {
  if (depth > 4) return [];
  let entries = [];
  try { entries = fs.readdirSync(directory, { withFileTypes: true }); } catch { return []; }
  const out = [];
  for (const entry of entries) {
    const file = path.join(directory, entry.name);
    if (entry.isDirectory()) out.push(...artifactSourceMaps(file, depth + 1));
    else if (entry.isFile() && entry.name.endsWith('.js.map')) out.push(file);
  }
  return out;
}
function projectInputFiles() {
  const files = new Map();
  let projectRoot;
  try { projectRoot = fs.realpathSync(sourceRoot); } catch { return []; }
  for (const mapFile of artifactSourceMaps(outdir)) {
    let map;
    try { map = JSON.parse(fs.readFileSync(mapFile, 'utf8')); } catch { continue; }
    for (const source of Array.isArray(map.sources) ? map.sources : []) {
      const real = mappedSourceFile(mapFile, source);
      if (!real) continue;
      if (!real.startsWith(projectRoot + path.sep)) continue;
      if (real.includes(`${path.sep}node_modules${path.sep}`)) continue;
      const relative = path.relative(projectRoot, real).replaceAll('\\', '/');
      if (!relative || relative.startsWith('../')) continue;
      files.set(relative, { absolute: real, relative });
    }
  }
  return [...files.values()].sort((a, b) => a.relative.localeCompare(b.relative));
}
async function buildWithVite(viteEntry, registrations) {
  const vite = await import(moduleSpecifier(viteEntry));
  fs.rmSync(outdir, { recursive: true, force: true });
  fs.mkdirSync(outdir, { recursive: true });
  const entry = path.join(scratch, 'probe-entry.mjs');
  fs.writeFileSync(entry, entrySource(registrations));
  const facadePlugin = {
    name: 'dui-route-probe-facades',
    enforce: 'pre',
    resolveId(id, importer) {
      const facade = facades[id];
      return facade ? { id: facade, moduleSideEffects: true } : null;
    },
  };
  await vite.build({
    root: project,
    appType: 'custom',
    cacheDir: path.join(scratch, 'vite-cache'),
    clearScreen: false,
    logLevel: 'silent',
    plugins: [facadePlugin],
    resolve: {
      alias: Object.entries(facades).map(([spec, file]) => ({
        find: new RegExp(`^${spec.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}$`),
        replacement: bundleSpecifier(file),
      })),
    },
    define: {
      'process.env.NODE_ENV': '"production"',
    },
    build: {
      target: 'es2022',
      outDir: outdir,
      emptyOutDir: true,
      copyPublicDir: false,
      sourcemap: true,
      minify: false,
      reportCompressedSize: false,
      lib: {
        entry,
        formats: ['es'],
        fileName: () => 'probe-entry.js',
      },
      rollupOptions: {
        external: [],
        output: {
          preserveModules: false,
        },
      },
    },
  });
}
function errorMessage(error) {
  if (error instanceof Error && error.message) return error.message;
  if (error && typeof error === 'object' && typeof error.message === 'string') return error.message;
  return String(error);
}
const buildTools = [
  {
    name: 'vite',
    resolve: () => resolveViteEntry(project),
    build: buildWithVite,
  },
];
function detectBuildTool() {
  const errors = [];
  for (const tool of buildTools) {
    try {
      const entry = tool.resolve();
      if (entry) return { ...tool, entry };
    } catch (error) {
      errors.push(`${tool.name}: ${errorMessage(error)}`);
    }
  }
  throw new Error(`the project does not expose a supported build tool through its installed dependencies (${errors.join('; ') || 'none detected'})`);
}
try {
  const tool = detectBuildTool();
  await tool.build(tool.entry, []);
  const registrations = projectInputFiles();
  await tool.build(tool.entry, registrations);
  if (!fs.existsSync(path.join(outdir, 'probe-entry.js'))) {
    throw new Error(`the ${tool.name} build did not emit probe-entry.js`);
  }
  console.log(JSON.stringify({ status: 'ok', buildTool: tool.name, routers: config.routers.length, registrations: registrations.length }));
} catch (error) {
  console.error(errorMessage(error));
  process.exit(1);
}

"##;

#[cfg(test)]
mod tests {
    use super::write_probe_files;
    use serde_json::{Value, json};
    use std::fs;

    #[test]
    fn probe_config_carries_router_metadata_from_stacks_toml() {
        let dir = tempfile::tempdir().expect("probe dir");
        write_probe_files(
            dir.path(),
            dir.path(),
            &dir.path().join("src/main.tsx"),
            None,
            &[],
        )
        .expect("write probe files");
        let config: Value = serde_json::from_str(
            &fs::read_to_string(dir.path().join("probe-config.json")).expect("read probe-config"),
        )
        .expect("parse probe-config");
        assert_eq!(config["router"]["stackId"], "react-router");
        assert_eq!(
            config["router"]["packages"],
            json!(["react-router", "react-router-dom"])
        );
        assert_eq!(
            config["router"]["factories"],
            json!([
                "createBrowserRouter",
                "createHashRouter",
                "createMemoryRouter"
            ])
        );
        assert_eq!(config["router"]["redirectComponent"], "Navigate");
    }
}
