import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import {
  ALLOWED,
  checkBuildOnlyExclusion,
  checkNpmLockfile,
  npmPackageNameFromKey,
  npmRuntimeClosure,
  parseSpdx,
  satisfies,
  skipReason,
  sourceWithLocalImports,
  type NpmLockfile,
} from "./check-licenses.mts";

const allowed = (id: string) => ALLOWED.has(id);
const ok = (text: string) => satisfies(parseSpdx(text), allowed);

const VALID_VITE_CONFIG = {
  path: "apps/canvas/vite.config.ts",
  content: `export default defineConfig({
    plugins: [{
      name: "dui-build-only-dependencies",
      generateBundle(_, bundle) {
        if (/(?:^|\\/)node_modules\\/(?:lightningcss(?:-[^/]+)?)/.test(id)) {
          this.error("build-only dependency entered browser bundle");
        }
      }
    }]
  });`,
};

test("single permissive allowlist licenses are accepted", () => {
  for (const id of [
    "MIT",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Zlib",
    "Unicode-3.0",
    "CC0-1.0",
    "0BSD",
  ]) {
    assert.equal(ok(id), true, id);
  }
});

test("OR needs one allowed side, AND needs both", () => {
  assert.equal(ok("MIT OR GPL-3.0"), true);
  assert.equal(ok("MIT AND GPL-3.0"), false);
  assert.equal(ok("(MIT OR Apache-2.0) AND Unicode-3.0"), true);
  assert.equal(ok("(MIT OR GPL-3.0) AND MPL-2.0"), false);
  assert.equal(ok("((BSD-2-Clause OR MIT) AND ISC)"), true);
});

test("AND binds tighter than OR", () => {
  assert.equal(ok("GPL-3.0 OR MIT AND Apache-2.0"), true);
  assert.equal(ok("MIT AND GPL-3.0 OR MPL-2.0"), false);
});

test("legacy slash is OR and WITH follows its base license", () => {
  assert.equal(ok("MIT/Apache-2.0"), true);
  assert.equal(ok("Apache-2.0 WITH LLVM-exception OR MIT"), true);
  assert.equal(ok("GPL-2.0 WITH Classpath-exception-2.0"), false);
});

test("malformed expressions are rejected, not guessed", () => {
  assert.throws(() => parseSpdx("(MIT OR Apache-2.0"));
  assert.throws(() => parseSpdx("MIT OR"));
  assert.throws(() => parseSpdx("MIT Apache-2.0"));
  assert.throws(() => parseSpdx(""));
  assert.throws(() => parseSpdx("SEE LICENSE IN LICENSE"));
});

test("npmPackageNameFromKey resolves top-level, scoped, nested, and aliased packages", () => {
  assert.equal(npmPackageNameFromKey("node_modules/ajv", {}), "ajv");
  assert.equal(npmPackageNameFromKey("node_modules/@types/node", {}), "@types/node");
  assert.equal(
    npmPackageNameFromKey("node_modules/@tailwindcss/oxide/node_modules/tslib", {}),
    "tslib",
  );
  assert.equal(
    npmPackageNameFromKey("node_modules/custom-alias", { name: "real-pkg" }),
    "real-pkg",
  );
});

test("checkNpmLockfile accepts permissive single, OR, AND, and parenthesized SPDX expressions", () => {
  const lockfile: NpmLockfile = {
    lockfileVersion: 3,
    packages: {
      "": { name: "sample", dependencies: { a: "1.0.0" }, devDependencies: { b: "1.0.0" } },
      "node_modules/a": {
        version: "1.0.0",
        license: "(MIT OR Apache-2.0) AND BSD-3-Clause",
        resolved: "https://registry.npmjs.org/a/-/a-1.0.0.tgz",
      },
      "node_modules/b": {
        version: "1.0.0",
        license: "ISC OR GPL-3.0-only",
        dev: true,
        resolved: "https://registry.npmjs.org/b/-/b-1.0.0.tgz",
      },
      "node_modules/local-pkg": {
        link: true,
        resolved: "packages/local-pkg",
      },
    },
  };
  const result = checkNpmLockfile({ root: "packages/sample", lockfile });
  assert.deepEqual(result.failures, []);
  assert.equal(result.checked, 2);
});

test("checkNpmLockfile rejects GPL, AGPL, LGPL, proprietary, and unapproved MPL-2.0 packages", () => {
  const lockfile: NpmLockfile = {
    lockfileVersion: 3,
    packages: {
      "": { name: "sample" },
      "node_modules/gpl-pkg": { version: "1.0.0", license: "GPL-3.0-only" },
      "node_modules/agpl-pkg": { version: "1.0.0", license: "AGPL-3.0-or-later" },
      "node_modules/lgpl-pkg": { version: "1.0.0", license: "Apache-2.0 AND LGPL-3.0-or-later" },
      "node_modules/prop-pkg": { version: "1.0.0", license: "UNLICENSED" },
      "node_modules/other-mpl": {
        version: "2.0.0",
        license: "MPL-2.0",
        dev: true,
        resolved: "https://registry.npmjs.org/other-mpl/-/other-mpl-2.0.0.tgz",
      },
      "node_modules/other-blueoak": {
        version: "1.0.0",
        license: "BlueOak-1.0.0",
        dev: true,
        resolved: "https://registry.npmjs.org/other-blueoak/-/other-blueoak-1.0.0.tgz",
      },
    },
  };
  const result = checkNpmLockfile({ root: "packages/sample", lockfile });
  assert.equal(result.failures.length, 6);
  for (const pkg of ["gpl-pkg", "agpl-pkg", "lgpl-pkg", "prop-pkg", "other-mpl", "other-blueoak"]) {
    assert.ok(
      result.failures.some((msg) => msg.includes(pkg) && msg.includes("outside the allowlist")),
      `expected failure for ${pkg}, got: ${result.failures.join("; ")}`,
    );
  }
});

test("checkNpmLockfile rejects missing, empty, or malformed license fields", () => {
  const lockfile: NpmLockfile = {
    lockfileVersion: 3,
    packages: {
      "": { name: "sample" },
      "node_modules/no-license": { version: "1.0.0" },
      "node_modules/empty-license": { version: "1.0.0", license: "   " },
      "node_modules/non-string-license": { version: "1.0.0", license: { type: "MIT" } },
      "node_modules/bad-spdx": { version: "1.0.0", license: "SEE LICENSE IN README.md" },
    },
  };
  const result = checkNpmLockfile({ root: "packages/sample", lockfile });
  assert.equal(result.failures.length, 4);
  assert.ok(result.failures.some((msg) => msg.includes("no-license") && msg.includes("no SPDX")));
  assert.ok(
    result.failures.some((msg) => msg.includes("empty-license") && msg.includes("no SPDX")),
  );
  assert.ok(
    result.failures.some((msg) => msg.includes("non-string-license") && msg.includes("no SPDX")),
  );
  assert.ok(result.failures.some((msg) => msg.includes("bad-spdx")));

  const missingPackages = checkNpmLockfile({ root: "packages/broken", lockfile: {} });
  assert.equal(missingPackages.failures.length, 1);
});

test("lightningcss MPL-2.0 build-only exception is allowed only for transitive dev Vite/Tailwind builds", () => {
  const lockfile: NpmLockfile = {
    lockfileVersion: 3,
    packages: {
      "": { name: "dui-canvas", devDependencies: { "@tailwindcss/vite": "4.3.5", vite: "8.3.8" } },
      "node_modules/vite": {
        version: "8.3.8",
        license: "MIT",
        dev: true,
        resolved: "https://registry.npmjs.org/vite/-/vite-8.3.8.tgz",
      },
      "node_modules/@tailwindcss/vite": {
        version: "4.3.5",
        license: "MIT",
        dev: true,
        dependencies: { lightningcss: "1.33.0" },
        resolved: "https://registry.npmjs.org/@tailwindcss/vite/-/vite-4.3.5.tgz",
      },
      "node_modules/lightningcss": {
        version: "1.33.0",
        license: "MPL-2.0",
        dev: true,
        optionalDependencies: { "lightningcss-darwin-arm64": "1.33.0" },
        resolved: "https://registry.npmjs.org/lightningcss/-/lightningcss-1.33.0.tgz",
      },
      "node_modules/lightningcss-darwin-arm64": {
        version: "1.33.0",
        license: "MPL-2.0",
        dev: true,
        optional: true,
        resolved:
          "https://registry.npmjs.org/lightningcss-darwin-arm64/-/lightningcss-darwin-arm64-1.33.0.tgz",
      },
    },
  };
  const result = checkNpmLockfile({
    root: "apps/canvas",
    lockfile,
    manifest: { devDependencies: { "@tailwindcss/vite": "4.3.5", vite: "8.3.8" } },
    viteConfig: VALID_VITE_CONFIG,
  });
  assert.deepEqual(result.failures, []);
  assert.equal(result.usedExceptions.has("lightningcss"), true);
});

test("lightningcss is rejected if placed in runtime dependencies, prod lockfile entries, direct devDependencies, non-registry source, or unguarded Vite config", () => {
  // 1. Production entry in lockfile (missing dev: true)
  const prodLock: NpmLockfile = {
    lockfileVersion: 3,
    packages: {
      "": { name: "web-app", dependencies: { "css-wrapper": "1.0.0" } },
      "node_modules/css-wrapper": {
        version: "1.0.0",
        license: "MIT",
        dependencies: { lightningcss: "1.33.0" },
      },
      "node_modules/lightningcss": {
        version: "1.33.0",
        license: "MPL-2.0",
        resolved: "https://registry.npmjs.org/lightningcss/-/lightningcss-1.33.0.tgz",
      },
    },
  };
  const prodResult = checkNpmLockfile({
    root: "apps/web",
    lockfile: prodLock,
    manifest: { dependencies: { "css-wrapper": "1.0.0" } },
  });
  assert.ok(
    prodResult.failures.some((msg) => msg.includes("reachable at runtime")),
    `expected runtime failure, got: ${prodResult.failures.join("; ")}`,
  );

  // 2. Runtime reachability detected via lockfile graph even if dev: true was forged
  const forgedDevLock: NpmLockfile = {
    lockfileVersion: 3,
    packages: {
      "": { name: "web-app", dependencies: { "css-wrapper": "1.0.0" } },
      "node_modules/css-wrapper": {
        version: "1.0.0",
        license: "MIT",
        dependencies: { lightningcss: "1.33.0" },
      },
      "node_modules/lightningcss": {
        version: "1.33.0",
        license: "MPL-2.0",
        dev: true,
        resolved: "https://registry.npmjs.org/lightningcss/-/lightningcss-1.33.0.tgz",
      },
    },
  };
  assert.equal(
    npmRuntimeClosure(forgedDevLock.packages ?? {}).has("node_modules/lightningcss"),
    true,
  );
  const forgedResult = checkNpmLockfile({
    root: "apps/web",
    lockfile: forgedDevLock,
    manifest: { dependencies: { "css-wrapper": "1.0.0" } },
  });
  assert.ok(forgedResult.failures.some((msg) => msg.includes("reachable at runtime")));

  // 3. Direct runtime dependency in package.json
  const directRuntimeResult = checkNpmLockfile({
    root: "apps/web",
    lockfile: { lockfileVersion: 3, packages: { "": {} } },
    manifest: { dependencies: { lightningcss: "1.33.0" } },
  });
  assert.ok(directRuntimeResult.failures.some((msg) => msg.includes("runtime dependencies")));

  // 4. Non-registry tarball
  const forkLock: NpmLockfile = {
    lockfileVersion: 3,
    packages: {
      "": {},
      "node_modules/vite": { version: "8.3.8", license: "MIT", dev: true },
      "node_modules/lightningcss": {
        version: "1.33.0",
        license: "MPL-2.0",
        dev: true,
        resolved: "https://example.com/forked-lightningcss.tgz",
      },
    },
  };
  const forkResult = checkNpmLockfile({ root: "apps/web", lockfile: forkLock });
  assert.ok(forkResult.failures.some((msg) => msg.includes("not an unmodified npm registry copy")));

  // 5. Vite config missing browser bundle guard
  const unguardedLock: NpmLockfile = {
    lockfileVersion: 3,
    packages: {
      "": {},
      "node_modules/vite": { version: "8.3.8", license: "MIT", dev: true },
      "node_modules/lightningcss": {
        version: "1.33.0",
        license: "MPL-2.0",
        dev: true,
        resolved: "https://registry.npmjs.org/lightningcss/-/lightningcss-1.33.0.tgz",
      },
    },
  };
  const unguardedResult = checkNpmLockfile({
    root: "apps/web",
    lockfile: unguardedLock,
    viteConfig: { path: "apps/web/vite.config.ts", content: "export default defineConfig({});" },
  });
  assert.ok(unguardedResult.failures.some((msg) => msg.includes("guard browser bundles")));
});

test("lru-cache BlueOak-1.0.0 exception is scoped strictly to root lockfile dev dependencies", () => {
  const lockfile: NpmLockfile = {
    lockfileVersion: 3,
    packages: {
      "": { devDependencies: { jsdom: "31.0.1" } },
      "node_modules/lru-cache": {
        version: "11.5.4",
        license: "BlueOak-1.0.0",
        dev: true,
        resolved: "https://registry.npmjs.org/lru-cache/-/lru-cache-11.5.4.tgz",
      },
    },
  };
  const rootResult = checkNpmLockfile({ root: ".", lockfile });
  assert.deepEqual(rootResult.failures, []);
  assert.equal(rootResult.usedExceptions.has("lru-cache"), true);

  const nonRootResult = checkNpmLockfile({ root: "packages/db", lockfile });
  assert.ok(nonRootResult.failures.some((msg) => msg.includes("scoped outside")));
});

test("checkBuildOnlyExclusion enforces release archive, build.rs, manifests, and browser assets", () => {
  const cleanRelease = `function assertNoBuildOnlyArtifacts(d) { /lightningcss/.test(d); }`;
  assert.deepEqual(
    checkBuildOnlyExclusion({
      packageReleaseSource: cleanRelease,
      buildRsSource: "fn main() {}",
      manifests: [{ path: "package.json", manifest: { devDependencies: { vite: "8.3.8" } } }],
      builtAssetFiles: [
        {
          path: "apps/canvas/dist/assets/index.css",
          content: ":root { --lightningcss-light: initial; --lightningcss-dark: ; }",
        },
      ],
    }),
    [],
  );

  const failures = checkBuildOnlyExclusion({
    packageReleaseSource: "const archive = tar(); // copies node_modules/lightningcss",
    buildRsSource: 'let _ = "lightningcss";',
    manifests: [
      { path: "apps/web/package.json", manifest: { dependencies: { lightningcss: "1.33.0" } } },
    ],
    builtAssetFiles: [
      { path: "apps/web/dist/lightningcss.darwin-arm64.node" },
      {
        path: "apps/web/dist/assets/app.js",
        content: 'import "node_modules/lightningcss/node/index.js";',
      },
    ],
  });
  assert.equal(failures.length, 6);
});

test("skipReason skips fixtures/ and examples/ only, and examples/locale-products fails strict check directly", () => {
  assert.ok(skipReason("fixtures/replay/package-lock.json"));
  assert.ok(skipReason("examples/locale-products/package-lock.json"));
  assert.equal(skipReason("package-lock.json"), undefined);
  assert.equal(skipReason("apps/canvas/package-lock.json"), undefined);
  assert.equal(skipReason("packages/db/package-lock.json"), undefined);
  assert.equal(skipReason("adapters/render-web/package-lock.json"), undefined);

  const exampleLock = JSON.parse(
    readFileSync("examples/locale-products/package-lock.json", "utf8"),
  ) as NpmLockfile;
  const exampleResult = checkNpmLockfile({
    root: "examples/locale-products",
    lockfile: exampleLock,
  });
  assert.equal(exampleResult.failures.length, 15);
});

test("release code that moved to a module of its own is still checked", () => {
  const files: Record<string, string> = {
    "scripts/package-release.mts": `import { join } from "node:path";
      import { archive } from "./release/archive.mts";
      function assertNoBuildOnlyArtifacts() { return /lightningcss/; }`,
    "scripts/release/archive.mts": `import { root } from "../package-release.mts";
      const late = () => import("./late.mts");`,
    "scripts/release/late.mts": `copy("node_modules/lightningcss");`,
  };
  const read = (path: string): string => {
    const source = files[path];
    assert.ok(source !== undefined, path);
    return source;
  };
  const failures = checkBuildOnlyExclusion({
    packageReleaseSource: sourceWithLocalImports("scripts/package-release.mts", read),
    buildRsSource: "",
    manifests: [],
  });
  assert.equal(failures.length, 1);
  assert.match(failures[0] ?? "", /must not copy or package node_modules/);
});

test("the six licences of V8 are allowed only inside the v8 crate's record", async () => {
  const { checkEmbedded, lockVersions } = await import("./check-licenses.mts");
  const notices =
    "V8 15.8.62.23 in the v8 crate 158.1.0 (rusty_v8 tag v158.1.0)\n" +
    "=".repeat(79) +
    "\nV8: LICENSE.fdlibm\nSource: x\n" +
    "=".repeat(79) +
    "\nV8: third_party/v8/builtins/LICENSE\nSource: x\n";
  const v8 = (license: string, notice = "V8: LICENSE.fdlibm") => ({
    package: "v8",
    version: "158.1.0",
    notices: "NOTICES",
    components: [{ name: "c", license, notice }],
  });
  // Every exception must be used, so a record with only some of them names the others as unused.
  const outsideAllowlist = (failures: string[]) =>
    failures.filter((f) => f.includes("outside the allowlist"));
  assert.deepEqual(outsideAllowlist(checkEmbedded(v8("SunPro"), ["158.1.0"], notices)), []);
  assert.deepEqual(
    outsideAllowlist(
      checkEmbedded(v8("PSF-2.0", "V8: third_party/v8/builtins/LICENSE"), ["158.1.0"], notices),
    ),
    [],
  );
  // The same licence on any other package stays outside the allowlist.
  const other = { ...v8("PSF-2.0"), package: "another-crate" };
  assert.equal(
    outsideAllowlist(
      checkEmbedded(other, ["158.1.0"], notices.replace("v8 crate", "another-crate crate")),
    ).length,
    1,
  );
  // A licence that is neither allowed nor one of the six fails for v8 too.
  assert.equal(outsideAllowlist(checkEmbedded(v8("GPL-2.0-only"), ["158.1.0"], notices)).length, 1);
  // The record and its notices belong to the version in Cargo.lock.
  assert.ok(
    checkEmbedded(v8("SunPro"), ["159.0.0"], notices).some((f) =>
      f.includes("Cargo.lock has v8 159.0.0"),
    ),
  );
  assert.ok(
    checkEmbedded(v8("SunPro"), ["158.1.0"], notices.replace("158.1.0", "157.0.0")).some((f) =>
      f.includes("first line"),
    ),
  );
  // A component whose notice is missing fails.
  assert.ok(
    checkEmbedded(v8("SunPro", "V8: LICENSE.v8"), ["158.1.0"], notices).some((f) =>
      f.includes("no notice"),
    ),
  );
  assert.deepEqual(
    lockVersions(
      '[[package]]\nname = "v8"\nversion = "158.1.0"\n[[package]]\nname = "v8-x"\nversion = "1.0.0"\n',
      "v8",
    ),
    ["158.1.0"],
  );
});

test("an approved V8 licence on an npm package is still refused", () => {
  const lockfile: NpmLockfile = {
    lockfileVersion: 3,
    packages: {
      "": { name: "sample" },
      "node_modules/psf-pkg": { version: "1.0.0", license: "PSF-2.0" },
      "node_modules/sunpro-pkg": { version: "1.0.0", license: "SunPro" },
    },
  };
  const result = checkNpmLockfile({ root: "packages/sample", lockfile });
  assert.equal(
    result.failures.filter((failure) => failure.includes("outside the allowlist")).length,
    2,
  );
});
