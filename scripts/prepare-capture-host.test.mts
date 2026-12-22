import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { prepareIsolatedCapture } from "./prepare-capture-host.mts";

test("Workspace capture builds only indexed files and leaves the checkout clean", (t) => {
  const root = mkdtempSync(join(tmpdir(), "dui-pr-host-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const app = "adapters/render-gpui/fixtures/workspace";
  const project = join(root, "repo", app);
  const stage = join(root, "stage");
  mkdirSync(project, { recursive: true });
  mkdirSync(stage);
  const git = (...args: string[]) =>
    execFileSync("git", args, { cwd: join(root, "repo"), encoding: "utf8" });
  git("init", "-q");
  writeFileSync(
    join(project, "package.json"),
    JSON.stringify({
      name: "fixture",
      scripts: { build: `node -e "require('node:fs').copyFileSync('input file','output')"` },
    }),
  );
  writeFileSync(
    join(project, "package-lock.json"),
    JSON.stringify({ name: "fixture", lockfileVersion: 3, packages: { "": { name: "fixture" } } }),
  );
  writeFileSync(join(project, "input file"), "tracked");
  git("add", ".");
  writeFileSync(join(project, "local-only"), "untracked");
  const before = git("status", "--porcelain");
  const env = { ...process.env, HOME: stage, npm_config_offline: "true" };
  assert.equal(prepareIsolatedCapture(project, "other", env, stage), undefined);
  const profile = prepareIsolatedCapture(project, app, env, stage);
  assert.ok(profile);
  const spec = JSON.parse(readFileSync(profile, "utf8"));
  assert.deepEqual(spec.widths, [390, 1440]);
  assert.deepEqual(
    spec.scenarios.map((item: { path: string }) => item.path),
    ["/overview", "/orders", "/orders/detail", "/settings"],
  );
  const copy = spec.command.at(-1);
  assert.equal(readFileSync(join(copy, "output"), "utf8"), "tracked");
  assert.equal(existsSync(join(copy, "local-only")), false);
  assert.equal(git("status", "--porcelain"), before);
});
