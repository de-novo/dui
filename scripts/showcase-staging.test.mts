import { strict as assert } from "node:assert";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";

test("install-ref staging is explicit and never copies a partial demo", (t) => {
  const cwd = fs.mkdtempSync(path.join(os.tmpdir(), "pages-stage-"));
  t.after(() => fs.rmSync(cwd, { recursive: true, force: true }));
  const file = (name: string, content: string) => {
    const dest = path.join(cwd, name);
    fs.mkdirSync(path.dirname(dest), { recursive: true });
    fs.writeFileSync(dest, content);
  };
  file("scripts/install", "echo v1.2.3\n");
  file("site/dist/index.html", "<span data-install-ref>main</span>");
  const run = (dest: string, ...args: string[]) =>
    spawnSync(
      process.execPath,
      [
        ...process.execArgv.filter((a) => a === "--experimental-strip-types"),
        path.resolve("scripts/stage-pages.mts"),
        dest,
        ...args,
      ],
      { cwd, encoding: "utf8" },
    );
  assert.equal(run("source", "--source-only").status, 0);
  assert.match(fs.readFileSync(path.join(cwd, "source/index.html"), "utf8"), />v1.2.3</);
  assert.notEqual(run("missing").status, 0);
  file("site/demo/archive/runs.json", "[]");
  assert.notEqual(run("empty").status, 0);
  assert.equal(run("isolated", "--source-only").status, 0);
  assert(!fs.existsSync(path.join(cwd, "isolated/demo")));
  file("site/demo/archive/runs.json", '[{"key":"workspace"}]');
  assert.notEqual(run("missing-graph").status, 0);
});
