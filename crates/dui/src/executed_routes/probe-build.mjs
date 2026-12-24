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
