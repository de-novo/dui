// Discover Vue Router file routes without importing application modules.
import { existsSync, globSync, readFileSync } from "node:fs";
import { isAbsolute, join, relative, resolve, sep } from "node:path";

const [root] = process.argv.slice(2);
const configPath = join(root, "dui.json");
const rawProfile = existsSync(configPath) ? JSON.parse(readFileSync(configPath, "utf8")) : {};
if (!rawProfile || typeof rawProfile !== "object" || Array.isArray(rawProfile))
  throw Error("dui.json must be an object");
const profile = rawProfile;
const app = resolve(root, profile.appRoot ?? ".");
const rel = relative(root, app);
if (
  rel === ".." ||
  rel.startsWith(".." + sep) ||
  isAbsolute(rel) ||
  !existsSync(join(app, "package.json"))
)
  throw Error("appRoot must point to a package.json inside the project");

type RouteFact = { name: string; path: string; file?: string };
const excluded = new Set([
  "node_modules",
  ".git",
  ".dui",
  "dist",
  "build",
  "target",
  "coverage",
  "__tests__",
  "__fixtures__",
]);

function routeFileForName(name: string): string | undefined {
  if (name === "/") return "src/pages/index.vue";
  const clean = name.replace(/\/+$/, "");
  const parts = clean.split("/").filter(Boolean);
  if (!parts.length) return undefined;
  const last = parts.at(-1)!;
  const directory = parts.slice(0, -1).join("/");
  const base = directory ? `src/pages/${directory}` : "src/pages";
  if (last === "index") return `${base}/index.vue`;
  if (name.endsWith("/")) return `${base}/${last}/index.vue`;
  return `${base}/${last}.vue`;
}

function normalizePath(path: string): string {
  return path.startsWith("/") ? path : `/${path}`;
}

function isConcrete(path: string): boolean {
  return !path.includes("[") && !path.includes(":") && !path.includes("*");
}

type RouteFileFacts = {
  requiresAuthentication: boolean;
  layoutOnly: boolean;
  redirectTo?: string;
};

// Read only static facts from the page file. A dynamic guard or navigation call stays unknown.
function routeFileFacts(file: string | undefined): RouteFileFacts {
  const empty = { requiresAuthentication: false, layoutOnly: false };
  if (!file) return empty;
  const absolute = join(app, file);
  if (!existsSync(absolute)) return empty;
  const source = readFileSync(absolute, "utf8");
  const routeBlock = source.match(/<route(?:\s+[^>]*)?>([\s\S]*?)<\/route>/)?.[1] ?? "";
  const metaBlock = routeBlock.match(/(?:^|\n)\s*meta\s*:\s*\n([\s\S]*?)(?=\n\S|$)/)?.[1] ?? "";
  const requiresAuthentication = /^\s*auth\s*:\s*true\s*$/m.test(metaBlock);
  const template = source.match(/<template(?:\s+[^>]*)?>([\s\S]*?)<\/template>/)?.[1] ?? "";
  const templateFacts = template
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/\s+/g, "")
    .toLowerCase();
  const layoutOnly =
    /^<router-?view(?:\s[^>]*)?\/?><\/router-view>$|^<router-?view(?:\s[^>]*)?\/?>$/.test(
      templateFacts,
    );
  const redirectTo =
    source.match(/(?:router|\$router)\.(?:replace|push)\(\s*(['"])(\/[^'"]*)\1\s*\)/)?.[2] ??
    source.match(
      /(?:router|\$router)\.(?:replace|push)\(\s*\{\s*name\s*:\s*(['"])(\/[^'"]*)\1\s*\}\s*\)/,
    )?.[2];
  return { requiresAuthentication, layoutOnly, redirectTo };
}

function generatedRoutes(): RouteFact[] {
  const candidates = ["src/types/route-map.d.ts", "src/route-map.d.ts", "route-map.d.ts"];
  const file = candidates.find((candidate) => existsSync(join(app, candidate)));
  if (!file) return [];
  const source = readFileSync(join(app, file), "utf8");
  const named = source.match(/export\s+interface\s+RouteNamedMap\s*\{([\s\S]*?)\n\s*\}/);
  if (!named) return [];
  const body = named[1];
  const facts: RouteFact[] = [];
  const routePattern = /'(\/[^']*)':\s*RouteRecordInfo<\s*'\/[^']*',\s*'(\/[^']*)'/gs;
  for (const match of body.matchAll(routePattern)) {
    facts.push({ name: match[1], path: normalizePath(match[1]) });
  }
  const files = new Map<string, string[]>();
  const filePattern = /'((?:src\/)?pages\/[^']+\.vue)':\s*\{\s*routes:\s*([\s\S]*?)\n\s*views:/g;
  for (const match of source.matchAll(filePattern)) {
    files.set(
      match[1],
      [...match[2].matchAll(/'(\/[^']*)'/g)].map((name) => name[1]),
    );
  }
  for (const fact of facts) {
    for (const [page, names] of files) {
      if (names.includes(fact.name)) {
        // A parent layout file also lists its nested routes. Prefer the file whose own
        // route name exactly corresponds to its path; nested leaf files are exact matches.
        if (!fact.file || routeFileForName(fact.name) === page) fact.file = page;
      }
    }
    fact.file ??= routeFileForName(fact.name);
  }
  return facts;
}

function conventionRoutes(): RouteFact[] {
  const pages = globSync("src/pages/**/*.vue", {
    cwd: app,
    exclude: (p) => p.split(/[\\/]/).some((s) => excluded.has(s) || s.startsWith(".")),
  }).sort();
  return pages.map((page) => {
    const inner = page.replace(/^src\/pages\//, "").replace(/\.vue$/, "");
    const parts = inner.split("/").filter(Boolean);
    if (parts.at(-1) === "index") parts.pop();
    const path = "/" + parts.join("/");
    return { name: path || "/", path: normalizePath(path), file: page };
  });
}

const all = generatedRoutes();
const facts = all.length ? all : conventionRoutes();
const byPath = new Map<string, RouteFact>();
const unresolved = new Set<string>();
for (const fact of facts) {
  if (isConcrete(fact.path)) byPath.set(fact.path, fact);
  else unresolved.add(fact.path);
}
const paths = [...byPath.keys()].sort((a, b) =>
  a === "/" ? -1 : b === "/" ? 1 : a.localeCompare(b),
);
const entry = paths.includes("/") ? "/" : (paths[0] ?? profile.path ?? "/");
if (typeof entry !== "string" || !entry.startsWith("/")) {
  throw Error("entry path must be a same-origin absolute path");
}
const defaultReady = "main *, [role=main] *, h1, nav a[href], form input, canvas, article, table";
const routeFacts = new Map<string, RouteFileFacts>();
function screen(path: string) {
  const override = profile.routeOptions?.[path];
  return {
    ...(override && typeof override === "object" ? override : {}),
    path,
    cookies: override?.cookies ?? profile.cookies ?? {},
    readySelector: override?.readySelector ?? profile.readySelector ?? defaultReady,
    hasScreenAssertion: Boolean(override?.readySelector || profile.readySelector),
    ...(routeFacts.get(path)?.requiresAuthentication ? { requiresAuthentication: true } : {}),
  };
}
const routeFiles: Record<string, string> = {};
const routeModel = [];
const layouts: Record<string, unknown> = {};
const redirects: Record<string, unknown> = {};
for (const path of paths) {
  const fact = byPath.get(path)!;
  if (fact.file && existsSync(join(app, fact.file))) {
    routeFiles[path] = fact.file;
    const fileFacts = routeFileFacts(fact.file);
    routeFacts.set(path, fileFacts);
    routeModel.push({
      path,
      file: fact.file,
      name: fact.name,
      ...(fileFacts.requiresAuthentication ? { requiresAuthentication: true } : {}),
      ...(fileFacts.layoutOnly ? { layout: true } : {}),
      ...(fileFacts.redirectTo ? { redirectTo: fileFacts.redirectTo } : {}),
    });
    if (fileFacts.layoutOnly) layouts[path] = { source: fact.file };
    if (fileFacts.redirectTo) redirects[path] = { to: fileFacts.redirectTo, source: fact.file };
  } else {
    unresolved.add(`${path} (missing ${fact.file ?? "page file"})`);
  }
}
// Router-only layouts and static redirects are navigation nodes, not screens to capture.
// When the router entry itself is such a node, start the capture at the first concrete screen;
// the redirect remains explicit in screenDiscovery instead of becoming an unverifiable screen cell.
const screenPaths = paths.filter((path) => !layouts[path] && !redirects[path]);
const captureEntry = screenPaths.includes(entry) ? entry : (screenPaths[0] ?? entry);
const discoveredPaths = new Set([captureEntry, ...screenPaths]);
const extraScenarios: Record<string, unknown>[] = [];
const discoverySources: Record<string, unknown> = Object.fromEntries(
  paths.map((path) => [path, routeFiles[path] ?? { kind: "router" }]),
);
if (Array.isArray(profile.scenarios)) {
  for (const extra of profile.scenarios) {
    if (!extra || typeof extra !== "object") continue;
    const p = typeof extra.path === "string" ? extra.path : captureEntry;
    if (!p.startsWith("/")) continue;
    const hasScenarioOverride =
      typeof extra.name === "string" ||
      extra.mockResponses !== undefined ||
      extra.cookies !== undefined ||
      extra.requiredRequests !== undefined ||
      extra.responseChecks !== undefined ||
      extra.expectedApiErrors !== undefined ||
      extra.apiMode !== undefined;
    if (discoveredPaths.has(p) && !hasScenarioOverride) continue;
    discoveredPaths.add(p);
    extraScenarios.push({
      ...screen(p),
      ...extra,
      path: p,
      hasScreenAssertion: Boolean(
        extra.readySelector || profile.routeOptions?.[p]?.readySelector || profile.readySelector,
      ),
    });
    if (!(p in discoverySources)) discoverySources[p] = "dui.json";
  }
}
const config = {
  ...profile,
  appRoot: rel || ".",
  widths: profile.widths ?? [375, 1280],
  tsconfig:
    profile.tsconfig ??
    relative(
      root,
      join(app, existsSync(join(app, "tsconfig.app.json")) ? "tsconfig.app.json" : "tsconfig.json"),
    ),
  ...screen(captureEntry),
  scenarios: [
    ...screenPaths.filter((path) => path !== captureEntry).map(screen),
    ...extraScenarios,
  ],
  screenDiscovery: {
    sources: discoverySources,
    unresolved: [...unresolved].sort(),
    parseFailures: [],
    mode: paths.length ? "router" : "links",
    router: "vue-router",
    ...(routeModel.length ? { routeModel } : {}),
    ...(Object.keys(layouts).length ? { layouts } : {}),
    ...(Object.keys(redirects).length ? { redirects } : {}),
  },
};
if (profile.routeSelector !== false) {
  config.linkDefaults = {
    cookies: profile.cookies ?? {},
    readySelector: profile.readySelector ?? defaultReady,
    hasScreenAssertion: Boolean(profile.readySelector),
    ...(profile.mockResponses !== undefined ? { mockResponses: profile.mockResponses } : {}),
  };
  config.routeSelector =
    typeof profile.routeSelector === "string"
      ? profile.routeSelector
      : "main a[href], nav a[href], aside a[href], header a[href]";
} else delete config.routeSelector;
if (profile.discoverOverlays !== false) {
  (config as Record<string, unknown>).discoverOverlays = true;
}
if (config.mockPreload) config.mockPreload = resolve(root, config.mockPreload);
if (config.storageState) config.storageState = resolve(root, config.storageState);
if (config.localesDir) config.localesDir = resolve(root, config.localesDir);
if (config.rulePacks) config.rulePacks = config.rulePacks.map((p: string) => resolve(root, p));
console.log(JSON.stringify(config));
