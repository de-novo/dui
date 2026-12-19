// Architecture §6.2 license check: every crate a committed Cargo workspace resolves must carry
// an allowed SPDX license, or be one of the named unmodified exceptions below.
//
// Workspaces are discovered from committed Cargo.lock files, so a new standalone adapter or app
// is checked without editing this file. `fixtures/` holds third-party project inputs that dui
// reads, not code dui ships, so it is skipped.
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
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
const EXCEPTIONS: Record<string, { license: string; scope: "runtime" | "build"; why: string }> = {
  "option-ext": {
    license: "MPL-2.0",
    scope: "runtime",
    why: "dirs-sys, used by GPUI font loading and gpui-kit asset embedding",
  },
  cbindgen: { license: "MPL-2.0", scope: "build", why: "GPUI macOS build script" },
};

const SKIPPED_ROOTS = ["fixtures/"];
const CRATES_IO_SOURCES = new Set([
  "registry+https://github.com/rust-lang/crates.io-index",
  "sparse+https://index.crates.io/",
]);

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

type Expr =
  | { op: "id"; id: string }
  | { op: "with"; base: Expr }
  | { op: "and" | "or"; left: Expr; right: Expr };

// SPDX license expression subset used by crates.io: ids, WITH, AND, OR, parentheses, and the
// legacy `/` separator, which crates.io treats as OR.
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

function main(): void {
  const locks = execFileSync("git", ["ls-files", "-z", "--", "*Cargo.lock"], { encoding: "utf8" })
    .split("\0")
    .filter((path) => path.length > 0)
    .sort();
  const failures: string[] = [];
  const usedExceptions = new Set<string>();
  let checked = 0;
  for (const lock of locks) {
    const root = dirname(lock);
    if (SKIPPED_ROOTS.some((prefix) => lock.startsWith(prefix))) {
      console.log(`skip ${root}: third-party fixture input, not shipped`);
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
        failures.push(`${where}: ${(error as Error).message}`);
        continue;
      }
      if (satisfies(expr, (id) => ALLOWED.has(id))) continue;
      const exception = EXCEPTIONS[pkg.name];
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
      usedExceptions.add(pkg.name);
    }
    checked += external;
    console.log(`ok ${root === "." ? "(root)" : root}: ${external} external crates`);
  }
  for (const name of Object.keys(EXCEPTIONS)) {
    if (!usedExceptions.has(name)) {
      failures.push(
        `exception '${name}' is no longer used; remove it from scripts/check-licenses.mts`,
      );
    }
  }
  if (failures.length > 0) {
    for (const failure of failures) console.error(`license: ${failure}`);
    process.exit(1);
  }
  console.log(`licenses ok: ${checked} external crates`);
  for (const name of [...usedExceptions].sort()) {
    const exception = EXCEPTIONS[name];
    if (exception !== undefined) {
      console.log(
        `  exception ${name} (${exception.license}, ${exception.scope}): ${exception.why}`,
      );
    }
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
