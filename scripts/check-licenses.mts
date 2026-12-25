// Architecture §6.2 license check: every crate a committed Cargo workspace resolves and every
// installed package in a committed npm package-lock.json must carry an allowed SPDX license, or
// be one of the named unmodified exceptions below.
//
// Workspaces and lockfiles are discovered dynamically from committed files via `git ls-files`, so
// adding or removing an app or adapter (such as `apps/canvas`) needs no edits here. `fixtures/`
// and `examples/` hold third-party or sample project inputs that dui reads, not code dui ships, so
// they are skipped with an explicit printed reason.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { basename, dirname, join, posix } from "node:path";
import { fileURLToPath } from "node:url";

// Permissive licenses (decided 2026-12-18: Unicode-3.0, CC0-1.0 and 0BSD joined the original five).
export const ALLOWED = new Set([
  "MIT",
  "Apache-2.0",
  "BSD-2-Clause",
  "BSD-3-Clause",
  "ISC",
  "Zlib",
  "Unicode-3.0",
  "CC0-1.0",
  "0BSD",
]);

// Unmodified crates.io copies only. `build` exceptions must not be reachable through normal
// (runtime) dependency edges from any workspace member.
const CARGO_EXCEPTIONS: Record<
  string,
  { license: string; scope: "runtime" | "build"; why: string }
> = {
  "option-ext": {
    license: "MPL-2.0",
    scope: "runtime",
    why: "dirs-sys, used by GPUI font loading and gpui-kit asset embedding",
  },
  cbindgen: { license: "MPL-2.0", scope: "build", why: "GPUI macOS build script" },
};

// Code inside a crate's prebuilt archive, whose licences cargo metadata does not name. Approved by
// the maintainer on 2026-12-25 ("the six licences that come with V8, for V8 only"): these six
// licences count only for the components of the `v8` crate's record; on every other package they
// stay outside the allowlist.
export const EMBEDDED_EXCEPTIONS: Record<
  string,
  { licenses: Set<string>; record: string; why: string }
> = {
  v8: {
    licenses: new Set([
      "PSF-2.0",
      "SunPro",
      "ICU",
      "NAIST-2003",
      "bzip2-1.0.6",
      "LicenseRef-tz-public-domain",
    ]),
    record: "third_party/v8/components.json",
    why: "the prebuilt V8 archive of the v8 crate (browserless execution in V8, `--features v8`)",
  },
};

export interface EmbeddedRecord {
  package: string;
  version: string;
  notices: string;
  components: { name: string; license: string; notice: string }[];
}

/** The versions of crate `name` in the text of a Cargo.lock, optional ones included. */
export function lockVersions(lock: string, name: string): string[] {
  const versions = new Set<string>();
  for (const block of lock.split("[[package]]")) {
    if (new RegExp(`^name = "${name}"$`, "m").test(block)) {
      const version = /^version = "([^"]+)"$/m.exec(block)?.[1];
      if (version !== undefined) versions.add(version);
    }
  }
  return [...versions];
}

/**
 * Failures of the record of the code inside one crate's archive: it belongs to the crate's version
 * in Cargo.lock, every component has an allowed licence (or one of the exceptions of exactly this
 * crate), every component's notice is in the notice file, and every exception is still needed.
 */
export function checkEmbedded(
  record: EmbeddedRecord,
  lockVersions: string[],
  notices: string,
): string[] {
  const failures: string[] = [];
  const where = `${record.package} ${record.version} (embedded)`;
  const exception = EMBEDDED_EXCEPTIONS[record.package];
  for (const version of lockVersions) {
    if (version !== record.version) {
      failures.push(
        `${where}: Cargo.lock has ${record.package} ${version}; the record and its notices are for ${record.version}`,
      );
    }
  }
  if (!notices.split("\n", 1)[0]?.includes(`${record.package} crate ${record.version} `)) {
    failures.push(
      `${where}: the first line of ${record.notices} must name the ${record.package} crate ${record.version}`,
    );
  }
  const used = new Set<string>();
  for (const component of record.components) {
    let expr: Expr;
    try {
      expr = parseSpdx(component.license);
    } catch (error) {
      failures.push(
        `${where}: ${component.name}: ${error instanceof Error ? error.message : String(error)}`,
      );
      continue;
    }
    const allowed = (id: string) => {
      if (ALLOWED.has(id)) return true;
      if (!exception?.licenses.has(id)) return false;
      used.add(id);
      return true;
    };
    if (!satisfies(expr, allowed)) {
      failures.push(`${where}: ${component.name} is '${component.license}', outside the allowlist`);
    }
    if (!notices.includes(`\n${component.notice}\nSource: `)) {
      failures.push(
        `${where}: ${component.name}: no notice '${component.notice}' in ${record.notices}`,
      );
    }
  }
  for (const license of exception?.licenses ?? []) {
    if (!used.has(license)) {
      failures.push(
        `${where}: exception '${license}' is no longer used; remove it from scripts/check-licenses.mts`,
      );
    }
  }
  return failures;
}

const LIGHTNINGCSS_PACKAGE = /^lightningcss(?:-[a-z0-9-]+)?$/;
const NPM_REGISTRY_PREFIX = "https://registry.npmjs.org/";

interface NpmException {
  match: (name: string) => boolean;
  license: string;
  scope: "build" | "runtime";
  optional?: boolean;
  allowedRoots?: Set<string>;
  transitiveOnly?: boolean;
  why: string;
}

// Unmodified npmjs registry copies only. `build` exceptions must be dev-only and unreachable from
// runtime dependencies. `lightningcss` is optional so removing `apps/canvas` keeps the check green.
const NPM_EXCEPTIONS: Record<string, NpmException> = {
  lightningcss: {
    match: (name) => LIGHTNINGCSS_PACKAGE.test(name),
    license: "MPL-2.0",
    scope: "build",
    optional: true,
    transitiveOnly: true,
    why: "Vite and Tailwind CSS build processing (and official platform binaries); excluded from browser assets, Rust executable, and release archives",
  },
  "lru-cache": {
    match: (name) => name === "lru-cache",
    license: "BlueOak-1.0.0",
    scope: "build",
    allowedRoots: new Set([".", "site"]),
    transitiveOnly: true,
    why: "jsdom in the root lockfile and the Astro cache layer in site/ (switched from ISC at 11.2.3)",
  },
  sax: {
    match: (name) => name === "sax",
    license: "BlueOak-1.0.0",
    scope: "build",
    allowedRoots: new Set(["site"]),
    transitiveOnly: true,
    why: "SVG optimizer of the Astro build in site/",
  },
  "common-ancestor-path": {
    match: (name) => name === "common-ancestor-path",
    license: "BlueOak-1.0.0",
    scope: "build",
    allowedRoots: new Set(["site"]),
    transitiveOnly: true,
    why: "path helper of the Astro build in site/",
  },
};

const SKIPPED_ROOTS: { prefix: string; reason: string }[] = [
  { prefix: "fixtures/", reason: "third-party fixture input, not shipped" },
  { prefix: "examples/", reason: "example target input, not shipped" },
];

const CRATES_IO_SOURCES = new Set([
  "registry+https://github.com/rust-lang/crates.io-index",
  "sparse+https://index.crates.io/",
]);

const VITE_CONFIG_NAMES = [
  "vite.config.ts",
  "vite.config.mts",
  "vite.config.js",
  "vite.config.mjs",
];

const TEXT_ASSET_EXTENSIONS = new Set([".js", ".mjs", ".cjs", ".html", ".css", ".json", ".map"]);

interface CargoPackage {
  id: string;
  name: string;
  version: string;
  license: string | null;
  source: string | null;
}

interface CargoNode {
  id: string;
  deps: { pkg: string; dep_kinds: { kind: string | null }[] }[];
}

interface CargoMetadata {
  packages: CargoPackage[];
  workspace_members: string[];
  resolve: { nodes: CargoNode[] };
}

export interface NpmLockPackage {
  name?: string;
  version?: string;
  resolved?: string;
  license?: unknown;
  dev?: boolean;
  optional?: boolean;
  link?: boolean;
  dependencies?: Record<string, string>;
  optionalDependencies?: Record<string, string>;
  peerDependencies?: Record<string, string>;
  devDependencies?: Record<string, string>;
}

export interface NpmLockfile {
  lockfileVersion?: number;
  packages?: Record<string, NpmLockPackage>;
}

export interface NpmManifest {
  dependencies?: Record<string, string>;
  optionalDependencies?: Record<string, string>;
  peerDependencies?: Record<string, string>;
  devDependencies?: Record<string, string>;
}

export interface CheckNpmLockfileInput {
  root: string;
  lockfile: NpmLockfile;
  manifest?: NpmManifest;
  viteConfig?: { path: string; content: string };
}

export interface CheckNpmLockfileResult {
  checked: number;
  failures: string[];
  usedExceptions: Set<string>;
}

export interface BuildOnlyExclusionInput {
  packageReleaseSource: string;
  buildRsSource: string;
  manifests: { path: string; manifest: NpmManifest }[];
  builtAssetFiles?: { path: string; content?: string }[];
}

type Expr =
  | { op: "id"; id: string }
  | { op: "with"; base: Expr }
  | { op: "and" | "or"; left: Expr; right: Expr };

export function skipReason(relPath: string): string | undefined {
  return SKIPPED_ROOTS.find((entry) => relPath.startsWith(entry.prefix))?.reason;
}

// SPDX license expression subset used by crates.io and npm: ids, WITH, AND, OR, parentheses, and
// the legacy `/` separator, which crates.io and older npm packages treat as OR.
export function parseSpdx(text: string): Expr {
  const tokens = text.replaceAll("/", " OR ").match(/\(|\)|[^\s()]+/g) ?? [];
  let index = 0;
  const peek = () => tokens[index];
  const next = () => {
    const token = tokens[index++];
    if (token === undefined) throw new Error(`unexpected end of license expression '${text}'`);
    return token;
  };
  const primary = (): Expr => {
    const token = next();
    if (token === "(") {
      const inner = or();
      if (next() !== ")") throw new Error(`unbalanced parentheses in '${text}'`);
      return inner;
    }
    if (["AND", "OR", "WITH", ")"].includes(token)) {
      throw new Error(`unexpected '${token}' in '${text}'`);
    }
    if (peek() === "WITH") {
      next();
      next();
      return { op: "with", base: { op: "id", id: token } };
    }
    return { op: "id", id: token };
  };
  const and = (): Expr => {
    let left = primary();
    while (peek() === "AND") {
      next();
      left = { op: "and", left, right: primary() };
    }
    return left;
  };
  const or = (): Expr => {
    let left = and();
    while (peek() === "OR") {
      next();
      left = { op: "or", left, right: and() };
    }
    return left;
  };
  const expr = or();
  if (index !== tokens.length) throw new Error(`trailing tokens in '${text}'`);
  return expr;
}

// A license exception (`WITH`) only grants extra permissions, so it is allowed when its base is.
export function satisfies(expr: Expr, allowed: (id: string) => boolean): boolean {
  switch (expr.op) {
    case "id":
      return allowed(expr.id);
    case "with":
      return satisfies(expr.base, allowed);
    case "and":
      return satisfies(expr.left, allowed) && satisfies(expr.right, allowed);
    case "or":
      return satisfies(expr.left, allowed) || satisfies(expr.right, allowed);
  }
}

export function npmPackageNameFromKey(key: string, entry: NpmLockPackage): string {
  if (typeof entry.name === "string" && entry.name.length > 0) return entry.name;
  const marker = "node_modules/";
  const idx = key.lastIndexOf(marker);
  return idx === -1 ? key : key.slice(idx + marker.length);
}

function resolveLockDep(
  packages: Record<string, NpmLockPackage>,
  parentKey: string,
  depName: string,
): string | undefined {
  let current = parentKey;
  while (true) {
    const candidate =
      current === "" ? `node_modules/${depName}` : `${current}/node_modules/${depName}`;
    if (Object.hasOwn(packages, candidate)) return candidate;
    if (current === "") return undefined;
    const lastMarker = current.lastIndexOf("/node_modules/");
    current = lastMarker === -1 ? "" : current.slice(0, lastMarker);
  }
}

function runtimeDepNames(entry: NpmLockPackage | NpmManifest | undefined): string[] {
  if (entry === undefined) return [];
  return [
    ...Object.keys(entry.dependencies ?? {}),
    ...Object.keys(entry.optionalDependencies ?? {}),
    ...Object.keys(entry.peerDependencies ?? {}),
  ];
}

export function npmRuntimeClosure(
  packages: Record<string, NpmLockPackage>,
  manifest?: NpmManifest,
): Set<string> {
  const seen = new Set<string>();
  const stack: string[] = [];
  const rootDeps = new Set([...runtimeDepNames(packages[""]), ...runtimeDepNames(manifest)]);
  for (const depName of rootDeps) {
    const resolved = resolveLockDep(packages, "", depName);
    if (resolved !== undefined) stack.push(resolved);
  }
  while (stack.length > 0) {
    const key = stack.pop();
    if (key === undefined || seen.has(key)) continue;
    seen.add(key);
    const entry = packages[key];
    if (entry === undefined || entry.link === true) continue;
    for (const depName of runtimeDepNames(entry)) {
      const resolved = resolveLockDep(packages, key, depName);
      if (resolved !== undefined && !seen.has(resolved)) stack.push(resolved);
    }
  }
  return seen;
}

function hasViteLightningCssGuard(content: string): boolean {
  return (
    content.includes("generateBundle") &&
    content.includes("lightningcss") &&
    (content.includes("this.error") || content.includes("throw new Error"))
  );
}

export function checkNpmLockfile(input: CheckNpmLockfileInput): CheckNpmLockfileResult {
  const { root, lockfile, manifest, viteConfig } = input;
  const failures: string[] = [];
  const usedExceptions = new Set<string>();
  const packages = lockfile.packages;
  if (packages === undefined || packages === null || typeof packages !== "object") {
    failures.push(`${root}: package-lock.json has no packages map`);
    return { checked: 0, failures, usedExceptions };
  }
  const runtime = npmRuntimeClosure(packages, manifest);
  const directRuntime = new Set(runtimeDepNames(manifest));
  const directDev = new Set(Object.keys(manifest?.devDependencies ?? {}));
  for (const name of directRuntime) {
    if (LIGHTNINGCSS_PACKAGE.test(name)) {
      failures.push(
        `${root}: build-only exception '${name}' must not appear in package.json runtime dependencies`,
      );
    }
  }
  for (const name of directDev) {
    if (LIGHTNINGCSS_PACKAGE.test(name)) {
      failures.push(
        `${root}: build-only exception '${name}' must be transitive-only, not a direct devDependency`,
      );
    }
  }

  let checked = 0;
  let hasViteOrTailwindDev = false;
  for (const [key, entry] of Object.entries(packages).sort(([a], [b]) => a.localeCompare(b))) {
    if (key === "" || entry.link === true) continue;
    if (!key.includes("node_modules/") && entry.resolved === undefined) continue;
    checked += 1;
    const name = npmPackageNameFromKey(key, entry);
    if (
      entry.dev === true &&
      (name === "vite" || name === "tailwindcss" || name === "@tailwindcss/vite")
    ) {
      hasViteOrTailwindDev = true;
    }
    const version = entry.version ?? "unknown";
    const where = `${root}: ${name} ${version}`;
    if (typeof entry.license !== "string" || entry.license.trim().length === 0) {
      failures.push(`${where} has no SPDX license field`);
      continue;
    }
    let expr: Expr;
    try {
      expr = parseSpdx(entry.license);
    } catch (error) {
      failures.push(`${where}: ${error instanceof Error ? error.message : String(error)}`);
      continue;
    }
    if (satisfies(expr, (id) => ALLOWED.has(id))) continue;
    const matched = Object.entries(NPM_EXCEPTIONS).find(([, spec]) => spec.match(name));
    if (matched === undefined || !satisfies(expr, (id) => id === matched[1].license)) {
      failures.push(`${where} is '${entry.license}', outside the allowlist`);
      continue;
    }
    const [exceptionKey, exception] = matched;
    if (typeof entry.resolved !== "string" || !entry.resolved.startsWith(NPM_REGISTRY_PREFIX)) {
      failures.push(`${where} is an exception but not an unmodified npm registry copy`);
      continue;
    }
    if (exception.allowedRoots !== undefined && !exception.allowedRoots.has(root)) {
      failures.push(`${where} is an exception scoped outside '${root}'`);
      continue;
    }
    if (exception.transitiveOnly && (directRuntime.has(name) || directDev.has(name))) {
      failures.push(`${where} must be transitive-only, not a direct dependency in package.json`);
      continue;
    }
    if (exception.scope === "build" && (entry.dev !== true || runtime.has(key))) {
      failures.push(`${where} is a build-only exception but is reachable at runtime`);
      continue;
    }
    usedExceptions.add(exceptionKey);
  }

  if (usedExceptions.has("lightningcss")) {
    if (!hasViteOrTailwindDev) {
      failures.push(
        `${root}: lightningcss exception is only permitted as a transitive dev dependency of Vite or Tailwind`,
      );
    }
    if (viteConfig !== undefined && !hasViteLightningCssGuard(viteConfig.content)) {
      failures.push(
        `${viteConfig.path}: Vite config using lightningcss must guard browser bundles against including lightningcss`,
      );
    }
  }

  return { checked, failures, usedExceptions };
}

export function checkBuildOnlyExclusion(input: BuildOnlyExclusionInput): string[] {
  const failures: string[] = [];
  for (const { path, manifest } of input.manifests) {
    for (const name of runtimeDepNames(manifest)) {
      if (LIGHTNINGCSS_PACKAGE.test(name)) {
        failures.push(`${path}: build-only package '${name}' must not be a runtime dependency`);
      }
    }
    for (const name of Object.keys(manifest.devDependencies ?? {})) {
      if (LIGHTNINGCSS_PACKAGE.test(name)) {
        failures.push(
          `${path}: build-only package '${name}' must be transitive-only, not a direct devDependency`,
        );
      }
    }
  }
  if (
    !input.packageReleaseSource.includes("assertNoBuildOnlyArtifacts") ||
    !input.packageReleaseSource.includes("lightningcss")
  ) {
    failures.push(
      "scripts/package-release.mts: missing assertNoBuildOnlyArtifacts guard for lightningcss/.node release archive exclusion",
    );
  }
  if (input.packageReleaseSource.includes("node_modules/lightningcss")) {
    failures.push(
      "scripts/package-release.mts: must not copy or package node_modules/lightningcss into release archives",
    );
  }
  if (/\blightningcss\b/i.test(input.buildRsSource)) {
    failures.push("crates/dui/build.rs: must not bundle or embed lightningcss");
  }
  for (const asset of input.builtAssetFiles ?? []) {
    const normalized = asset.path.replaceAll("\\", "/");
    const segments = normalized.split("/");
    if (
      segments.some((seg) => /^lightningcss(?:-[a-z0-9-]+)?(?:\.|$)/i.test(seg)) ||
      /\.node$/i.test(basename(normalized))
    ) {
      failures.push(`${asset.path}: build-only artifact must not appear in browser assets`);
      continue;
    }
    if (asset.content !== undefined) {
      const stripped = asset.content.replaceAll(/--lightningcss-(?:light|dark)\b/g, "");
      if (
        /(?:^|["'`/\\])node_modules\/lightningcss(?:-[^/"'`]+)?\b/i.test(stripped) ||
        /\blightningcss-(?:android|darwin|freebsd|linux|win32)-[a-z0-9-]+\b/i.test(stripped)
      ) {
        failures.push(
          `${asset.path}: browser asset must not reference lightningcss runtime code or binaries`,
        );
      }
    }
  }
  return failures;
}

function runtimeClosure(metadata: CargoMetadata): Set<string> {
  const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
  const seen = new Set<string>();
  const stack = [...metadata.workspace_members];
  while (stack.length > 0) {
    const id = stack.pop();
    if (id === undefined || seen.has(id)) continue;
    seen.add(id);
    for (const dep of nodes.get(id)?.deps ?? []) {
      if (dep.dep_kinds.some((kind) => kind.kind === null)) stack.push(dep.pkg);
    }
  }
  return seen;
}

// Platforms dui or its renderers build for. Resolving per platform drops dependencies that no
// shipped build compiles, such as `cfg(fuzzing)` tables.
const TARGETS = [
  "aarch64-apple-darwin",
  "x86_64-apple-darwin",
  "x86_64-unknown-linux-gnu",
  "aarch64-unknown-linux-gnu",
  "x86_64-pc-windows-msvc",
  "aarch64-pc-windows-msvc",
  "wasm32-unknown-unknown",
];

function cargoMetadata(root: string, target: string): CargoMetadata {
  return JSON.parse(
    execFileSync(
      "cargo",
      [
        "metadata",
        "--locked",
        "--format-version=1",
        "--filter-platform",
        target,
        "--manifest-path",
        join(root, "Cargo.toml"),
      ],
      { encoding: "utf8", maxBuffer: 512 * 1024 * 1024 },
    ),
  ) as CargoMetadata;
}

function gitLsFiles(pattern: string): string[] {
  return execFileSync("git", ["ls-files", "-z", "--", pattern], { encoding: "utf8" })
    .split("\0")
    .filter((path) => path.length > 0)
    .sort();
}

/** A script and every module of this repository it imports, so that no part of it is missed. */
export function sourceWithLocalImports(path: string, read: (path: string) => string): string {
  const sources = new Map<string, string>();
  const pending = [path];
  for (let next = pending.pop(); next !== undefined; next = pending.pop()) {
    if (sources.has(next)) continue;
    const source = read(next);
    sources.set(next, source);
    for (const [, target] of source.matchAll(/\b(?:from|import)\s*\(?\s*["'](\.[^"']+)["']/g)) {
      if (target !== undefined) pending.push(posix.join(posix.dirname(next), target));
    }
  }
  return [...sources.values()].join("\n");
}

/** The build script of the binary: `build.rs` and the modules beside it that it may be split into. */
function buildScriptSource(): string {
  return gitLsFiles("crates/dui/*.rs")
    .filter((path) => !/^crates\/dui\/(?:src|tests|examples|benches)\//.test(path))
    .map((path) => readFileSync(path, "utf8"))
    .join("\n");
}

function collectAssetFiles(dir: string): { path: string; content?: string }[] {
  if (!existsSync(dir)) return [];
  const results: { path: string; content?: string }[] = [];
  const stack = [dir];
  while (stack.length > 0) {
    const current = stack.pop();
    if (current === undefined) continue;
    const entries = readdirSync(current, { withFileTypes: true }).sort((a, b) =>
      a.name.localeCompare(b.name),
    );
    for (const entry of entries) {
      const full = join(current, entry.name);
      if (entry.isDirectory()) {
        stack.push(full);
      } else if (entry.isFile()) {
        const dot = entry.name.lastIndexOf(".");
        const ext = dot === -1 ? "" : entry.name.slice(dot).toLowerCase();
        const content = TEXT_ASSET_EXTENSIONS.has(ext) ? readFileSync(full, "utf8") : undefined;
        results.push({ path: full, content });
      }
    }
  }
  return results;
}

function findViteConfig(root: string): { path: string; content: string } | undefined {
  for (const name of VITE_CONFIG_NAMES) {
    const path = root === "." ? name : join(root, name);
    if (existsSync(path)) {
      return { path, content: readFileSync(path, "utf8") };
    }
  }
  return undefined;
}

function main(): void {
  const failures: string[] = [];

  // 1. Rust Cargo workspaces
  const cargoLocks = gitLsFiles("*Cargo.lock");
  const usedCargoExceptions = new Set<string>();
  let checkedCrates = 0;
  for (const lock of cargoLocks) {
    const root = dirname(lock);
    const skipped = skipReason(lock);
    if (skipped !== undefined) {
      console.log(`skip ${root}: ${skipped}`);
      continue;
    }
    const packages = new Map<string, CargoPackage>();
    const runtime = new Set<string>();
    for (const target of TARGETS) {
      const metadata = cargoMetadata(root, target);
      const byId = new Map(metadata.packages.map((pkg) => [pkg.id, pkg]));
      for (const node of metadata.resolve.nodes) {
        const pkg = byId.get(node.id);
        if (pkg !== undefined) packages.set(pkg.id, pkg);
      }
      for (const id of runtimeClosure(metadata)) runtime.add(id);
    }
    let external = 0;
    for (const pkg of packages.values()) {
      if (pkg.source === null) continue;
      external += 1;
      const where = `${root}: ${pkg.name} ${pkg.version}`;
      if (pkg.license === null) {
        failures.push(`${where} has no SPDX license field`);
        continue;
      }
      let expr: Expr;
      try {
        expr = parseSpdx(pkg.license);
      } catch (error) {
        failures.push(`${where}: ${error instanceof Error ? error.message : String(error)}`);
        continue;
      }
      if (satisfies(expr, (id) => ALLOWED.has(id))) continue;
      const exception = CARGO_EXCEPTIONS[pkg.name];
      if (exception === undefined || !satisfies(expr, (id) => id === exception.license)) {
        failures.push(`${where} is '${pkg.license}', outside the allowlist`);
        continue;
      }
      if (!CRATES_IO_SOURCES.has(pkg.source)) {
        failures.push(`${where} is an exception but not an unmodified crates.io copy`);
        continue;
      }
      if (exception.scope === "build" && runtime.has(pkg.id)) {
        failures.push(`${where} is a build-only exception but is reachable at runtime`);
        continue;
      }
      usedCargoExceptions.add(pkg.name);
    }
    checkedCrates += external;
    console.log(`ok ${root === "." ? "(root)" : root}: ${external} external crates`);
    // The code inside crates' prebuilt archives, by its record beside the repository root.
    for (const [name, exception] of Object.entries(EMBEDDED_EXCEPTIONS)) {
      // From Cargo.lock itself: an optional crate (the `v8` feature) is not in the default resolve.
      const versions = lockVersions(readFileSync(lock, "utf8"), name);
      if (versions.length === 0) continue;
      if (!existsSync(exception.record)) {
        failures.push(`${root}: ${name} is in Cargo.lock but ${exception.record} is missing`);
        continue;
      }
      const record = JSON.parse(readFileSync(exception.record, "utf8")) as EmbeddedRecord;
      const notices = readFileSync(join(dirname(exception.record), record.notices), "utf8");
      const embedded = checkEmbedded(record, [...new Set(versions)], notices);
      failures.push(...embedded.map((failure) => `${root}: ${failure}`));
      if (embedded.length === 0) {
        console.log(
          `ok ${name} ${record.version}: ${record.components.length} embedded components`,
        );
      }
    }
  }
  for (const name of Object.keys(CARGO_EXCEPTIONS)) {
    if (!usedCargoExceptions.has(name)) {
      failures.push(
        `exception '${name}' is no longer used; remove it from scripts/check-licenses.mts`,
      );
    }
  }

  // 2. npm package-lock.json files
  const npmLocks = gitLsFiles("*package-lock.json");
  const usedNpmExceptions = new Set<string>();
  let checkedNpm = 0;
  for (const lock of npmLocks) {
    const root = dirname(lock);
    const skipped = skipReason(lock);
    if (skipped !== undefined) {
      console.log(`skip ${root}: ${skipped}`);
      continue;
    }
    const lockfile = JSON.parse(readFileSync(lock, "utf8")) as NpmLockfile;
    const manifestPath = root === "." ? "package.json" : join(root, "package.json");
    const manifest = existsSync(manifestPath)
      ? (JSON.parse(readFileSync(manifestPath, "utf8")) as NpmManifest)
      : undefined;
    const viteConfig = findViteConfig(root);
    const result = checkNpmLockfile({ root, lockfile, manifest, viteConfig });
    failures.push(...result.failures);
    for (const name of result.usedExceptions) usedNpmExceptions.add(name);
    checkedNpm += result.checked;
    console.log(`ok ${root === "." ? "(root)" : root}: ${result.checked} npm packages`);
  }
  for (const [name, exception] of Object.entries(NPM_EXCEPTIONS)) {
    if (!exception.optional && !usedNpmExceptions.has(name)) {
      failures.push(
        `npm exception '${name}' is no longer used; remove it from scripts/check-licenses.mts`,
      );
    }
  }

  // 3. Static build-only exclusion checks (manifests, release packager, Rust binary build, browser assets)
  const manifests = gitLsFiles("*package.json")
    .filter((path) => skipReason(path) === undefined)
    .map((path) => ({ path, manifest: JSON.parse(readFileSync(path, "utf8")) as NpmManifest }));
  const builtAssetFiles = [
    ...["site/public", "site/dist", "site/demo"].flatMap(collectAssetFiles),
    ...collectAssetFiles("apps/canvas/dist"),
    ...collectAssetFiles("adapters/render-gpui/target/web"),
  ];
  failures.push(
    ...checkBuildOnlyExclusion({
      packageReleaseSource: sourceWithLocalImports("scripts/package-release.mts", (path) =>
        readFileSync(path, "utf8"),
      ),
      buildRsSource: buildScriptSource(),
      manifests,
      builtAssetFiles,
    }),
  );

  if (failures.length > 0) {
    for (const failure of failures) console.error(`license: ${failure}`);
    process.exit(1);
  }
  console.log(`licenses ok: ${checkedCrates} external crates, ${checkedNpm} npm packages`);
  for (const name of [...usedCargoExceptions].sort()) {
    const exception = CARGO_EXCEPTIONS[name];
    if (exception !== undefined) {
      console.log(
        `  exception ${name} (${exception.license}, ${exception.scope}): ${exception.why}`,
      );
    }
  }
  for (const name of [...usedNpmExceptions].sort()) {
    const exception = NPM_EXCEPTIONS[name];
    if (exception !== undefined) {
      console.log(
        `  npm exception ${name} (${exception.license}, ${exception.scope}): ${exception.why}`,
      );
    }
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
