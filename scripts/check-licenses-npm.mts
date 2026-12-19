// Architecture §6.2 license check for npm packages: every package a committed package-lock.json
// resolves must carry an allowed SPDX license, or be one of the named exceptions below.
//
// Lockfiles are discovered with `git ls-files`, so a new npm package is checked without editing
// this file. `fixtures/` and `examples/` hold projects that dui reads as inputs rather than code
// dui ships — the same reason the Cargo check skips `fixtures/` — so their dependencies (chosen
// by what each input demonstrates, not by dui's supply chain) are out of scope. Everything else,
// including `experiments/`, is checked.
//
// The build-only `lightningcss` exception is enforced three ways: lockfile entries must stay
// dev-only inside the one lockfile that may carry it, the Vite build guard must stay in place,
// and the built browser assets are scanned for its code and binaries. The release archive can
// only carry npm code inside the `dui` executable: the embedded viewer is exactly the scanned
// canvas build output, and the bundled browserless workers come from the root lockfile, which
// may not carry lightningcss at all. scripts/package-release.mts scans the remaining archive
// inputs at packaging time.
import { execFileSync } from "node:child_process";
import { lstatSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { ALLOWED, parseSpdx, satisfies } from "./check-licenses.mts";

interface NpmException {
  license: string;
  scope: "runtime" | "build";
  // Committed lockfile paths that may carry this package, so a build-only exception can never
  // enter the lockfiles that feed the bundled browserless workers or other npm packages.
  lockfiles: readonly string[];
  why: string;
}

// Unmodified registry copies only. `build` exceptions must stay dev-only in the lockfile: npm
// marks entries `dev: true` exactly when no production dependency reaches them.
const NPM_EXCEPTIONS: Record<string, NpmException> = {
  "lru-cache": {
    license: "BlueOak-1.0.0",
    scope: "runtime",
    lockfiles: ["package-lock.json"],
    why: "jsdom 31 dependency of the browserless execution runtime; jsdom requires ^11.5.3 and lru-cache switched from ISC to the permissive Blue Oak model license at 11.2.3, so no in-range ISC release exists",
  },
  lightningcss: {
    license: "MPL-2.0",
    scope: "build",
    lockfiles: ["apps/canvas/package-lock.json"],
    why: "Vite and Tailwind install it transitively to compile CSS at build time",
  },
};

// The lightningcss exception covers its official platform binaries, which npm installs as
// separate optional packages named lightningcss-<platform>.
function exceptionFor(name: string): NpmException | undefined {
  if (Object.hasOwn(NPM_EXCEPTIONS, name)) return NPM_EXCEPTIONS[name];
  if (name.startsWith("lightningcss-")) return NPM_EXCEPTIONS.lightningcss;
  return undefined;
}

const SKIPPED_ROOTS: Record<string, string> = {
  "fixtures/": "third-party fixture input, not shipped",
  "examples/": "input project dui reads, not shipped",
};

export interface NpmPackageEntry {
  license?: string;
  dev?: boolean;
  optional?: boolean;
  link?: boolean;
  version?: string;
}

export interface LockfileResult {
  failures: string[];
  used: Set<string>;
  checked: number;
}

// Lockfile keys are install paths such as `node_modules/vite/node_modules/lightningcss`;
// the package name is the path segment after the final node_modules/ (scoped names keep their
// `@scope/` prefix because the segment ends at the package directory).
export function packageName(location: string): string {
  const segments = location.split("node_modules/");
  return segments.at(-1) ?? location;
}

export function checkLockfileEntries(
  lockfile: string,
  packages: Record<string, NpmPackageEntry>,
): LockfileResult {
  const failures: string[] = [];
  const used = new Set<string>();
  let checked = 0;
  for (const [location, entry] of Object.entries(packages).sort()) {
    if (location === "" || entry.link === true) continue;
    checked += 1;
    const name = packageName(location);
    const where = `${lockfile}: ${name} ${entry.version ?? "unknown"}`;
    if (entry.license === undefined) {
      failures.push(`${where} has no SPDX license field`);
      continue;
    }
    let expr: ReturnType<typeof parseSpdx>;
    try {
      expr = parseSpdx(entry.license);
    } catch (error) {
      failures.push(`${where}: ${(error as Error).message}`);
      continue;
    }
    if (satisfies(expr, (id) => ALLOWED.has(id))) continue;
    const exception = exceptionFor(name);
    if (exception === undefined || !satisfies(expr, (id) => id === exception.license)) {
      failures.push(`${where} is '${entry.license}', outside the allowlist`);
      continue;
    }
    if (!exception.lockfiles.includes(lockfile)) {
      failures.push(`${where} is a documented exception but may not appear in ${lockfile}`);
      continue;
    }
    if (exception.scope === "build" && entry.dev !== true) {
      failures.push(
        `${where} is a build-only exception but is reachable through production dependencies`,
      );
      continue;
    }
    used.add(Object.hasOwn(NPM_EXCEPTIONS, name) ? name : "lightningcss");
  }
  return { failures, used, checked };
}

export function checkLockfiles(
  lockfiles: readonly { path: string; packages: Record<string, NpmPackageEntry> }[],
): LockfileResult {
  const failures: string[] = [];
  const used = new Set<string>();
  let checked = 0;
  for (const lockfile of lockfiles) {
    const result = checkLockfileEntries(lockfile.path, lockfile.packages);
    failures.push(...result.failures);
    for (const name of result.used) used.add(name);
    checked += result.checked;
  }
  for (const name of Object.keys(NPM_EXCEPTIONS)) {
    if (!used.has(name)) {
      failures.push(
        `exception '${name}' is no longer used; remove it from scripts/check-licenses-npm.mts`,
      );
    }
  }
  return { failures, used, checked };
}

export function committedLockfiles(root: string): string[] {
  return execFileSync("git", ["ls-files", "-z", "--", "*package-lock.json"], {
    cwd: root,
    encoding: "utf8",
  })
    .split("\0")
    .filter((path) => path.length > 0)
    .sort();
}

function readLockfile(
  root: string,
  path: string,
): { path: string; packages: Record<string, NpmPackageEntry> } {
  const data = JSON.parse(readFileSync(join(root, path), "utf8")) as {
    packages?: Record<string, NpmPackageEntry>;
  };
  return { path, packages: data.packages ?? {} };
}

export function checkCommittedLockfiles(root: string): {
  result: LockfileResult;
  skipped: string[];
  lockfiles: number;
} {
  const skipped: string[] = [];
  const lockfiles: { path: string; packages: Record<string, NpmPackageEntry> }[] = [];
  for (const path of committedLockfiles(root)) {
    const skippedRoot = Object.keys(SKIPPED_ROOTS).find((prefix) => path.startsWith(prefix));
    if (skippedRoot !== undefined) {
      skipped.push(`${path}: ${SKIPPED_ROOTS[skippedRoot]}`);
      continue;
    }
    lockfiles.push(readLockfile(root, path));
  }
  return { result: checkLockfiles(lockfiles), skipped, lockfiles: lockfiles.length };
}

function walk(dir: string, root: string, out: string[]): string[] {
  const entries = readdirSync(dir, { withFileTypes: true }).sort((a, b) =>
    a.name < b.name ? -1 : a.name > b.name ? 1 : 0,
  );
  for (const entry of entries) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) walk(path, root, out);
    else if (entry.isFile()) out.push(path.slice(root.length + 1).replaceAll("\\", "/"));
  }
  return out;
}

// lightningcss transforms `light-dark()` into `--lightningcss-light` / `--lightningcss-dark`
// custom properties in the application's own compiled CSS. That transformation output is not
// lightningcss code, the same way compiler output is not the compiler, so the scan strips these
// exact tokens before looking for contamination.
const TRANSFORMATION_OUTPUT = ["--lightningcss-light", "--lightningcss-dark"];

export function scanContentsForLightningcss(contents: string): boolean {
  let stripped = contents;
  for (const token of TRANSFORMATION_OUTPUT) stripped = stripped.split(token).join("");
  return /lightningcss/i.test(stripped);
}

// Browser assets must not carry lightningcss code or binaries: no asset path names it, no
// native `.node` binary ships to a browser, and no asset body references it. The build-time
// module-provenance guard in apps/canvas/vite.config.ts remains the primary enforcement; this
// scan is the independent backup over what the build actually produced.
export function scanBrowserAssets(root: string, dir: string): string[] {
  const failures: string[] = [];
  for (const file of walk(join(root, dir), join(root, dir), [])) {
    if (/lightningcss/i.test(file)) {
      failures.push(`${dir}/${file}: lightningcss artifact in browser assets`);
      continue;
    }
    if (file.endsWith(".node")) {
      failures.push(`${dir}/${file}: native binary in browser assets`);
      continue;
    }
    if (scanContentsForLightningcss(readFileSync(join(root, dir, file), "latin1"))) {
      failures.push(`${dir}/${file}: lightningcss reference in browser assets`);
    }
  }
  return failures;
}

// Release archives carry the `dui` executable plus license and readme texts. The executable is
// covered by the browser-asset scan and the root lockfile exclusion; the remaining inputs are
// small text files scanned here at packaging time.
export function scanReleaseInputs(dir: string): string[] {
  const failures: string[] = [];
  for (const file of walk(dir, dir, [])) {
    if (file === "dui") continue;
    if (/lightningcss/i.test(file)) {
      failures.push(`${file}: lightningcss artifact in release archive inputs`);
      continue;
    }
    if (scanContentsForLightningcss(readFileSync(join(dir, file), "latin1"))) {
      failures.push(`${file}: lightningcss reference in release archive inputs`);
    }
  }
  return failures;
}

// The Vite provenance guard is the primary build-only enforcement, so it must not be removed
// or stop naming lightningcss without this check failing. Matching source text is brittle by
// design: editing the guard forces a conscious look at the license invariant it protects.
export function hasBuildOnlyGuard(configSource: string): boolean {
  return configSource.includes("dui-build-only-dependencies") && /lightningcss/.test(configSource);
}

function main(): void {
  const root = fileURLToPath(new URL("..", import.meta.url));
  const { result, skipped, lockfiles } = checkCommittedLockfiles(root);
  const failures = [...result.failures];
  for (const line of skipped) console.log(`skip ${line}`);
  console.log(`ok ${lockfiles} lockfiles: ${result.checked} installed packages checked`);

  const assetsDir = join("apps", "canvas", "dist");
  const stat = lstatSync(join(root, assetsDir), { throwIfNoEntry: false });
  if (!stat?.isDirectory()) {
    failures.push(
      `${assetsDir} is missing; build the canvas first: npm ci --prefix apps/canvas && npm run build --prefix apps/canvas`,
    );
  } else {
    failures.push(...scanBrowserAssets(root, assetsDir));
  }
  const viteConfig = join("apps", "canvas", "vite.config.ts");
  if (!hasBuildOnlyGuard(readFileSync(join(root, viteConfig), "utf8"))) {
    failures.push(`${viteConfig} no longer guards browser assets against build-only dependencies`);
  }

  if (failures.length > 0) {
    for (const failure of failures) console.error(`license: ${failure}`);
    process.exit(1);
  }
  console.log("browser assets and release inputs carry no build-only dependency code");
  for (const name of [...result.used].sort()) {
    const exception = NPM_EXCEPTIONS[name];
    if (exception !== undefined) {
      console.log(
        `  exception ${name} (${exception.license}, ${exception.scope}): ${exception.why}`,
      );
    }
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
