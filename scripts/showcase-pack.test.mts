import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test, type TestContext } from "node:test";
import { crc32, deflateSync } from "node:zlib";
import type { Comparison, ComparisonFrame } from "../apps/canvas/src/data/comparison.ts";
import type { ShowcaseProject } from "./prepare-showcase.mts";
import { checkPack, installComparisons, match } from "./showcase-pack.mts";

const hash = (data: string | Buffer) => createHash("sha256").update(data).digest("hex");
const license = "MIT License\n";
const spec: ShowcaseProject = {
  key: "sample",
  name: "Sample",
  stack: "Test",
  project: "example/sample",
  repo: "https://github.com/example/sample.git",
  commit: "a".repeat(40),
  license: "MIT",
  licenseFile: "LICENSE",
  licenseSha256: hash(license),
  subdir: ".",
  kind: "static",
  staticSubdir: "dist",
  port: 4880,
  route: "/demo",
  install: ["npm", "ci"],
  build: [["npm", "run", "build"]],
};
const context = { locale: "en-US", colorScheme: "light", reducedMotion: true };
const evidence = { buildSha256: hash("build"), initialHtmlSha256: hash("document") };
const { key, commit, route } = spec;
const common = { key, commit, route, width: 390, height: 844, ...context, ...evidence };
const original = { ...common, status: "captured", nodes: 24, visible: 18 };
const rendered = {
  ...common,
  status: "rendered",
  source: "project-map",
  mode: "execute",
  visible: 9,
};

test("both sides must identify the same pinned route, viewport, document, build and context", () => {
  match(spec, 390, 844, original, rendered);
  for (const [field, value] of Object.entries({
    key: "other",
    commit: "b".repeat(40),
    route: "/",
    width: 391,
    height: 843,
    locale: "ko-KR",
    colorScheme: "dark",
    reducedMotion: false,
    buildSha256: hash("other"),
    initialHtmlSha256: hash("other"),
  })) {
    assert.throws(() => match(spec, 390, 844, { ...original, [field]: value }, rendered), field);
    assert.throws(() => match(spec, 390, 844, original, { ...rendered, [field]: value }), field);
  }
  for (const field of ["buildSha256", "initialHtmlSha256"]) {
    for (const value of [undefined, "bad"]) {
      assert.throws(
        () =>
          match(spec, 390, 844, { ...original, [field]: value }, { ...rendered, [field]: value }),
        field,
      );
    }
  }
});

test("chart comparisons reject unavailable and static reconstructions", () => {
  const charts = { ...spec, chartCount: 1 };
  for (const change of [
    { mode: "static" },
    { status: "unrenderable", reason: "empty-reconstruction" },
  ]) {
    assert.throws(
      () => match(charts, 390, 844, original, { ...rendered, ...change }),
      /Charts require/,
    );
  }
});

test("rendering requires explicit provenance, or an explained unrenderable result", () => {
  match(spec, 390, 844, original, { ...rendered, source: "served-document", mode: "static" });
  match(spec, 390, 844, original, { ...common, status: "unrenderable", reason: "unmapped-route" });
  for (const change of [{ status: "unavailable" }, { nodes: 9 }, { visible: 2 }])
    assert.throws(() => match(spec, 390, 844, { ...original, ...change }, rendered));
  for (const change of [
    { source: undefined },
    { source: "browser" },
    { mode: "capture" },
    { visible: 1 },
    { status: "unknown" },
    { status: "unrenderable", reason: "" },
  ])
    assert.throws(() => match(spec, 390, 844, original, { ...rendered, ...change }));
});

function workspace(t: TestContext) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "dui-comparisons-"));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  return dir;
}

// Two-tone grayscale PNGs permit independent size and digest checks without a browser.
function png(width: number, height: number, shade: number) {
  function u32(value: number) {
    const bytes = Buffer.alloc(4);
    bytes.writeUInt32BE(value);
    return bytes;
  }
  function chunk(name: string, bytes: Buffer) {
    const data = Buffer.concat([Buffer.from(name), bytes]);
    return Buffer.concat([u32(bytes.length), data, u32(crc32(data))]);
  }
  const row = Buffer.alloc(width + 1, shade);
  row[0] = 0;
  row.fill(255, 1, width / 2 + 1);
  return Buffer.concat([
    Buffer.from("89504e470d0a1a0a", "hex"),
    chunk("IHDR", Buffer.concat([u32(width), u32(height), Buffer.from([8, 0, 0, 0, 0])])),
    chunk("IDAT", deflateSync(Buffer.concat(Array(height).fill(row)))),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

function fixture(root: string, projectSpec = spec) {
  const dir = path.join(root, projectSpec.key);
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, "LICENSE"), license);
  const save = (data: Comparison) =>
    fs.writeFileSync(path.join(dir, "comparison.json"), JSON.stringify(data));
  const { name, project, stack, route, commit } = projectSpec;
  const frames: ComparisonFrame[] = [
    [390, 844],
    [1440, 920],
  ].map(([width, height]) => {
    const original = "original-" + width + ".png";
    const image = "dui-" + width + ".png";
    const reference = png(width, height, 0);
    const result = png(width, height, 80);
    fs.writeFileSync(path.join(dir, original), reference);
    fs.writeFileSync(path.join(dir, image), result);
    return {
      width,
      height,
      original,
      originalSha256: hash(reference),
      nodes: 24,
      visible: 18,
      ...evidence,
      reconstruction: {
        source: "project-map",
        image,
        imageSha256: hash(result),
        modelSha256: hash("model"),
        rendererSha256: hash("renderer"),
        duiVersion: "0.2.0",
        mode: "execute",
        changedPixels: (width * height) / 2,
        unknownLayoutReads: 0,
        unresolved: 0,
        placeholders: 0,
        sourceComponents: 1,
        sourceScreens: 1,
        sourceSlots: 1,
      },
    };
  });
  const data: Comparison = {
    name,
    project,
    stack,
    route,
    commit,
    ...context,
    trackedChanges: 0,
    trackedDiffSha256: null,
    frames,
  };
  save(data);
  return { dir, data, save };
}

test("published packs reject stale metadata, invalid counts, misplaced files and private fields", (t) => {
  const { dir, data, save } = fixture(workspace(t));
  assert.deepEqual(checkPack(spec, dir), data);
  // A matching digest outside the pack cannot authorize a noncanonical path.
  for (const file of ["original-1440.png", "dui-390.png"])
    fs.copyFileSync(path.join(dir, file), path.join(dir, "..", file));
  function rejects(change: (pack: Comparison) => void) {
    const copy = structuredClone(data);
    change(copy);
    save(copy);
    assert.throws(() => checkPack(spec, dir));
  }
  for (const patch of [
    { route: "/" },
    { trackedChanges: 1 },
    { trackedDiffSha256: hash("diff") },
    { rawHtml: "private" },
  ])
    rejects((p) => Object.assign(p, patch));
  rejects((p) => p.frames.reverse());
  rejects((p) => p.frames.pop());
  for (const patch of [
    { buildSha256: hash("different") },
    { initialHtmlSha256: "bad" },
    { visible: 25 },
    { original: "../original-1440.png" },
    { reconstruction: null },
    { rawHtml: "private" },
  ])
    rejects((p) => Object.assign(p.frames[1], patch));
  for (const patch of [
    { source: "capture" },
    { image: "../dui-390.png" },
    { modelSha256: "bad" },
    { changedPixels: 390 * 844 + 1 },
    { unknownLayoutReads: -1 },
    { sourceScreens: 0.5 },
    { rawModel: "private" },
  ])
    rejects((p) => Object.assign(p.frames[0].reconstruction!, patch));
});

test("tampered license and missing, swapped or incorrectly sized PNGs fail verification", (t) => {
  const { dir, data, save } = fixture(workspace(t));
  for (const name of ["LICENSE", "original-390.png", "dui-1440.png"]) {
    const file = path.join(dir, name);
    const contents = fs.readFileSync(file);
    fs.unlinkSync(file);
    assert.throws(() => checkPack(spec, dir));
    fs.writeFileSync(file, Buffer.concat([contents, Buffer.from("changed")]));
    assert.throws(() => checkPack(spec, dir));
    fs.writeFileSync(file, contents);
  }
  assert.deepEqual(checkPack(spec, dir), data);
  const frame = data.frames[0];
  fs.copyFileSync(path.join(dir, frame.reconstruction!.image), path.join(dir, frame.original));
  assert.throws(() => checkPack(spec, dir));
  const wrongSize = png(392, 844, 0);
  fs.writeFileSync(path.join(dir, frame.original), wrongSize);
  frame.originalSha256 = hash(wrongSize);
  save(data);
  assert.throws(() => checkPack(spec, dir));
});

test("installation preserves maps and publishes only allowlisted files for comparison-only runs", (t) => {
  const root = workspace(t);
  const archive = path.join(root, "archive");
  const mapped: ShowcaseProject = {
    ...spec,
    key: "mapped",
    name: "Mapped",
    archive: { kind: "static-build", maxRoutes: 2 },
  };
  const catalog = [mapped, spec];
  const existing = fixture(root, mapped);
  const extra = fixture(root);
  Object.assign(extra.data.frames[1], { reconstruction: null, reason: "unmapped-route" });
  extra.save(extra.data);
  fs.writeFileSync(path.join(extra.dir, "initial.html"), "private");
  const graph = path.join(archive, mapped.key, "graph.json");
  fs.mkdirSync(path.dirname(graph), { recursive: true });
  fs.writeFileSync(graph, "original map");
  const run = {
    key: mapped.key,
    liveAvailable: true,
    projectId: "original",
    diffWith: ["baseline"],
  };
  const runs: Record<string, unknown>[] = [{ ...run }];
  installComparisons(archive, runs, new Set([mapped.key]), root, catalog);
  assert.deepEqual([...runs], [{ ...run, comparison: existing.data }]);
  assert(!fs.existsSync(path.join(archive, key)));
  installComparisons(archive, runs, null, root, catalog);
  installComparisons(archive, runs, null, root, catalog);
  assert.equal(runs.length, 2);
  assert.equal(fs.readFileSync(graph, "utf8"), "original map");
  assert.deepEqual(runs[0], { ...run, comparison: existing.data });
  assert.equal(runs[1].key, key);
  assert.equal(runs[1].comparisonOnly, true);
  assert.equal(runs[1].liveAvailable, false);
  assert.deepEqual(runs[1].comparison, extra.data);
  assert.deepEqual(fs.readdirSync(path.join(archive, key)).sort(), [
    "LICENSE",
    "comparison.json",
    "dui-390.png",
    "original-1440.png",
    "original-390.png",
  ]);
  assert.throws(
    () => installComparisons(archive, [], null, root, catalog),
    /Missing multi-route archive/,
  );
});
