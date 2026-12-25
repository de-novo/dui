import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

test("the platform picture command loads its native-map and platform imports before drawing", () => {
  // An empty selection reaches the host check without needing pictures or a renderer.
  // The command clears its output directory, so always give it an isolated one.
  const out = mkdtempSync(join(tmpdir(), "dui-pictures-"));
  try {
    const result = spawnSync(
      process.execPath,
      [
        "compare-platform-pictures.mjs",
        "--host",
        "appkit",
        "--filter",
        "no-such-case",
        "--out",
        out,
      ],
      { cwd: import.meta.dirname, encoding: "utf8" },
    );
    assert.ifError(result.error);
    assert.match(result.stderr, /Error: no pictures of the appkit host/);
    assert.equal(result.status, 1);
  } finally {
    rmSync(out, { recursive: true, force: true });
  }
});
