import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

interface CargoDep {
  name: string;
  kind?: string | null;
}

interface CargoPackage {
  name: string;
  dependencies: CargoDep[];
}

interface CargoMetadata {
  packages: CargoPackage[];
}

const raw = execFileSync("cargo", ["metadata", "--locked", "--no-deps", "--format-version=1"], {
  encoding: "utf8",
});
const metadata = JSON.parse(raw) as CargoMetadata;
const workspaceNames = new Set(metadata.packages.map((p) => p.name));

// Architecture §6.1 allowed workspace dependency edges:
// - dui-core: zero workspace deps
// - dui-css: only dui-core, plus pure parsing/hashing library dependencies
// - dui-ports: only dui-core
// - dui-app: only dui-core, dui-ports (zero concrete adapters!)
// - dui-expand: only dui-core and the pure dui-css shorthand evaluator
// - dui-layout: only dui-core (renderer-independent layout pass)
// - dui-layout-reads: only dui-core, dui-css and dui-layout (which layout answers are proven)
// - dui-storage, dui-host-*, dui-render-*: only dui-core, dui-ports
// - dui-built-css: only dui-core, dui-css (imperative build-artifact evidence discovery)
// - language adapters (dui-lang-*): only dui-core, dui-ports, dui-css, dui-built-css
// - dui-loopback: nothing; the HTTP client for servers on this computer, for dui and dui-desktop
// - dui-live-check (a development tool, not shipped): dui-core, to read the models that a
//   running dui sends over HTTP
// - dui (composition root): allowed to wire everything
const allowedWorkspaceDeps: Record<string, Set<string>> = {
  "dui-core": new Set(),
  "dui-css": new Set(["dui-core"]),
  "dui-ports": new Set(["dui-core"]),
  "dui-app": new Set(["dui-core", "dui-ports"]),
  "dui-storage": new Set(["dui-core", "dui-ports"]),
  "dui-expand": new Set(["dui-core", "dui-css"]),
  "dui-layout": new Set(["dui-core"]),
  "dui-native-map": new Set(["dui-core"]),
  "dui-layout-reads": new Set(["dui-core", "dui-css", "dui-layout"]),
  "dui-built-css": new Set(["dui-core", "dui-css"]),
  "dui-loopback": new Set(),
  "dui-live-check": new Set(["dui-core"]),
};

for (const pkg of metadata.packages) {
  const wsDeps = pkg.dependencies
    .filter((d) => workspaceNames.has(d.name) && d.kind !== "dev")
    .map((d) => d.name);

  if (pkg.name === "dui") continue;

  const allowed =
    allowedWorkspaceDeps[pkg.name] ??
    (pkg.name.startsWith("dui-lang-")
      ? new Set(["dui-core", "dui-ports", "dui-css", "dui-built-css"])
      : pkg.name.startsWith("dui-host-") || pkg.name.startsWith("dui-render-")
        ? new Set(["dui-core", "dui-ports"])
        : null);

  assert.ok(allowed, `unexpected workspace crate '${pkg.name}' missing from dependency policy`);
  for (const dep of wsDeps) {
    assert.ok(
      allowed.has(dep),
      `architecture violation: crate '${pkg.name}' may not depend on workspace crate '${dep}' (allowed: ${[...allowed].join(", ") || "none"})`,
    );
  }
}

// Purity boundaries for the core-level libraries. The lists are direct normal/build dependency
// allowlists; development-only test dependencies are not linked into production library code.
const pureDirectDeps: Record<string, Set<string>> = {
  // unicode-segmentation finds the grapheme cluster a first letter takes; it has no I/O.
  "dui-core": new Set(["csv", "serde", "serde_json", "sha2", "unicode-segmentation"]),
  "dui-css": new Set(["dui-core", "sha2", "tree-sitter", "tree-sitter-css"]),
  "dui-layout": new Set([
    "dui-core",
    "serde",
    "serde_json",
    "taffy",
    "unicode-bidi",
    "unicode-linebreak",
    "unicode-segmentation",
  ]),
  "dui-layout-reads": new Set(["dui-core", "dui-css", "dui-layout", "serde_json"]),
  "dui-native-map": new Set(["dui-core", "serde", "serde_json"]),
};

for (const [pkgName, allowed] of Object.entries(pureDirectDeps)) {
  const pkg = metadata.packages.find((candidate) => candidate.name === pkgName);
  assert.ok(pkg, `missing purity-policy crate '${pkgName}'`);
  for (const dep of pkg.dependencies.filter((d) => d.kind !== "dev")) {
    assert.ok(
      allowed.has(dep.name),
      `purity violation: crate '${pkgName}' may not directly depend on '${dep.name}' (allowed: ${[...allowed].join(", ")})`,
    );
  }
}

// dui-css must stay input-independent: adapters pass bytes and facts in. Keep the forbidden
// effect constructors out of its production and unit-test sources so a future convenience helper
// cannot reintroduce hidden filesystem, environment, clock, process, network, or random input.
const forbiddenEffects = [
  "std::fs",
  "std::env",
  "std::net",
  "std::process",
  "std::io",
  "SystemTime",
  "Instant::now",
  "thread_rng",
  "rand::",
];
function rustSources(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    return entry.isDirectory() ? rustSources(path) : entry.name.endsWith(".rs") ? [path] : [];
  });
}
for (const file of [
  ...rustSources(join("crates", "dui-css", "src")),
  ...rustSources(join("crates", "dui-layout", "src")),
  ...rustSources(join("crates", "dui-native-map", "src")),
  ...rustSources(join("crates", "dui-layout-reads", "src")),
]) {
  const source = readFileSync(file, "utf8");
  for (const effect of forbiddenEffects) {
    assert.ok(
      !source.includes(effect),
      `purity violation: ${file} uses forbidden effect ${effect}`,
    );
  }
}

console.log(
  JSON.stringify({
    status: "ok",
    crates: metadata.packages.map((p) => p.name).sort(),
  }),
);
