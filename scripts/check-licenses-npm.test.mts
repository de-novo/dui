import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import {
  checkCommittedLockfiles,
  checkLockfileEntries,
  checkLockfiles,
  hasBuildOnlyGuard,
  packageName,
  scanBrowserAssets,
  scanReleaseInputs,
} from "./check-licenses-npm.mts";

function entry(license: string | undefined, extra: Record<string, unknown> = {}) {
  return { version: "1.0.0", ...(license === undefined ? {} : { license }), ...extra };
}

function lockfileEntries(entries: Record<string, ReturnType<typeof entry>>) {
  return { "": {}, ...entries };
}

test("allowlisted licenses pass, including SPDX expressions", () => {
  const result = checkLockfileEntries(
    "package-lock.json",
    lockfileEntries({
      "node_modules/a": entry("MIT"),
      "node_modules/b": entry("Apache-2.0"),
      "node_modules/c": entry("(MIT OR Apache-2.0)"),
      "node_modules/d": entry("BSD-2-Clause"),
      "node_modules/e": entry("0BSD"),
      "node_modules/f": entry("Unicode-3.0"),
    }),
  );
  assert.deepEqual(result.failures, []);
  assert.equal(result.checked, 6);
});

test("copyleft and non-permissive licenses are rejected", () => {
  const result = checkLockfileEntries(
    "package-lock.json",
    lockfileEntries({
      "node_modules/a": entry("GPL-3.0-only"),
      "node_modules/b": entry("LGPL-3.0-or-later"),
      "node_modules/c": entry("CC-BY-4.0"),
      "node_modules/d": entry("MIT AND GPL-3.0-only"),
    }),
  );
  assert.equal(result.failures.length, 4);
  assert.match(result.failures[0] ?? "", /outside the allowlist/);
  // OR expressions with one permissive side still pass: the recipient chooses MIT.
  const or = checkLockfileEntries(
    "package-lock.json",
    lockfileEntries({ "node_modules/a": entry("MIT OR GPL-3.0-only") }),
  );
  assert.deepEqual(or.failures, []);
});

test("a missing license field fails instead of being guessed", () => {
  const result = checkLockfileEntries(
    "package-lock.json",
    lockfileEntries({ "node_modules/a": entry(undefined) }),
  );
  assert.equal(result.failures.length, 1);
  assert.match(result.failures[0] ?? "", /no SPDX license field/);
});

test("malformed license expressions fail instead of being guessed", () => {
  const result = checkLockfileEntries(
    "package-lock.json",
    lockfileEntries({ "node_modules/a": entry("MIT OR") }),
  );
  assert.equal(result.failures.length, 1);
});

test("nested install paths resolve to the package name", () => {
  assert.equal(packageName("node_modules/vite/node_modules/lightningcss"), "lightningcss");
  assert.equal(packageName("node_modules/@types/node"), "@types/node");
});

test("lightningcss passes as a dev-only entry of the canvas lockfile", () => {
  const result = checkLockfileEntries(
    "apps/canvas/package-lock.json",
    lockfileEntries({
      "node_modules/lightningcss": entry("MPL-2.0", { dev: true }),
      "node_modules/lightningcss-darwin-arm64": entry("MPL-2.0", { dev: true, optional: true }),
    }),
  );
  assert.deepEqual(result.failures, []);
  assert.deepEqual([...result.used], ["lightningcss"]);
});

test("lightningcss fails when production dependencies can reach it", () => {
  const result = checkLockfileEntries(
    "apps/canvas/package-lock.json",
    lockfileEntries({ "node_modules/lightningcss": entry("MPL-2.0") }),
  );
  assert.equal(result.failures.length, 1);
  assert.match(result.failures[0] ?? "", /production dependencies/);
});

test("lightningcss fails in lockfiles that feed shipped bundles", () => {
  const result = checkLockfileEntries(
    "package-lock.json",
    lockfileEntries({ "node_modules/lightningcss": entry("MPL-2.0", { dev: true }) }),
  );
  assert.equal(result.failures.length, 1);
  assert.match(result.failures[0] ?? "", /may not appear/);
});

test("lru-cache is a scoped exception and other licenses still fail for it", () => {
  const ok = checkLockfileEntries(
    "package-lock.json",
    lockfileEntries({ "node_modules/lru-cache": entry("BlueOak-1.0.0", { dev: true }) }),
  );
  assert.deepEqual(ok.failures, []);
  const wrongLicense = checkLockfileEntries(
    "package-lock.json",
    lockfileEntries({ "node_modules/lru-cache": entry("GPL-3.0-only", { dev: true }) }),
  );
  assert.equal(wrongLicense.failures.length, 1);
  const wrongLockfile = checkLockfileEntries(
    "apps/canvas/package-lock.json",
    lockfileEntries({ "node_modules/lru-cache": entry("BlueOak-1.0.0") }),
  );
  assert.equal(wrongLockfile.failures.length, 1);
  assert.match(wrongLockfile.failures[0] ?? "", /may not appear/);
});

test("an exception no lockfile uses anymore fails the check", () => {
  const result = checkLockfiles([
    { path: "package-lock.json", packages: lockfileEntries({ "node_modules/a": entry("MIT") }) },
  ]);
  assert.ok(result.failures.some((line) => line.includes("no longer used")));
});

test("the browser asset scan passes clean output and catches contamination", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "dui-assets-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  mkdirSync(join(dir, "dist", "assets"), { recursive: true });
  writeFileSync(join(dir, "dist", "index.html"), "<html></html>");
  writeFileSync(
    join(dir, "dist", "assets", "index.css"),
    ":root{--lightningcss-light:initial;--lightningcss-dark: ;color-scheme:light}",
  );
  assert.deepEqual(scanBrowserAssets(dir, "dist"), []);

  writeFileSync(join(dir, "dist", "assets", "index.js"), 'require("lightningcss")');
  assert.equal(scanBrowserAssets(dir, "dist").length, 1);
  rmSync(join(dir, "dist", "assets", "index.js"));

  writeFileSync(join(dir, "dist", "assets", "lightningcss-wasm.js"), "x");
  assert.equal(scanBrowserAssets(dir, "dist").length, 1);
  rmSync(join(dir, "dist", "assets", "lightningcss-wasm.js"));

  writeFileSync(join(dir, "dist", "assets", "native.node"), "x");
  assert.equal(scanBrowserAssets(dir, "dist").length, 1);
});

test("the release input scan skips the executable and catches contamination", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "dui-release-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  writeFileSync(join(dir, "dui"), "binary bytes are not scanned for the string lightningcss");
  writeFileSync(join(dir, "LICENSE"), "Apache-2.0");
  assert.deepEqual(scanReleaseInputs(dir), []);
  writeFileSync(join(dir, "README.md"), "built with lightningcss");
  assert.equal(scanReleaseInputs(dir).length, 1);
});

test("the canvas Vite config keeps its build-only dependency guard", () => {
  const source = readFileSync(
    join(import.meta.dirname, "..", "apps", "canvas", "vite.config.ts"),
    "utf8",
  );
  assert.equal(hasBuildOnlyGuard(source), true);
  assert.equal(hasBuildOnlyGuard("export default {};"), false);
  assert.equal(hasBuildOnlyGuard("// lightningcss"), false);
});

test("every committed lockfile outside fixtures and examples passes", () => {
  const root = join(import.meta.dirname, "..");
  const { result, skipped, lockfiles } = checkCommittedLockfiles(root);
  assert.ok(lockfiles >= 5, "expected the root, canvas, db, render-web and experiment lockfiles");
  assert.ok(skipped.some((line) => line.startsWith("fixtures/")));
  assert.ok(skipped.some((line) => line.startsWith("examples/")));
  assert.deepEqual(result.failures, []);
});
