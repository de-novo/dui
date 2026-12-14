import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

test("viewer installer checks the built binary before replacing an existing installation", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "dui-install-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const stub = (name: string, command: string) =>
    writeFileSync(join(dir, name), "#!/bin/sh\nset -eu\n" + command + "\n", { mode: 0o755 });
  stub("git", 'for arg do dest=$arg; done; mkdir -p "$dest"');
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
