#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const outJson = path.join(adapterRoot, "evidence/licenses.json");
const outTxt = path.join(adapterRoot, "evidence/licenses.txt");
const allowed = new Set([
  "MIT",
  "Apache-2.0",
  "BSD-2-Clause",
  "BSD-3-Clause",
  "ISC",
  "Zlib",
]);

function metadata(platform) {
  const args = ["metadata", "--locked", "--format-version", "1"];
  if (platform) args.push("--filter-platform", platform);
  return JSON.parse(
    execFileSync("cargo", args, { cwd: adapterRoot, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 }),
  );
}

function licenseAllowed(expression) {
  if (!expression) return false;
  const tokens = expression
    .replaceAll("/", " OR ")
    .match(/\(|\)|[^\s()]+/g) ?? [];
  let index = 0;
  const peek = () => tokens[index];
  const take = () => tokens[index++];
  function parsePrimary() {
    if (peek() === "(") {
      take();
      const value = parseOr();
      if (take() !== ")") throw new Error(`unbalanced license expression: ${expression}`);
      return value;
    }
    const name = take();
    if (!name) throw new Error(`empty license expression: ${expression}`);
    if (peek() === "WITH") {
      take();
      take();
      return false;
    }
    return allowed.has(name);
  }
  function parseAnd() {
    let value = parsePrimary();
    while (peek() === "AND") {
      take();
      value = parsePrimary() && value;
    }
    return value;
  }
  function parseOr() {
    let value = parseAnd();
    while (peek() === "OR") {
      take();
      value = parseAnd() || value;
    }
    return value;
  }
  try {
    const value = parseOr();
    return index === tokens.length && value;
  } catch {
    return false;
  }
}

function treePackages(target, edges) {
  const output = execFileSync(
    "cargo",
    [
      "tree",
      "--locked",
      "--target",
      target,
      "-e",
      edges,
      "--prefix",
      "none",
      "-f",
      "{p}",
      "--color",
      "never",
    ],
    { cwd: adapterRoot, encoding: "utf8", maxBuffer: 16 * 1024 * 1024 },
  );
  const packages = new Set();
  for (const line of output.split("\n")) {
    const match = line.match(/^(\S+) v(\S+)/);
    if (match) packages.add(`${match[1]} ${match[2]}`);
  }
  return packages;
}

function platformReport(key, target) {
  const runtime = treePackages(target, "no-dev,no-build,no-proc-macro");
  const targetAndHost = treePackages(target, "no-dev");
  return { key, runtime, targetAndHost };
}
const lock = JSON.parse(
  execFileSync(
    "python3",
    [
      "-c",
      "import json,tomllib,sys; print(json.dumps(tomllib.load(open(sys.argv[1],'rb'))))",
      path.join(adapterRoot, "Cargo.lock"),
    ],
    { encoding: "utf8" },
  ),
);
const full = metadata(null);
const fullByKey = new Map(full.packages.map((pkg) => [`${pkg.name} ${pkg.version}`, pkg]));
const platforms = [
  platformReport("macos", "aarch64-apple-darwin"),
  platformReport("web", "wasm32-unknown-unknown"),
];
const statusByKey = new Map();
function statusFor(key) {
  if (!statusByKey.has(key)) {
    const fullPkg = fullByKey.get(key);
    const [name, version] = splitNameVersion(key);
    statusByKey.set(key, {
      name,
      version,
      license: fullPkg?.license ?? null,
      licenseAllowed: licenseAllowed(fullPkg?.license ?? ""),
      macos: "absent",
      web: "absent",
    });
  }
  return statusByKey.get(key);
}
function splitNameVersion(key) {
  const index = key.lastIndexOf(" ");
  return [key.slice(0, index), key.slice(index + 1)];
}
for (const platform of platforms) {
  for (const key of platform.targetAndHost) {
    statusFor(key)[platform.key] = platform.runtime.has(key) ? "runtime" : "build-only";
  }
}
for (const pkg of lock.package) {
  statusFor(`${pkg.name} ${pkg.version}`);
}
const rows = [...statusByKey.values()].sort((a, b) =>
  `${a.name} ${a.version}`.localeCompare(`${b.name} ${b.version}`),
);
const licenseCounts = new Map();
for (const pkg of lock.package) {
  const key = `${pkg.name} ${pkg.version}`;
  const license = statusByKey.get(key)?.license ?? "<missing>";
  licenseCounts.set(license, (licenseCounts.get(license) ?? 0) + 1);
}
const runtimeRows = rows.filter((row) => row.macos === "runtime" || row.web === "runtime");
const disallowedRuntime = runtimeRows.filter((row) => !row.licenseAllowed);
const disallowedBuildOnly = rows.filter(
  (row) =>
    !row.licenseAllowed &&
    row.macos !== "runtime" &&
    row.web !== "runtime" &&
    (row.macos === "build-only" || row.web === "build-only"),
);
const disallowedLockOnly = rows.filter(
  (row) => !row.licenseAllowed && row.macos === "absent" && row.web === "absent",
);
const report = {
  command:
    "node adapters/render-gpui/scripts/audit-licenses.mjs (uses cargo metadata --locked for license metadata and cargo tree --locked --target <target> for platform reachability)",
  allowedLicenses: [...allowed],
  methodNotes: [
    "runtime means a normal target dependency in cargo tree for the exact target, excluding dev, build and proc-macro edges",
    "build-only means the package appears in the target's non-dev graph only through a build dependency or proc-macro edge",
    "lock-only means the package is in Cargo.lock but absent from both audited target graphs; it may belong to another target or configuration",
    "an SPDX OR expression passes when at least one alternative is allowlisted; an AND expression requires every term to be allowlisted",
  ],
  importantDependencyPaths: {
    icu_segmenter: "gpui -> icu_segmenter (direct, macOS and wasm)",
    "option-ext": "gpui_platform -> gpui_platform_macos -> gpui_platform_apple -> zed-font-kit -> dirs -> dirs-sys -> option-ext (macOS only)",
    "unicode-ident": "wasm-bindgen -> wasm-bindgen-shared -> unicode-ident (wasm only)",
    cbindgen: "gpui_platform_apple build dependency (macOS host tool only)",
  },
  lockPackageInstances: lock.package.length,
  lockUniqueNameVersions: rows.length,
  macosRuntimePackages: rows.filter((row) => row.macos === "runtime").length,
  webRuntimePackages: rows.filter((row) => row.web === "runtime").length,
  licenseCounts: Object.fromEntries(
    [...licenseCounts.entries()].sort((a, b) => a[0].localeCompare(b[0])),
  ),
  disallowedRuntime: disallowedRuntime.map((row) => ({
    name: row.name,
    version: row.version,
    license: row.license,
    macos: row.macos,
    web: row.web,
  })),
  disallowedBuildOnly: disallowedBuildOnly.map((row) => ({
    name: row.name,
    version: row.version,
    license: row.license,
    macos: row.macos,
    web: row.web,
  })),
  disallowedLockOnly: disallowedLockOnly.map((row) => ({
    name: row.name,
    version: row.version,
    license: row.license,
    macos: row.macos,
    web: row.web,
  })),
  packages: rows,
};
fs.mkdirSync(path.dirname(outJson), { recursive: true });
fs.writeFileSync(outJson, `${JSON.stringify(report, null, 2)}\n`);
const lines = [];
lines.push("GPUI 0.3 dependency license audit");
lines.push(`lock package instances: ${report.lockPackageInstances}`);
lines.push(`lock unique name/version rows: ${report.lockUniqueNameVersions}`);
lines.push(`macOS runtime packages: ${report.macosRuntimePackages}`);
lines.push(`wasm runtime packages: ${report.webRuntimePackages}`);
lines.push(`runtime result: ${disallowedRuntime.length ? "FAIL" : "PASS"}`);
lines.push("");
lines.push("Method:");
for (const note of report.methodNotes) lines.push(`  - ${note}`);
lines.push("");
lines.push("Important dependency paths:");
for (const [name, dependencyPath] of Object.entries(report.importantDependencyPaths)) {
  lines.push(`  - ${name}: ${dependencyPath}`);
}
lines.push("");
lines.push("License expression counts in Cargo.lock (package instances):");
for (const [license, count] of Object.entries(report.licenseCounts)) {
  lines.push(`${String(count).padStart(4)}  ${license}`);
}
lines.push("");
lines.push("Runtime entries outside the allowlist:");
if (!disallowedRuntime.length) lines.push("  none");
for (const row of disallowedRuntime) {
  lines.push(`  ${row.name} ${row.version}: ${row.license} (macOS ${row.macos}, web ${row.web})`);
}
lines.push("");
lines.push("Build-only entries outside the allowlist:");
if (!disallowedBuildOnly.length) lines.push("  none");
for (const row of disallowedBuildOnly) {
  lines.push(`  ${row.name} ${row.version}: ${row.license} (macOS ${row.macos}, web ${row.web})`);
}
lines.push("");
lines.push("Lock entries outside the allowlist but absent from both audited target graphs:");
if (!disallowedLockOnly.length) lines.push("  none");
for (const row of disallowedLockOnly) {
  lines.push(`  ${row.name} ${row.version}: ${row.license}`);
}
lines.push("");
lines.push("Every lock package instance (license; macOS status; web status):");
for (const row of rows) {
  lines.push(`  ${row.name} ${row.version}: ${row.license ?? "<missing>"}; ${row.macos}; ${row.web}`);
}
fs.writeFileSync(outTxt, `${lines.join("\n")}\n`);
console.log(
  JSON.stringify({
    report: outJson,
    text: outTxt,
    lockPackageInstances: report.lockPackageInstances,
    macosRuntimePackages: report.macosRuntimePackages,
    webRuntimePackages: report.webRuntimePackages,
    disallowedRuntime: report.disallowedRuntime,
    disallowedBuildOnly: report.disallowedBuildOnly,
    disallowedLockOnly: report.disallowedLockOnly,
  }),
);
if (disallowedRuntime.length) process.exit(1);
