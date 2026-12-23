import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

// The installer builds with Node.js 26 and fetches it when the machine has another version;
// this one says it is 26 and runs everything else in the real one, so the test stays offline.
const NODE_26 = `
  if [ "$1" = -p ]; then echo 26; exit 0; fi
  exec "${process.execPath}" "$@"
`;

test("viewer installer checks the built binary before replacing an existing installation", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "dui-install-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const stub = (name: string, command: string) =>
    writeFileSync(join(dir, name), "#!/bin/sh\nset -eu\n" + command + "\n", { mode: 0o755 });
  stub("git", 'for arg do dest=$arg; done; mkdir -p "$dest"');
  stub("node", NODE_26);
  stub("npm", "exit 0");
  stub("rustc", "echo 'host: test'");
  stub(
    "cargo",
    `
    if [ "$1" = --version ]; then exit 0; fi
    echo "$@" > "$HOME/args"
    while [ "$1" != --target-dir ]; do shift; done
    mkdir -p "$2/test/release"
    cp "$HOME/candidate" "$2/test/release/dui"
  `,
  );
  const run = (mode: string, version: object) => {
    stub("candidate", "echo '" + JSON.stringify(version) + "'");
    return spawnSync("sh", [join(import.meta.dirname, "install")], {
      encoding: "utf8",
      env: {
        PATH: dir + ":" + process.env.PATH,
        HOME: dir,
        DUI_TAG: "example",
        DUI_INSTALL_DIR: dir,
        DUI_NO_MODIFY_PATH: "1",
        DUI_VIEWER_ONLY: mode,
      },
    });
  };
  const installed = () => readFileSync(join(dir, "dui"), "utf8");
  stub("dui", "echo original");
  const old = installed();
  for (const version of [
    { name: "dui" },
    { name: "dui", sourceEdit: true },
    { name: "dui", sourceEdit: "false" },
  ]) {
    const result = run("1", version);
    assert.match(result.stderr, /does not confirm a viewer-only build/);
    assert.notEqual(result.status, 0);
    assert.equal(installed(), old);
  }
  assert.notEqual(run("invalid", {}).status, 0);
  assert.equal(installed(), old);
  const viewer = run("1", { name: "dui", sourceEdit: false });
  assert.equal(viewer.status, 0, viewer.stderr);
  assert.match(installed(), /"sourceEdit":false/);
  assert.match(readFileSync(join(dir, "args"), "utf8"), /-p dui --no-default-features/);
  const regular = run("0", { name: "dui" });
  assert.equal(regular.status, 0, regular.stderr);
  assert.doesNotMatch(readFileSync(join(dir, "args"), "utf8"), /--no-default-features/);
});

test("installer builds GPUI-only checkouts and keeps the Canvas fallback for legacy tags", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "dui-install-gpui-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const stub = (name: string, command: string) =>
    writeFileSync(join(dir, name), "#!/bin/sh\nset -eu\n" + command + "\n", { mode: 0o755 });
  stub(
    "git",
    `
    for arg do dest=$arg; done
    mkdir -p "$dest/adapters/render-gpui" "$dest/crates/dui"
    : > "$dest/adapters/render-gpui/Trunk.toml"
    if [ -n "\${TEST_LEGACY_CANVAS:-}" ]; then
      mkdir -p "$dest/apps/canvas"
      printf '{}' > "$dest/apps/canvas/package.json"
    fi
    printf '%s\\n' "\${TEST_BUILD_RS:-DUI_SKIP_CANVAS}" > "$dest/crates/dui/build.rs"
  `,
  );
  stub("node", NODE_26);
  stub("npm", 'if [ "$1" = --version ]; then exit 0; fi\nprintf "%s\\n" "$*" >> "$HOME/npm-calls"');
  stub(
    "rustc",
    `
    if [ "$1" = --version ]; then exit 0; fi
    if [ "$1" = -vV ]; then echo 'host: test'; exit 0; fi
    exit 1
  `,
  );
  stub(
    "cargo",
    `
    if [ "$1" = --version ]; then exit 0; fi
    printf '%s\\n' "\${DUI_EMBED_GPUI_WASM:-}" > "$HOME/embed-gpui"
    while [ "$1" != --target-dir ]; do shift; done
    mkdir -p "$2/test/release"
    cp "$HOME/candidate" "$2/test/release/dui"
  `,
  );
  stub("candidate", 'echo \'{"name":"dui"}\'');

  const runCase = (extraEnv: Record<string, string>) => {
    rmSync(join(dir, "npm-calls"), { force: true });
    rmSync(join(dir, "embed-gpui"), { force: true });
    const env: Record<string, string> = {
      PATH: dir + ":" + process.env.PATH,
      HOME: dir,
      DUI_TAG: "example",
      DUI_INSTALL_DIR: dir,
      DUI_NO_MODIFY_PATH: "1",
      ...extraEnv,
    };
    const result = spawnSync("sh", [join(import.meta.dirname, "install")], {
      encoding: "utf8",
      env,
    });
    assert.equal(result.status, 0, result.stderr);
    return {
      npmCalls: readFileSync(join(dir, "npm-calls"), "utf8").trim().split("\n"),
      embedGpui: readFileSync(join(dir, "embed-gpui"), "utf8").trim(),
      stderr: result.stderr,
    };
  };

  // Modern checkouts have no apps/canvas: GPUI-only, never npm ci for Canvas.
  const modern = runCase({ DUI_GPUI_WEB_DIR: dir });
  assert.deepEqual(modern.npmCalls, ["ci --include=dev"]);
  assert.equal(modern.embedGpui, "1");
  assert.doesNotMatch(modern.stderr, /Canvas/);

  // Even an explicit DUI_EMBED_CANVAS=1 cannot install a removed viewer.
  const modernCanvasRequest = runCase({ DUI_GPUI_WEB_DIR: dir, DUI_EMBED_CANVAS: "1" });
  assert.deepEqual(modernCanvasRequest.npmCalls, ["ci --include=dev"]);
  assert.equal(modernCanvasRequest.embedGpui, "1");

  // Without Trunk or a GPUI web dir, a modern checkout explains how to embed GPUI.
  const modernNoTrunk = runCase({});
  assert.deepEqual(modernNoTrunk.npmCalls, ["ci --include=dev"]);
  assert.equal(modernNoTrunk.embedGpui, "");
  assert.doesNotMatch(modernNoTrunk.stderr, /Canvas fallback/);
  assert.match(modernNoTrunk.stderr, /GPUI WebAssembly viewer/);
  assert.match(modernNoTrunk.stderr, /Trunk/);
  assert.match(modernNoTrunk.stderr, /wasm32-unknown-unknown/);
  assert.match(modernNoTrunk.stderr, /DUI_GPUI_WEB_DIR/);

  // Legacy release tags that still ship apps/canvas keep their Canvas behavior.
  const legacy = { TEST_LEGACY_CANVAS: "1" };

  // GPUI-only build of a legacy tag skips apps/canvas npm ci.
  const gpuiOnly = runCase({ ...legacy, DUI_GPUI_WEB_DIR: dir });
  assert.deepEqual(gpuiOnly.npmCalls, ["ci --include=dev"]);
  assert.equal(gpuiOnly.embedGpui, "1");

  // Explicit DUI_EMBED_CANVAS=1 still installs apps/canvas dependencies on a legacy tag.
  const dualViewer = runCase({ ...legacy, DUI_GPUI_WEB_DIR: dir, DUI_EMBED_CANVAS: "1" });
  assert.deepEqual(dualViewer.npmCalls, ["ci --include=dev", "ci --prefix apps/canvas"]);
  assert.equal(dualViewer.embedGpui, "1");

  // Fallback without GPUI web dir or Trunk installs apps/canvas dependencies on a legacy tag.
  const canvasFallback = runCase(legacy);
  assert.deepEqual(canvasFallback.npmCalls, ["ci --include=dev", "ci --prefix apps/canvas"]);
  assert.equal(canvasFallback.embedGpui, "");
  assert.match(canvasFallback.stderr, /Canvas fallback/);

  // Older release tags without conditional canvas build.rs still install apps/canvas.
  const legacyTag = runCase({ ...legacy, DUI_GPUI_WEB_DIR: dir, TEST_BUILD_RS: "legacy" });
  assert.deepEqual(legacyTag.npmCalls, ["ci --include=dev", "ci --prefix apps/canvas"]);
  assert.equal(legacyTag.embedGpui, "1");
});
