// Extract schema-v1 route inventories from framework build evidence. Host-side steps only
// detect evidence and run the project's build tool; generated or bundled route modules are
// executed solely inside dui's confined browserless worker.
import { createHash } from "node:crypto";
import {
  copyFileSync,
  cpSync,
  existsSync,
  globSync,
  mkdirSync,
  readFileSync,
  realpathSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { createRequire } from "node:module";
import { basename, dirname, join, relative, resolve } from "node:path";
import {
  extractAngularComponentNavigation,
  extractSvelteComponentNavigation,
  normalizeRoutePath,
  type ModelEdge,
  type NavigationContext,
  type RedirectEntry,
} from "./navigation.mts";

type Any = any;
type Location = { file: string; line: number; column: number; start: number; end: number };
type Extraction = { model: Any; discovery: Any };
type RouteInventoryConfig = {
  strategy?: string;
  server_manifest?: string;
  full_manifest?: string;
  client_root?: string;
  client_entry?: string;
  node_dirs?: string[];
  fallback_page_path?: string;
  server_contract_key?: string;
  source_glob?: string;
  provider_calls?: string[];
  entry_candidates?: string[];
  bundler_packages?: string[];
};
type RouteInventoryStack = {
  id: string;
  adapter?: string;
  packages?: string[];
  route_inventory?: RouteInventoryConfig;
};

const [mode, rootArg, workArg] = process.argv.slice(2);
if (!mode || !rootArg || !workArg)
  throw new Error("expected a mode, project directory, and work directory");
const root = resolve(rootArg);
const work = resolve(workArg);
const configPath = join(root, "dui.json");
const profile = existsSync(configPath) ? JSON.parse(readFileSync(configPath, "utf8")) : {};
const app = resolve(root, profile.appRoot ?? ".");
const projectRequire = createRequire(join(app, "package.json"));

function declaredServerContracts() {
  try {
    return JSON.parse(readFileSync(join(work, "server-contracts.json"), "utf8"));
  } catch {
    return {};
  }
}

function stringArray(value: unknown): string[] {
  return Array.isArray(value)
    ? value.filter((item): item is string => typeof item === "string" && item.length > 0)
    : [];
}

function loadRouteInventoryStacks(): RouteInventoryStack[] {
  const path = join(work, "stacks-metadata.json");
  if (!existsSync(path)) return [];
  try {
    const parsed = JSON.parse(readFileSync(path, "utf8"));
    if (!Array.isArray(parsed)) return [];
    return parsed.filter(
      (entry): entry is RouteInventoryStack =>
        isObject(entry) && entry.adapter === "route-inventory" && isObject(entry.route_inventory),
    );
  } catch {
    return [];
  }
}

function packageDeclaresAny(pkg: Any, packages: string[]): boolean {
  return ["dependencies", "devDependencies", "peerDependencies"].some((group) =>
    packages.some((name) => Boolean(pkg?.[group]?.[name])),
  );
}

function sha256bytes(bytes: Buffer) {
  return createHash("sha256").update(bytes).digest("hex");
}
function lineColumn(text: string, offset: number) {
  const before = text.slice(0, Math.max(0, Math.min(offset, text.length)));
  const lines = before.split(/\r?\n/);
  return { line: lines.length, column: [...lines.at(-1)!].length + 1 };
}
function location(file: string, text: string, start = 0, end = start): Location {
  const at = lineColumn(text, start);
  return {
    file,
    line: at.line,
    column: at.column,
    start: Math.max(0, Math.min(start, text.length)),
    end: Math.max(0, Math.min(end, text.length)),
  };
}
function rel(path: string) {
  return relative(app, path).replaceAll("\\", "/");
}
function normalizeRoute(path: string) {
  let out = path.startsWith("/") ? path : `/${path}`;
  while (out.includes("//")) out = out.replaceAll("//", "/");
  while (out.length > 1 && out.endsWith("/")) out = out.slice(0, -1);
  return out || "/";
}
function routeName(path: string) {
  if (path === "/") return "Home";
  const last = path.split("/").filter(Boolean).at(-1) ?? path;
  return last
    .split(/[-_]/)
    .filter(Boolean)
    .map((part) => part[0]?.toUpperCase() + part.slice(1))
    .join(" ");
}

class ModelWriter {
  files = new Map<string, Any>();
  components = new Map<string, Any>();
  componentSources = new Map<string, { file: string; exportName?: string }>();
  screens: Any[] = [];
  edges: ModelEdge[] = [];
  redirectEdges: Any[] = [];
  diagnostics: Any[] = [];
  unresolved = 0;

  file(path: string, language: string) {
    if (!path || path.startsWith("..") || path.includes("/../")) return undefined;
    const full = join(app, path);
    if (!existsSync(full)) return undefined;
    if (!this.files.has(path)) {
      const bytes = readFileSync(full);
      this.files.set(path, { path, language, sha256: sha256bytes(bytes), imports: [] });
    }
    return path;
  }

  text(path: string) {
    return existsSync(join(app, path)) ? readFileSync(join(app, path), "utf8") : "";
  }

  baseLocation(path: string): Location {
    return location(path, this.text(path), 0, 0);
  }

  component(path: string, exportName: string | undefined, reason: string) {
    const file = this.file(path, path.endsWith(".svelte") ? "svelte" : "typescript");
    if (!file) return undefined;
    const text = this.text(file);
    const name = exportName || basename(file).replace(/\.[^.]+$/, "");
    const id = `${file}#${name}`;
    const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    const at =
      text.search(
        new RegExp(`export\\s+(?:default\\s+)?(?:class|function|const)\\s+${escaped}\\b`),
      ) || 0;
    const loc = location(file, text, at < 0 ? 0 : at, at < 0 ? 0 : at);
    if (!this.components.has(id)) {
      this.components.set(id, {
        id,
        name,
        location: loc,
        slots: [],
        root: {
          kind: "placeholder",
          id: `${id}@0`,
          reason,
          subject: "unexpanded component",
          location: loc,
        },
      });
      this.componentSources.set(id, { file, exportName });
    }
    return { id, location: loc };
  }

  unresolvedComponent(route: string, path: string, reason: string) {
    this.unresolved += 1;
    const file = this.file(path, path.endsWith(".svelte") ? "svelte" : "typescript")
      ? path
      : undefined;
    const source = file ?? path;
    const loc = file
      ? this.baseLocation(file)
      : { file: source, line: 1, column: 1, start: 0, end: 0 };
    const id = `unresolved-route:${route}#route`;
    if (!this.components.has(id)) {
      this.components.set(id, {
        id,
        name: `${route} unresolved route`,
        location: loc,
        slots: [],
        root: {
          kind: "placeholder",
          id: `${id}@0`,
          reason,
          subject: "unresolved route",
          location: loc,
        },
      });
    }
    return { id, location: loc };
  }

  extractNavigation(strategy: "sveltekit" | "angular") {
    const screenByRoute = new Map<string, string>();
    for (const screen of this.screens) {
      if (typeof screen.route === "string") {
        screenByRoute.set(normalizeRoutePath(screen.route), String(screen.id));
      }
    }
    const redirectByFrom = new Map<string, RedirectEntry>();
    for (const edge of this.redirectEdges) {
      redirectByFrom.set(normalizeRoutePath(String(edge.from)), {
        from: String(edge.from),
        to: edge.to,
      });
    }
    const ctx: NavigationContext = {
      appRoot: app,
      screenByRoute,
      redirectByFrom,
      registerFile: (path, language) => this.file(path, language),
      readText: (path) => this.text(path),
    };
    for (const id of [...this.componentSources.keys()].sort()) {
      const meta = this.componentSources.get(id)!;
      const extracted =
        strategy === "sveltekit"
          ? extractSvelteComponentNavigation(id, meta.file, ctx)
          : extractAngularComponentNavigation(id, meta.file, meta.exportName, ctx);
      this.edges.push(...extracted);
    }
  }

  finish(extractor: string) {
    const sort = (rows: Any[], key: string) =>
      rows.sort((a, b) => {
        const left = String(a[key]);
        const right = String(b[key]);
        return left < right ? -1 : left > right ? 1 : 0;
      });
    return {
      schemaVersion: 1,
      extractor: { name: extractor, version: "1" },
      files: sort([...this.files.values()], "path"),
      screens: sort(this.screens, "id"),
      components: sort([...this.components.values()], "id"),
      ...(this.edges.length ? { edges: sort(this.edges, "id") } : {}),
      ...(this.redirectEdges.length ? { redirectEdges: sort(this.redirectEdges, "id") } : {}),
      diagnostics: this.diagnostics,
    };
  }
}

function svelteSourceForNode(index: number, nodeDirs: string[]) {
  const generated = nodeDirs.map((dir) => join(app, dir, `${index}.js`));
  for (const file of generated) {
    if (!existsSync(file)) continue;
    const text = readFileSync(file, "utf8");
    const match = text.match(
      /export\s*\{\s*default\s+as\s+component\s*\}\s*from\s*["']([^"']+\.svelte)["']/,
    );
    if (!match) continue;
    const absolute = resolve(dirname(file), match[1]);
    const relativePath = rel(absolute);
    if (existsSync(join(app, relativePath))) return relativePath;
  }
  return undefined;
}

function sveltePath(id: string) {
  const parts = id
    .split("/")
    .filter(Boolean)
    .filter((part) => !/^\(.*\)$/.test(part));
  return normalizeRoute(`/${parts.join("/")}`);
}

function probeEntrySource(config: Any) {
  return `const config = ${JSON.stringify(config).replace(/</g, "\\u003c")};\n${PROBE_BODY}`;
}

function writeProbe(artifactRoot: string, config: Any) {
  mkdirSync(artifactRoot, { recursive: true });
  writeFileSync(join(artifactRoot, "probe-entry.js"), probeEntrySource(config));
}

function finishPrepare(framework: string, artifactRoot: string, evidence: string, config: Any) {
  writeProbe(artifactRoot, config);
  const preparation = {
    framework,
    artifactRoot,
    module: "/probe-entry.js",
    evidence,
    config,
    serverContract: config.serverContract ?? null,
  };
  writeFileSync(join(work, "prepare.json"), JSON.stringify({ status: "ok", preparation }));
  return preparation;
}

function prepareSvelteKit(spec: RouteInventoryConfig) {
  const serverManifestRel = String(spec.server_manifest ?? "");
  const fullManifestRel = String(spec.full_manifest ?? "");
  const clientRootRel = String(spec.client_root ?? "");
  const clientEntryRel = String(spec.client_entry ?? "");
  const clientAppRel = `${clientRootRel}/${clientEntryRel}`;
  const nodeDirs = stringArray(spec.node_dirs);
  const fallbackPagePath = String(spec.fallback_page_path ?? "");
  const serverContractKey = String(spec.server_contract_key ?? "");
  const serverManifest = join(app, serverManifestRel);
  const clientRoot = join(app, clientRootRel);
  const clientApp = join(clientRoot, clientEntryRel);
  if (!existsSync(serverManifest) && !existsSync(clientApp))
    throw new Error(
      `framework route inventory requires a completed project build: neither ${serverManifestRel} nor ${clientAppRel} exists`,
    );
  const artifactRoot = join(work, "artifact");
  const target = join(artifactRoot, "target");
  mkdirSync(target, { recursive: true });
  let kind: string;
  let targetModule: string;
  let evidence: string;
  if (existsSync(serverManifest)) {
    const manifestName = basename(serverManifestRel);
    copyFileSync(serverManifest, join(target, manifestName));
    kind = "server-manifest";
    targetModule = `./target/${manifestName}`;
    evidence = serverManifestRel;
  } else {
    cpSync(clientRoot, target, { recursive: true });
    kind = "client-dictionary";
    targetModule = `./target/${clientEntryRel}`;
    evidence = clientAppRel;
  }
  const serverContract = serverContractKey
    ? (declaredServerContracts()[serverContractKey] ?? null)
    : null;
  // A static deployment can remove every page from the serving manifest.
  // Copy only the companion produced in the same build directory. Its module
  // is evaluated by the confined probe, never by this host process.
  const fullName = basename(fullManifestRel);
  const full = fullName ? join(dirname(serverManifest), fullName) : "";
  let fullModule: string | undefined;
  if (
    kind === "server-manifest" &&
    full &&
    existsSync(full) &&
    realpathSync(serverManifest) === join(realpathSync(app), serverManifestRel) &&
    realpathSync(full) === join(realpathSync(app), fullManifestRel) &&
    statSync(full).isFile()
  ) {
    copyFileSync(full, join(target, fullName));
    fullModule = `./target/${fullName}`;
  }
  const config = {
    framework: "sveltekit",
    kind,
    targetModule,
    serverContract,
    fullModule,
    fullManifestRel,
    nodeDirs,
    fallbackPagePath,
  };
  return finishPrepare("sveltekit", artifactRoot, evidence, config);
}

function resolveTsImport(fromFile: string, spec: string) {
  if (!spec.startsWith(".")) return undefined;
  const base = resolve(app, dirname(fromFile), spec);
  for (const candidate of [
    base,
    `${base}.ts`,
    `${base}.tsx`,
    join(base, "index.ts"),
    join(base, "index.tsx"),
  ]) {
    if (existsSync(candidate) && statSync(candidate).isFile() && candidate.startsWith(app))
      return rel(candidate);
  }
  return undefined;
}

function findAngularRoutesEntry(spec: RouteInventoryConfig) {
  const sourceGlob = String(spec.source_glob ?? "src/**/*.ts");
  const providerCalls = stringArray(spec.provider_calls);
  const entryCandidates = stringArray(spec.entry_candidates);
  const tsFiles = globSync(sourceGlob, {
    cwd: app,
    exclude: (path: string) => path.includes("node_modules") || /\.(spec|test)\.ts$/.test(path),
  }).sort();
  for (const file of tsFiles) {
    const text = readFileSync(join(app, file), "utf8");
    for (const call of providerCalls) {
      const escaped = call.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
      const provide = text.match(new RegExp(`${escaped}\\s*\\(\\s*([A-Za-z_$][\\w$]*)`));
      if (!provide) continue;
      const importRe = new RegExp(
        `import\\s*\\{[^}]*\\b${provide[1]}\\b[^}]*\\}\\s*from\\s*["']([^"']+)["']`,
      );
      const specPath = text.match(importRe)?.[1];
      const resolved = specPath && resolveTsImport(file, specPath);
      if (resolved) return resolved;
    }
  }
  for (const candidate of entryCandidates) {
    if (existsSync(join(app, candidate))) return candidate;
  }
  return undefined;
}

function looksLikeRouteModule(file: string) {
  try {
    return /export\s+(?:const|let|var)\s+routes\b|export\s+default\s+routes\b/.test(
      readFileSync(file, "utf8"),
    );
  } catch {
    return false;
  }
}

function packageRequire(packageName: string) {
  try {
    let directory = dirname(projectRequire.resolve(packageName));
    for (;;) {
      const manifest = join(directory, "package.json");
      if (existsSync(manifest)) {
        try {
          if (JSON.parse(readFileSync(manifest, "utf8")).name === packageName)
            return createRequire(manifest);
        } catch {}
      }
      const parent = dirname(directory);
      if (parent === directory) return undefined;
      directory = parent;
    }
  } catch {
    return undefined;
  }
}

function projectEsbuild(bundlerPackages: string[]) {
  try {
    return projectRequire("esbuild");
  } catch {
    for (const packageName of bundlerPackages) {
      const nested = packageRequire(packageName);
      if (!nested) continue;
      try {
        return nested("esbuild");
      } catch {}
    }
    return undefined;
  }
}

function angularSourceFiles() {
  const excluded = (path: string) =>
    path.includes("node_modules") ||
    path.startsWith("dist/") ||
    path.startsWith("build/") ||
    path.startsWith("coverage/") ||
    path.startsWith(".angular/");
  return [
    ...new Set([
      ...globSync("**/*.ts", { cwd: app, exclude: excluded }),
      ...globSync("**/*.tsx", { cwd: app, exclude: excluded }),
    ]),
  ].sort();
}

function outputArtifactFile(outdir: string, key: string) {
  const absolute = resolve(process.cwd(), key);
  const file = relative(outdir, absolute).replaceAll("\\", "/");
  if (!file || file === ".." || file.startsWith("../") || file.startsWith("/")) return undefined;
  return file;
}

function outputEntryPoint(value: Any) {
  if (!value?.entryPoint) return undefined;
  const absolute = resolve(process.cwd(), String(value.entryPoint));
  const file = rel(absolute);
  if (!file || file === ".." || file.startsWith("../")) return undefined;
  return file;
}

function isObject(value: unknown): value is Record<string, Any> {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

function mergeBuildOptions(base: Record<string, Any>, overlay: Record<string, Any>) {
  const merged: Record<string, Any> = { ...base };
  for (const [key, value] of Object.entries(overlay)) {
    if (isObject(merged[key]) && isObject(value)) {
      merged[key] = mergeBuildOptions(merged[key], value);
    } else {
      merged[key] = value;
    }
  }
  return merged;
}

function normalizeSetupModules(raw: unknown): string[] {
  if (typeof raw === "string") {
    const trimmed = raw.trim();
    return trimmed ? [trimmed] : [];
  }
  if (!Array.isArray(raw)) return [];
  const out: string[] = [];
  for (const entry of raw) {
    if (typeof entry !== "string") continue;
    const trimmed = entry.trim();
    if (trimmed && out.indexOf(trimmed) === -1) out.push(trimmed);
  }
  return out;
}

function readJsonPath(rootObj: Record<string, Any>, dotPath: string): unknown {
  let current: unknown = rootObj;
  for (const segment of dotPath.split(".").filter(Boolean)) {
    if (!isObject(current)) return undefined;
    current = current[segment];
  }
  return current;
}

function effectiveBuildOptions(
  buildTarget: Record<string, Any>,
  spec: Record<string, Any>,
): Record<string, Any> {
  const optionsKey = String(spec.options_path ?? "");
  const defaultConfigKey = String(spec.default_configuration_path ?? "");
  const configurationsKey = String(spec.configurations_path ?? "");
  const rawOptions = optionsKey ? readJsonPath(buildTarget, optionsKey) : undefined;
  let options: Record<string, Any> = isObject(rawOptions) ? { ...rawOptions } : {};
  const rawDefault = defaultConfigKey ? readJsonPath(buildTarget, defaultConfigKey) : undefined;
  const defaultConfig = typeof rawDefault === "string" ? rawDefault : "";
  const rawConfigs = configurationsKey ? readJsonPath(buildTarget, configurationsKey) : undefined;
  const configurations = isObject(rawConfigs) ? rawConfigs : {};
  for (const name of defaultConfig
    .split(",")
    .map((part) => part.trim())
    .filter(Boolean)) {
    const overlay = configurations[name];
    if (isObject(overlay)) options = mergeBuildOptions(options, overlay);
  }
  return options;
}

// Route-record field meanings declared in stacks.toml (`[stack.route_records]`), selected by
// the stack's package evidence. No router field name is written in this adapter.
function routeRecordSpec(pkg: Any): Record<string, Any> | undefined {
  const path = join(work, "route-records.json");
  if (!existsSync(path)) return undefined;
  let specs: Any;
  try {
    specs = JSON.parse(readFileSync(path, "utf8"));
  } catch {
    return undefined;
  }
  if (!Array.isArray(specs)) return undefined;
  const declared = (name: string) =>
    ["dependencies", "devDependencies", "peerDependencies"].some((group) => pkg?.[group]?.[name]);
  return specs.find(
    (spec) =>
      isObject(spec) &&
      Array.isArray(spec.packages) &&
      spec.packages.some((name: unknown) => typeof name === "string" && declared(name)),
  );
}

function loadStackBuildConfigSpecs(): Array<Record<string, Any>> {
  const path = join(work, "build-configs.json");
  if (!existsSync(path)) return [];
  try {
    const parsed = JSON.parse(readFileSync(path, "utf8"));
    return Array.isArray(parsed) ? parsed.filter(isObject) : [];
  } catch {
    return [];
  }
}

function findBuildTarget(
  entry: Record<string, Any>,
  targetPaths: string[],
): Record<string, Any> | undefined {
  for (const dotPath of targetPaths) {
    const candidate = readJsonPath(entry, dotPath);
    if (isObject(candidate)) return candidate;
  }
  return undefined;
}

function readDeclaredSetupModules(): {
  configFile?: string;
  projectName?: string;
  specifiers: string[];
} {
  for (const spec of loadStackBuildConfigSpecs()) {
    const files = Array.isArray(spec.files)
      ? spec.files.filter((item): item is string => typeof item === "string" && item.length > 0)
      : [];
    const targetPaths = Array.isArray(spec.build_target_paths)
      ? spec.build_target_paths.filter((item): item is string => typeof item === "string")
      : [];
    const setupPath = String(spec.setup_modules_path ?? "");
    if (!files.length || !targetPaths.length || !setupPath) continue;
    const projectsPath = String(spec.projects_path ?? "");
    const defaultProjectPath = String(spec.default_project_path ?? "");
    const projectTypePath = String(spec.project_type_path ?? "");
    const projectRootPath = String(spec.project_root_path ?? "");
    const excludedProjectTypes = Array.isArray(spec.excluded_project_types)
      ? spec.excluded_project_types.filter((item): item is string => typeof item === "string")
      : [];

    for (const configFile of files) {
      const full = join(app, configFile);
      if (!existsSync(full)) continue;
      let parsed: Any;
      try {
        parsed = JSON.parse(readFileSync(full, "utf8"));
      } catch {
        continue;
      }
      if (!isObject(parsed)) continue;
      const projectsValue = projectsPath ? readJsonPath(parsed, projectsPath) : undefined;
      if (isObject(projectsValue)) {
        const rawDefaultProject = defaultProjectPath
          ? readJsonPath(parsed, defaultProjectPath)
          : undefined;
        const defaultProject =
          typeof rawDefaultProject === "string" ? rawDefaultProject : undefined;
        const candidates: Array<{
          name: string;
          isDefault: boolean;
          isRoot: boolean;
          specifiers: string[];
        }> = [];
        for (const name of Object.keys(projectsValue).sort()) {
          const entry = projectsValue[name];
          if (!isObject(entry)) continue;
          const projectType = projectTypePath ? readJsonPath(entry, projectTypePath) : undefined;
          if (typeof projectType === "string" && excludedProjectTypes.indexOf(projectType) !== -1)
            continue;
          const buildTarget = findBuildTarget(entry, targetPaths);
          if (!buildTarget) continue;
          const options = effectiveBuildOptions(buildTarget, spec);
          const rawRoot = projectRootPath ? readJsonPath(entry, projectRootPath) : "";
          const rootValue = typeof rawRoot === "string" ? rawRoot.trim() : "";
          candidates.push({
            name,
            isDefault: defaultProject === name,
            isRoot: rootValue === "" || rootValue === ".",
            specifiers: normalizeSetupModules(readJsonPath(options, setupPath)),
          });
        }
        if (!candidates.length) continue;
        candidates.sort((a, b) => {
          if (a.isDefault !== b.isDefault) return a.isDefault ? -1 : 1;
          if (a.isRoot !== b.isRoot) return a.isRoot ? -1 : 1;
          return a.name < b.name ? -1 : a.name > b.name ? 1 : 0;
        });
        const chosen = candidates[0]!;
        return { configFile, projectName: chosen.name, specifiers: chosen.specifiers };
      }
      const singleTarget = findBuildTarget(parsed, targetPaths);
      if (singleTarget) {
        const options = effectiveBuildOptions(singleTarget, spec);
        return {
          configFile,
          projectName: typeof parsed.name === "string" ? parsed.name : undefined,
          specifiers: normalizeSetupModules(readJsonPath(options, setupPath)),
        };
      }
    }
  }
  return { specifiers: [] };
}

function resolveLocalSetupFile(specifier: string): string | undefined {
  const base = resolve(app, specifier);
  const insideApp = (candidate: string) =>
    (candidate === app || candidate.startsWith(`${app}/`) || candidate.startsWith(`${app}\\`)) &&
    existsSync(candidate) &&
    statSync(candidate).isFile();
  for (const candidate of [
    base,
    `${base}.ts`,
    `${base}.tsx`,
    `${base}.js`,
    `${base}.mjs`,
    `${base}.cjs`,
  ]) {
    if (insideApp(candidate)) return candidate;
  }
  return undefined;
}

async function bundleDeclaredSetupModules(
  esbuild: Any,
  artifactRoot: string,
  specifiers: string[],
) {
  const setupModules: Array<{ specifier: string; module: string }> = [];
  const setupDiagnostics: Array<{ specifier: string; message: string }> = [];
  for (let i = 0; i < specifiers.length; i += 1) {
    const specifier = specifiers[i]!;
    const moduleName = `setup-${i}.js`;
    const outfile = join(artifactRoot, moduleName);
    const localFile = resolveLocalSetupFile(specifier);
    try {
      await esbuild.build({
        ...(localFile
          ? { entryPoints: [localFile] }
          : {
              stdin: {
                contents: `import ${JSON.stringify(specifier)};\n`,
                resolveDir: app,
                loader: "ts",
              },
            }),
        absWorkingDir: app,
        bundle: true,
        format: "esm",
        platform: "browser",
        target: "es2022",
        outfile,
        write: true,
        sourcemap: false,
        minify: false,
        treeShaking: false,
        logLevel: "silent",
      });
      setupModules.push({ specifier, module: `./${moduleName}` });
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      setupDiagnostics.push({ specifier, message });
    }
  }
  return { setupModules, setupDiagnostics };
}

async function prepareAngular(spec: RouteInventoryConfig, pkg: Any) {
  const entry = findAngularRoutesEntry(spec);
  if (!entry)
    throw new Error("router package is installed, but no route configuration entry was found");
  const esbuild = projectEsbuild(stringArray(spec.bundler_packages));
  if (!esbuild) {
    throw new Error(
      "the project build toolchain does not expose esbuild for route-config execution",
    );
  }
  const artifactRoot = join(work, "artifact");
  mkdirSync(artifactRoot, { recursive: true });
  const declaredSetup = readDeclaredSetupModules();
  const { setupModules, setupDiagnostics } = await bundleDeclaredSetupModules(
    esbuild,
    artifactRoot,
    declaredSetup.specifiers,
  );
  const plugin = {
    name: "dui-route-inventory-dynamic-imports",
    setup(build: Any) {
      build.onResolve({ filter: /^\./ }, (args: Any) => {
        if (args.kind !== "dynamic-import") return undefined;
        const base = resolve(dirname(args.importer), args.path);
        const target = [base, `${base}.ts`, `${base}.tsx`, join(base, "index.ts")].find(
          (candidate) => existsSync(candidate) && statSync(candidate).isFile(),
        );
        if (target && looksLikeRouteModule(target)) return undefined;
        return { path: args.path, external: true };
      });
    },
  };
  const built = await esbuild.build({
    entryPoints: [join(app, entry)],
    bundle: true,
    splitting: true,
    format: "esm",
    platform: "browser",
    target: "es2022",
    outdir: artifactRoot,
    write: true,
    metafile: true,
    sourcemap: false,
    minify: false,
    treeShaking: false,
    logLevel: "silent",
    plugins: [plugin],
  });
  const outputs: Record<string, { entryPoint?: string }> = {};
  for (const [key, value] of Object.entries(built.metafile.outputs)) {
    const artifactFile = outputArtifactFile(artifactRoot, key);
    if (!artifactFile) continue;
    outputs[artifactFile] = { entryPoint: outputEntryPoint(value) };
  }
  const expectedEntry = resolve(app, entry).replaceAll("\\", "/");
  const outputRows = Object.entries(built.metafile.outputs).filter(
    ([, value]: Any) => value.entryPoint,
  );
  const outputKey = (
    outputRows.find(
      ([, value]: Any) =>
        resolve(process.cwd(), String(value.entryPoint)).replaceAll("\\", "/") === expectedEntry,
    ) ?? outputRows.find(([key]) => !basename(String(key)).startsWith("chunk-"))
  )?.[0];
  const entryModule = outputKey ? outputArtifactFile(artifactRoot, outputKey) : undefined;
  if (!entryModule)
    throw new Error("route configuration build did not emit the configured entry module");
  const config = {
    framework: "angular",
    entry,
    targetModule: `./${entryModule}`,
    entryModule,
    outputs,
    sourceFiles: angularSourceFiles(),
    setupConfigFile: declaredSetup.configFile,
    setupModules,
    setupDiagnostics,
    routeRecords: routeRecordSpec(pkg) ?? null,
  };
  return finishPrepare("angular", artifactRoot, entry, config);
}

function executionEvidenceDiscovery() {
  try {
    const evidence = JSON.parse(readFileSync(join(work, "execution-evidence.json"), "utf8"));
    const out: Any = {};
    if (evidence.network && typeof evidence.network === "object") out.network = evidence.network;
    if (Array.isArray(evidence.errors) && evidence.errors.length) out.errors = evidence.errors;
    return Object.keys(out).length ? out : undefined;
  } catch {
    return undefined;
  }
}

function probeFailure(probe: Any) {
  if (probe?.status === "ok") return undefined;
  return probe?.error || probe?.message || "the confined route probe did not produce evidence";
}

// The public route set and the complete table must independently name a
// single static page. Never synthesize a template parameter or use a second
// page to replace an existing server route.
function supplementPrerendered(rows: Any[], evidence: Any) {
  const existing = new Set(rows.map((row) => sveltePath(String(row.id))));
  const candidates = new Map<string, Any[]>();
  for (const page of evidence.pages) {
    if (!page.id.startsWith("/") || page.id.includes("//")) continue;
    const path = sveltePath(page.id);
    const matches = candidates.get(path) ?? [];
    matches.push(page);
    candidates.set(path, matches);
  }
  const added: string[] = [];
  const unresolved: string[] = [];
  for (const route of new Set<string>(evidence.paths)) {
    const path = normalizeRoute(route);
    if (existing.has(path)) continue;
    const matches = candidates.get(path);
    if (
      !route.startsWith("/") ||
      route.includes("//") ||
      /[?#*:<>[\]\\]/.test(route) ||
      route.split("/").some((segment) => segment === "." || segment === "..") ||
      matches?.length !== 1 ||
      !Number.isSafeInteger(matches[0].leaf) ||
      matches[0].leaf < 0
    ) {
      unresolved.push(route);
      continue;
    }
    rows.push(matches[0]);
    existing.add(path);
    added.push(path);
  }
  return { added, unresolved, reason: evidence.reason };
}

function finalizeSvelteKit(preparation: Any, probe: Any): Extraction {
  const failed = probeFailure(probe);
  if (failed) throw new Error(`framework route inventory execution failed: ${failed}`);
  const rows = probe.result?.rows;
  if (!Array.isArray(rows))
    throw new Error("confined route probe produced no SvelteKit route rows");
  const supplement = probe.result.prerendered
    ? supplementPrerendered(rows, probe.result.prerendered)
    : undefined;
  if (!rows.length)
    throw new Error(
      `framework-generated route table in ${preparation.evidence} has no pages` +
        (supplement ? ": " + (supplement.reason ?? "no unique prerendered page") : ""),
    );
  const writer = new ModelWriter();
  for (const route of supplement?.unresolved ?? []) {
    writer.diagnostics.push({
      code: "unresolved-route",
      message:
        route + ": " + (supplement?.reason ?? "no unique prerendered page in the full route table"),
      location: null,
    });
  }
  const nodeDirs = stringArray(preparation.config?.nodeDirs);
  const fallbackPagePath = String(preparation.config?.fallbackPagePath ?? "");
  const fullManifestRel = String(preparation.config?.fullManifestRel ?? "");
  const routeMatchers: Any = {};
  const missing: string[] = [];
  for (const row of rows) {
    const path = sveltePath(String(row.id));
    const dynamic = path.includes("[") || path.includes(":") || path.includes("*");
    if (row.matcher && typeof row.matcher === "object") {
      routeMatchers[path] = { ...row.matcher, page: path };
    }
    const leafSource = Number.isInteger(row.leaf)
      ? svelteSourceForNode(Number(row.leaf), nodeDirs)
      : undefined;
    const leaf = leafSource
      ? writer.component(
          leafSource,
          undefined,
          "Svelte component expansion is not implemented; this is route inventory evidence",
        )
      : writer.unresolvedComponent(
          path,
          fallbackPagePath,
          "generated route node does not identify a readable page component",
        );
    if (!leafSource) missing.push(String(row.id));
    const chain: string[] = [];
    for (const layoutIndex of Array.isArray(row.layouts) ? row.layouts : []) {
      if (!Number.isInteger(layoutIndex)) continue;
      const source = svelteSourceForNode(Number(layoutIndex), nodeDirs);
      if (!source) continue;
      const component = writer.component(
        source,
        undefined,
        "Svelte layout expansion is not implemented; this is route inventory evidence",
      );
      if (component && component.id !== leaf?.id && !chain.includes(component.id))
        chain.push(component.id);
    }
    writer.screens.push({
      id: `route:${path}`,
      name: routeName(path),
      ...(dynamic ? { routeTemplate: path } : { route: path }),
      component: leaf!.id,
      ...(chain.length ? { layoutChain: chain } : {}),
      origin: "syntax",
      location: leaf!.location,
    });
  }
  for (const routeId of missing) {
    writer.diagnostics.push({
      code: "unresolved-route",
      message: `${routeId}: generated route node does not identify a readable page component`,
      location: null,
    });
  }
  writer.extractNavigation("sveltekit");
  const discovery: Any = {
    kind: "framework-route-inventory",
    evidence: preparation.evidence,
    ...(supplement
      ? {
          prerendered: {
            ...supplement,
            evidence: preparation.config.fullModule ? fullManifestRel : null,
          },
        }
      : {}),
    execution: "confined-browserless-worker",
    serverContract: preparation.serverContract ?? null,
    routeMatchers,
    declared: writer.screens.length,
    unresolved: writer.unresolved,
    navigation: {
      declared: writer.edges.length,
      resolved: writer.edges.filter((edge) => edge.to.kind === "screen").length,
      unresolved: writer.edges.filter((edge) => edge.to.kind !== "screen").length,
    },
    limitations: [
      "Route inventory comes from the framework-generated build manifest executed in dui's confined browserless worker. Component templates are represented as unresolved placeholders until a Svelte language adapter exists.",
      "Dynamic route parameters are route templates; no parameter values are invented.",
      "Only statically provable internal literal links are resolved into navigation edges; dynamic, parameterized, relative, and script-only navigation declarations remain explicitly unresolved.",
    ],
  };
  const executionEvidence = executionEvidenceDiscovery();
  if (executionEvidence) discovery.confinedExecution = executionEvidence;
  return {
    model: writer.finish("dui-route-inventory-sveltekit"),
    discovery,
  };
}

function normalizeRouteText(route: string): string {
  const withSlash = route.startsWith("/") ? route : `/${route}`;
  const collapsed = withSlash.replace(/\/+/g, "/");
  return collapsed.length > 1 ? collapsed.replace(/\/+$/, "") : collapsed;
}

function concreteRoute(route: string): boolean {
  return (
    route.startsWith("/") &&
    !/[*#?]/.test(route) &&
    !route.split("/").some((segment) => segment.startsWith(":"))
  );
}

function finalizeAngular(preparation: Any, probe: Any): Extraction {
  const failed = probeFailure(probe);
  if (failed) throw new Error(`framework route inventory execution failed: ${failed}`);
  const result = probe.result;
  if (!result || !Array.isArray(result.screens))
    throw new Error("confined route probe produced no Angular route walk");
  const entry = String(result.entry ?? preparation.config?.entry ?? preparation.evidence);
  const writer = new ModelWriter();
  writer.file(entry, "typescript");
  const locationFor = (moduleFile: unknown) => {
    if (typeof moduleFile !== "string" || !moduleFile) return null;
    writer.file(moduleFile, "typescript");
    return writer.baseLocation(moduleFile);
  };
  for (const diagnostic of Array.isArray(preparation.config?.setupDiagnostics)
    ? preparation.config.setupDiagnostics
    : []) {
    writer.diagnostics.push({
      code: "setup-module-unavailable",
      message: `${String(diagnostic.specifier ?? "setup")}: declared global setup module could not be bundled: ${String(diagnostic.message ?? "unknown error")}`,
      location: null,
    });
  }
  for (const diagnostic of Array.isArray(probe.setupErrors) ? probe.setupErrors : []) {
    writer.diagnostics.push({
      code: "setup-module-unavailable",
      message: `${String(diagnostic.specifier ?? "setup")}: declared global setup module failed during evaluation: ${String(diagnostic.error ?? "unknown error")}`,
      location: null,
    });
  }
  for (const diagnostic of Array.isArray(result.diagnostics) ? result.diagnostics : []) {
    writer.diagnostics.push({
      code: String(diagnostic.code ?? "unresolved-route"),
      message: String(diagnostic.message ?? "route could not be resolved"),
      location: locationFor(diagnostic.moduleFile),
    });
  }
  writer.unresolved += Number.isInteger(result.depthUnresolved)
    ? Number(result.depthUnresolved)
    : 0;
  const componentReason =
    "Angular component expansion is not implemented; this is route inventory evidence";
  for (const row of result.screens) {
    const screenRoute = String(row.route ?? "/");
    const moduleFile = String(row.moduleFile ?? entry);
    const own = row.component
      ? writer.component(String(row.component.file), row.component.exportName, componentReason)
      : undefined;
    const chain: string[] = [];
    for (const ref of Array.isArray(row.layoutChain) ? row.layoutChain : []) {
      if (!ref?.file) continue;
      const component = writer.component(String(ref.file), ref.exportName, componentReason);
      if (component) chain.push(component.id);
    }
    const reason = row.reason || "executed route does not expose a provable component";
    const component = own ?? writer.unresolvedComponent(screenRoute, moduleFile, String(reason));
    writer.screens.push({
      id: `route:${screenRoute}`,
      name: own ? routeName(screenRoute) : `${routeName(screenRoute)} (unresolved)`,
      ...(row.template ? { routeTemplate: screenRoute } : { route: screenRoute }),
      component: component.id,
      ...(chain.length ? { layoutChain: chain } : {}),
      origin: "syntax",
      location: component.location,
    });
  }
  const screenRoutes = new Set(
    writer.screens
      .filter((screen) => typeof screen.route === "string")
      .map((screen) => normalizeRouteText(String(screen.route))),
  );
  const evidence = String(preparation.config?.routeRecords?.redirect_evidence ?? "");
  const seen = new Set<string>();
  for (const row of Array.isArray(result.redirectEdges) ? result.redirectEdges : []) {
    const from = normalizeRouteText(String(row.from ?? ""));
    // A redirect source must be one concrete route that no screen also declares; anything
    // else stays the diagnostic the walk already recorded.
    if (!evidence || !concreteRoute(from) || screenRoutes.has(from) || seen.has(from)) continue;
    seen.add(from);
    const target = typeof row.to === "string" ? normalizeRouteText(row.to) : undefined;
    writer.redirectEdges.push({
      id: `redirect:${from}`,
      from,
      to:
        target && concreteRoute(target)
          ? { kind: "route", route: target }
          : {
              kind: "unresolved",
              reason: target
                ? `declared target ${target} is a route template; parameter values are not invented`
                : String(
                    row.reason ?? "the declared redirect target is computed at navigation time",
                  ),
            },
      origin: "syntax",
      evidence,
      location: locationFor(row.moduleFile) ?? writer.baseLocation(entry),
    });
  }
  if (!writer.screens.length)
    throw new Error("executed router configuration did not declare any screens");
  writer.extractNavigation("angular");
  const discovery: Any = {
    kind: "framework-route-inventory",
    evidence: entry,
    execution: "confined-browserless-worker",
    declared: writer.screens.length,
    unresolved: writer.unresolved,
    redirects: Number.isInteger(result.redirects) ? result.redirects : 0,
    unsupported: Number.isInteger(result.unsupported) ? result.unsupported : 0,
    navigation: {
      declared: writer.edges.length,
      resolved: writer.edges.filter((edge) => edge.to.kind === "screen").length,
      unresolved: writer.edges.filter((edge) => edge.to.kind !== "screen").length,
    },
    limitations: [
      "The route configuration module graph was bundled with the project's installed build dependency and executed in dui's confined browserless worker. Lazy route modules were executed inside that worker; component rendering remains an unresolved placeholder until an Angular language adapter exists.",
      "Parameterized routes are route templates; no parameter values are invented. Declared redirects are redirect edges and wildcard routes are diagnostics; neither is a screen.",
      "Only statically provable internal literal routerLink and anchor declarations are resolved into navigation edges; dynamic, parameterized, relative, and script-only navigation calls remain explicitly unresolved.",
    ],
  };
  const executionEvidence = executionEvidenceDiscovery();
  if (executionEvidence) discovery.confinedExecution = executionEvidence;
  return {
    model: writer.finish("dui-route-inventory-angular"),
    discovery,
  };
}

async function prepare() {
  const pkgPath = join(app, "package.json");
  const pkg = existsSync(pkgPath) ? JSON.parse(readFileSync(pkgPath, "utf8")) : {};
  for (const stack of loadRouteInventoryStacks()) {
    const packages = stringArray(stack.packages);
    if (!packages.length || !packageDeclaresAny(pkg, packages)) continue;
    const spec = stack.route_inventory ?? {};
    try {
      const result =
        spec.strategy === "sveltekit"
          ? prepareSvelteKit(spec)
          : spec.strategy === "angular"
            ? await prepareAngular(spec, pkg)
            : undefined;
      if (result) {
        console.log(JSON.stringify({ status: "ok", preparation: result }));
        return;
      }
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      console.log(JSON.stringify({ status: "error", message }));
      return;
    }
  }
  console.log(JSON.stringify({ status: "unsupported" }));
}

function finalize() {
  try {
    const prepared = JSON.parse(readFileSync(join(work, "prepare.json"), "utf8"));
    const preparation = prepared.preparation;
    const probe = JSON.parse(readFileSync(join(work, "probe.json"), "utf8"));
    const result =
      preparation.framework === "sveltekit"
        ? finalizeSvelteKit(preparation, probe)
        : preparation.framework === "angular"
          ? finalizeAngular(preparation, probe)
          : undefined;
    if (!result) throw new Error("unsupported prepared framework route inventory");
    console.log(JSON.stringify({ status: "ok", ...result }));
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    console.log(JSON.stringify({ status: "error", message }));
  }
}

const PROBE_BODY = String.raw`
function dirnameModule(file) {
  const index = String(file || '').lastIndexOf('/');
  return index < 0 ? '' : String(file).slice(0, index);
}
function normalizeModulePath(value) {
  const parts = [];
  for (const part of String(value || '').split('/')) {
    if (!part || part === '.') continue;
    if (part === '..') {
      if (!parts.length) return undefined;
      parts.pop();
      continue;
    }
    parts.push(part);
  }
  return parts.join('/');
}
function relativeModule(fromFile, spec) {
  if (typeof spec !== 'string' || !spec.startsWith('.')) return undefined;
  const directory = dirnameModule(fromFile);
  return normalizeModulePath((directory ? directory + '/' : '') + spec);
}
const sourceFiles = new Set(Array.isArray(config.sourceFiles) ? config.sourceFiles : []);
const outputs = config.outputs && typeof config.outputs === 'object' ? config.outputs : {};
function resolveTsImport(fromFile, spec) {
  const base = relativeModule(fromFile, spec);
  if (!base) return undefined;
  for (const candidate of [base, base + '.ts', base + '.tsx', base + '/index.ts', base + '/index.tsx']) {
    if (sourceFiles.has(candidate)) return candidate;
  }
  return undefined;
}
function artifactKey(spec, moduleInfo) {
  if (!moduleInfo || !moduleInfo.bundle) return undefined;
  return relativeModule(moduleInfo.bundle, spec);
}
function generatedInput(spec, moduleInfo) {
  const key = artifactKey(spec, moduleInfo);
  const output = key ? outputs[key] : undefined;
  return output && typeof output.entryPoint === 'string' ? { source: output.entryPoint, bundle: key } : undefined;
}
function moduleForSpec(spec, moduleInfo) {
  const source = resolveTsImport(moduleInfo.source, spec);
  if (source) return { source, bundle: undefined };
  return generatedInput(spec, moduleInfo);
}
function normalizeRoute(path) {
  let out = path.startsWith('/') ? path : '/' + path;
  while (out.includes('//')) out = out.replaceAll('//', '/');
  while (out.length > 1 && out.endsWith('/')) out = out.slice(0, -1);
  return out || '/';
}
function joinRoute(parent, child) {
  if (child.startsWith('/')) return normalizeRoute(child);
  if (!child) return normalizeRoute(parent || '/');
  return normalizeRoute(parent === '/' ? '/' + child : parent + '/' + child);
}
function extractImportSpec(fn) {
  if (typeof fn !== 'function') return undefined;
  return Function.prototype.toString.call(fn).match(/import\(\s*["'\`]([^"'\`]+)["'\`][\s\S]*?\)/)?.[1];
}
function extractImportMember(fn) {
  if (typeof fn !== 'function') return undefined;
  const source = Function.prototype.toString.call(fn);
  const then = source.slice(source.indexOf('.then'));
  const tail = then.includes('=>') ? then.slice(then.lastIndexOf('=>') + 2) : then;
  return tail.match(/[A-Za-z_$][\w$]*\.([A-Za-z_$][\w$]*)/)?.[1];
}
function componentFor(route, moduleInfo) {
  if (typeof route.loadComponent !== 'function') return undefined;
  const spec = extractImportSpec(route.loadComponent);
  const member = extractImportMember(route.loadComponent);
  let file = spec ? resolveTsImport(moduleInfo.source, spec) : undefined;
  if (!file && spec) file = generatedInput(spec, moduleInfo)?.source;
  if (!file) return undefined;
  return { file, exportName: member };
}
async function childRoutes(route) {
  if (typeof route.loadChildren !== 'function') return { routes: route.children };
  try {
    const loaded = await route.loadChildren();
    return {
      routes: Array.isArray(loaded) ? loaded : (loaded.routes ?? loaded.default),
      moduleSpec: extractImportSpec(route.loadChildren),
      error: undefined,
    };
  } catch (error) {
    return {
      routes: undefined,
      moduleSpec: extractImportSpec(route.loadChildren),
      error: String(error),
    };
  }
}
async function walkAngular(namespace) {
  const rootRoutes = namespace.routes ?? namespace.default;
  if (!Array.isArray(rootRoutes)) throw new Error(config.entry + ' did not export an executable route array');
  const screens = [];
  const diagnostics = [];
  let redirects = 0;
  let unsupported = 0;
  let depthUnresolved = 0;
  const redirectEdges = [];
  const redirectKey = config.routeRecords && typeof config.routeRecords.redirect_target_key === 'string'
    ? config.routeRecords.redirect_target_key
    : undefined;
  async function visit(routes, parent, moduleInfo, inherited, depth) {
    if (depth > 24) {
      diagnostics.push({
        code: 'unresolved-route',
        message: parent + ': lazy route graph exceeds the bounded recursion depth',
        moduleFile: moduleInfo.source,
      });
      depthUnresolved += 1;
      return;
    }
    for (const route of routes) {
      if (!route || typeof route !== 'object') continue;
      const rawPath = typeof route.path === 'string' ? route.path : '';
      const base = joinRoute(parent, rawPath);
      if (typeof route.matcher === 'function') {
        unsupported += 1;
        diagnostics.push({
          code: 'unsupported-route',
          message: base + ': function-matched routes cannot be represented as static route templates',
          moduleFile: moduleInfo.source,
        });
        continue;
      }
      if (rawPath === '**' || rawPath.endsWith('/**') || rawPath.includes('*')) {
        unsupported += 1;
        diagnostics.push({
          code: 'unsupported-route',
          message: base + ': wildcard routes are not named screens',
          moduleFile: moduleInfo.source,
        });
        continue;
      }
      if (redirectKey && route[redirectKey] !== undefined && route[redirectKey] !== null) {
        redirects += 1;
        const declared = route[redirectKey];
        if (typeof declared === 'string') {
          const target = joinRoute(parent, declared);
          redirectEdges.push({ from: base, to: target, moduleFile: moduleInfo.source });
          diagnostics.push({
            code: 'redirect-route',
            message: base + ' redirects to ' + target,
            moduleFile: moduleInfo.source,
          });
        } else {
          const reason = 'the declared redirect target is a ' + typeof declared + ' evaluated at navigation time';
          redirectEdges.push({ from: base, reason, moduleFile: moduleInfo.source });
          diagnostics.push({
            code: 'redirect-route',
            message: base + ' redirects to a runtime-computed target',
            moduleFile: moduleInfo.source,
          });
        }
        continue;
      }
      const own = componentFor(route, moduleInfo);
      const chain = [...inherited];
      if (own && (Array.isArray(route.children) || typeof route.loadChildren === 'function')) chain.push(own);
      const loaded = await childRoutes(route);
      const childModule = loaded.moduleSpec ? moduleForSpec(loaded.moduleSpec, moduleInfo) : undefined;
      let exactChild = false;
      if (Array.isArray(loaded.routes)) {
        const before = screens.length;
        const nextModule = childModule ?? moduleInfo;
        await visit(loaded.routes, base, nextModule, chain, depth + 1);
        exactChild = screens.slice(before).some((screen) => screen.route === base);
      } else if (typeof route.loadChildren === 'function') {
        const reason = 'lazy route module could not be executed: ' + (loaded.error ?? 'module did not export a route array');
        diagnostics.push({ code: 'unresolved-route', message: base + ': ' + reason, moduleFile: moduleInfo.source });
        const parameterized = base.split('/').some((segment) => segment.startsWith(':'));
        screens.push({
          route: base,
          template: parameterized,
          moduleFile: moduleInfo.source,
          component: undefined,
          layoutChain: [],
          reason,
        });
        continue;
      }
      const declares = typeof route.path === 'string' || route.index === true;
      if (!declares || exactChild) continue;
      const hasChildren = Array.isArray(loaded.routes) && loaded.routes.length > 0;
      if (hasChildren) continue;
      const parameter = base.split('/').some((segment) => segment.startsWith(':'));
      screens.push({
        route: base,
        template: parameter,
        moduleFile: moduleInfo.source,
        component: own,
        layoutChain: inherited,
        reason: own ? undefined : 'executed route does not expose a provable component',
      });
    }
  }
  await visit(rootRoutes, '', { source: config.entry, bundle: config.entryModule }, [], 0);
  if (!screens.length) throw new Error('executed router configuration did not declare any screens');
  return { entry: config.entry, screens, diagnostics, redirects, redirectEdges, unsupported, depthUnresolved };
}
function integer(value) {
  return Number.isInteger(value) ? value : undefined;
}
function jsonData(value, depth) {
  if (value === null || typeof value === "string" || typeof value === "number" || typeof value === "boolean") return value;
  if (!value || typeof value !== "object" || (depth || 0) > 16) return undefined;
  if (Array.isArray(value)) return value.map((item) => jsonData(item, (depth || 0) + 1));
  const out = {};
  for (const [key, item] of Object.entries(value)) {
    const converted = jsonData(item, (depth || 0) + 1);
    if (converted !== undefined) out[key] = converted;
  }
  return out;
}
function serverPages(routes) {
  const rows = [];
  for (const route of routes) {
    if (!route?.page) continue;
    rows.push({
      id: String(route.id),
      leaf: integer(route.page.leaf),
      layouts: (route.page.layouts ?? []).filter((value) => Number.isInteger(value)),
      matcher: route.pattern instanceof RegExp ? {
        regex: route.pattern.source,
        flags: route.pattern.flags,
        params: jsonData(route.params ?? null) ?? null,
      } : undefined,
    });
  }
  return rows;
}
async function walkSvelteKit(namespace) {
  const rows = [];
  if (config.kind === 'server-manifest') {
    const serving = namespace.manifest;
    if (!Array.isArray(serving?.routes)) throw new Error('generated server manifest has no route table');
    const pages = serverPages(serving.routes);
    const published = serving.prerendered_routes;
    if (published instanceof Set && published.size) {
      const paths = [...published].filter(path => typeof path === 'string');
      const missing = reason => ({ rows: pages, prerendered: { paths, pages: [], reason } });
      if (!config.fullModule) return missing('complete build manifest unavailable');
      try {
        const full = (await import(config.fullModule)).manifest;
        if (!Array.isArray(full?.routes) || !['start', 'app'].every(key =>
          typeof serving.client?.[key] === 'string' && serving.client[key].length &&
          serving.client[key] === full.client?.[key])) {
          return missing('complete manifest lacks matching client entries');
        }
        return { rows: pages, prerendered: { paths, pages: serverPages(full.routes) } };
      } catch {
        return missing('complete build manifest unavailable');
      }
    }
    return { rows: pages };
  } else {
    const dictionary = namespace.dictionary;
    if (!dictionary || typeof dictionary !== 'object') throw new Error('generated client route dictionary is unavailable');
    for (const [id, entry] of Object.entries(dictionary)) {
      const values = Array.isArray(entry) ? entry : [];
      rows.push({
        id,
        leaf: integer(values[0]),
        layouts: (Array.isArray(values[1]) ? values[1] : []).filter((value) => Number.isInteger(value)),
      });
    }
  }
  if (!rows.length) throw new Error('framework-generated route table in the copied evidence has no pages');
  return { rows };
}
const probe = { status: 'running', setupErrors: [] };
globalThis.__duiFrameworkRouteProbe = probe;
try {
  for (const setup of Array.isArray(config.setupModules) ? config.setupModules : []) {
    try {
      await import(setup.module);
    } catch (error) {
      probe.setupErrors.push({
        specifier: setup.specifier,
        error: error instanceof Error ? error.message : String(error),
      });
    }
  }
  const namespace = await import(config.targetModule);
  probe.result = config.framework === 'angular' ? await walkAngular(namespace) : await walkSvelteKit(namespace);
  probe.status = 'ok';
} catch (error) {
  probe.status = 'error';
  probe.error = error instanceof Error ? error.message : String(error);
}
`;

if (mode === "prepare") await prepare();
else if (mode === "finalize") finalize();
else throw new Error(`unknown route inventory mode: ${mode}`);
