import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test, type TestContext } from "node:test";
import {
  buildDigest,
  checkoutProject,
  prepareProject,
  projects,
  validateProjects,
  verifyProject,
  type ShowcaseProject,
} from "./prepare-showcase.mts";

function fixture(t: TestContext) {
  const cache = fs.mkdtempSync(path.join(os.tmpdir(), "dui-pins-"));
  t.after(() => fs.rmSync(cache, { recursive: true, force: true }));
  const root = path.join(cache, "sample");
  const put = (name: string, text: string) => {
    const file = path.join(root, name);
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, text);
  };
  const git = (...args: string[]) =>
    execFileSync("git", ["-c", "core.hooksPath=/dev/null", "-c", "commit.gpgsign=false", ...args], {
      cwd: root,
      encoding: "utf8",
    }).trim();
  const license = "MIT License\n";
  put("LICENSE", license);
  put(".gitignore", "dist/\nnode_modules/\n");
  put("apps/main/source.txt", "sample");
  put("apps/main/dist/index.html", "<!doctype html>");
  git("init", "--quiet");
  git("remote", "add", "origin", "https://github.com/example/sample.git");
  git("add", ".");
  git(
    "-c",
    "user.name=Fixture",
    "-c",
    "user.email=sample@example.invalid",
    "commit",
    "--quiet",
    "--signoff",
    "-m",
    "test: create source fixture",
  );
  const spec: ShowcaseProject = {
    key: "sample",
    name: "Sample",
    stack: "Test",
    project: "example/sample",
    repo: "https://github.com/example/sample.git",
    commit: git("rev-parse", "HEAD"),
    license: "MIT",
    licenseFile: "LICENSE",
    licenseSha256: createHash("sha256").update(license).digest("hex"),
    subdir: "apps/main",
    kind: "static",
    staticSubdir: "dist",
    port: 8882,
    route: "/",
    install: ["node", "-e", "process.exit(1)"],
    build: [["node", "-e", "require('node:fs').writeFileSync('apps/main/dist/index.html','new')"]],
  };
  return { spec, cache, root, put, git };
}

test("catalog rejects duplicate identities, ambiguous origins, invalid pins and escaping paths", () => {
  const sample = projects[0];
  for (const invalid of [
    { repo: sample.repo + "/other" },
    { commit: "main" },
    { licenseSha256: "0" },
    { key: "../other" },
    { subdir: "apps/../escape" },
    { staticSubdir: "/tmp/demo" },
    { route: "//example.invalid/" },
    { route: "/\\example.invalid" },
    { install: ["anything"] },
    { build: [] },
    { chartCount: 0 },
    { chartCount: 1.5 },
    { chartCount: 9 },
  ])
    assert.throws(() => validateProjects([{ ...sample, ...invalid }]), /Invalid/);
  assert.throws(() => validateProjects([sample, { ...sample, port: 12340 }]), /duplicate/);
  assert.throws(() => validateProjects([sample, { ...sample, key: "other" }]), /duplicate/);
});

test("clean pinned input permits an existing dependency cache and resolves the app root", (t) => {
  const { spec, root, cache, put } = fixture(t);
  put("node_modules/installed/index.js", "module.exports = {}");
  const original = verifyProject(spec, root);
  assert.equal(original.checkoutDir, root);
  assert.equal(original.projectRoot, path.join(root, "apps/main"));
  assert.equal(original.buildRoot, path.join(root, "apps/main/dist"));
  assert.equal(original.trackedChanges, 0);
  assert.equal(original.trackedDiffSha256, null);
  const rebuilt = prepareProject(spec, cache);
  assert.notEqual(rebuilt.buildDigest, original.buildDigest);
  assert.equal(rebuilt.buildDigest, verifyProject(spec, root).buildDigest);
});

test("a missing build, wrong commit, substituted origin or missing license cannot verify", (t) => {
  const { spec, root, put, git } = fixture(t);
  assert.throws(() => verifyProject({ ...spec, commit: "0".repeat(40) }, root), /pin/);
  git("remote", "set-url", "origin", "https://github.com/another/sample.git");
  assert.throws(() => verifyProject(spec, root), /pin/);
  git("remote", "set-url", "origin", spec.repo);
  put("apps/main/dist/index.html", "");
  assert.throws(() => verifyProject(spec, root), /incomplete/);
  fs.unlinkSync(path.join(root, "apps/main/dist/index.html"));
  assert.throws(() => verifyProject(spec, root), /incomplete/);
  put("LICENSE", "MIT License\nchanged");
  assert.throws(() => verifyProject(spec, root), /license/);
  fs.unlinkSync(path.join(root, "LICENSE"));
  assert.throws(() => verifyProject(spec, root), /license/);
});

test("a source diff is reported by hash and blocks a new build before running commands", (t) => {
  const { spec, root, cache, put } = fixture(t);
  put("untracked.txt", "uncommitted");
  assert.throws(() => checkoutProject(spec, cache), /unmodified/);
  fs.unlinkSync(path.join(root, "untracked.txt"));
  put("apps/main/source.txt", "local change");
  const v = verifyProject(spec, root);
  assert.equal(v.trackedChanges, 1);
  assert.match(v.trackedDiffSha256 ?? "", /^[0-9a-f]{64}$/);
  assert(!JSON.stringify(v).includes("local change"));
  assert.throws(() => prepareProject(spec, cache), /unmodified/);
});

test("digest includes byte content, names and served public assets but not transient server cache", (t) => {
  const { spec, root, put } = fixture(t);
  const next: ShowcaseProject = { ...spec, kind: "next-start", staticSubdir: ".next" };
  const app = path.join(root, "apps/main");
  put("apps/main/.next/static/a.js", "first");
  put("apps/main/.next/server/page.js", "page");
  put("apps/main/.next/BUILD_ID", "id");
  const first = verifyProject(next, root).buildDigest;
  put("apps/main/.next/server/route-cache/temp", "changed");
  assert.equal(buildDigest(next, app), first);
  put("apps/main/public/image.png", "one");
  const second = buildDigest(next, app);
  assert.notEqual(first, second);
  put("apps/main/public/image.png", "two");
  const third = buildDigest(next, app);
  assert.notEqual(second, third);
  fs.renameSync(path.join(app, "public/image.png"), path.join(app, "public/other.png"));
  assert.notEqual(buildDigest(next, app), third);
});

test("reject symlinked assets and intermediate build paths", (t) => {
  const { spec, root } = fixture(t);
  fs.symlinkSync("../../source.txt", path.join(root, "apps/main/dist/asset"));
  assert.throws(() => verifyProject(spec, root), /link/);
  fs.symlinkSync("apps", path.join(root, "alias"));
  assert.throws(() => verifyProject({ ...spec, subdir: "alias/main" }, root), /directory/);
});
