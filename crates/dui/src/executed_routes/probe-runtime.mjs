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
