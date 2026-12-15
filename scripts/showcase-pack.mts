/** Pack approved, offline screenshot pairs. Never copy raw models, HTML or app assets into Pages. */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { parseArgs } from "node:util";
import type { Comparison, ComparisonFrame } from "../apps/canvas/src/data/comparison.ts";
import {
  comparisonProjects as projects,
  verifyProject,
  type ShowcaseProject,
} from "./prepare-showcase.mts";
import { withChromiumPage, type ChromiumPage } from "./chromium-page.mts";

const context = { locale: "en-US", colorScheme: "light", reducedMotion: true };
export const sizes = [
  [390, 844],
  [1440, 920],
] as const;
const hash = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");
const read = (name: string) => JSON.parse(fs.readFileSync(name, "utf8"));
const digest = (value: unknown): string => {
  assert(typeof value === "string" && /^[a-f0-9]{64}$/.test(value), "missing SHA-256 evidence");
  return value;
};
function count(value: unknown) {
  assert(typeof value === "number" && Number.isSafeInteger(value) && value >= 0, "invalid count");
  return value;
}
function image(file: string, sha: string, width: number, height: number) {
  const bytes = fs.readFileSync(file);
  assert.equal(hash(bytes), digest(sha), file);
  assert.equal(bytes.subarray(0, 8).toString("hex"), "89504e470d0a1a0a");
  assert.equal(bytes.readUInt32BE(16), width);
  assert.equal(bytes.readUInt32BE(20), height);
  return bytes;
}

// Use the same decoder as the demo, on local PNG bytes in an empty tab.
// A pixel is different if any RGB channel differs by more than 12/255.
export async function measure(page: ChromiumPage, images: Buffer[]): Promise<number> {
  async function compare(encoded: string[]) {
    const pixels = await Promise.all(
      encoded.map(async (data) => {
        const img = new Image();
        img.src = "data:image/png;base64," + data;
        await img.decode();
        const c = document.createElement("canvas");
        c.width = img.naturalWidth;
        c.height = img.naturalHeight;
        const ctx = c.getContext("2d")!;
        ctx.drawImage(img, 0, 0);
        const rgba = ctx.getImageData(0, 0, c.width, c.height).data;
        let ink = 0;
        for (let i = 0; i < rgba.length; i += 4) {
          if (rgba[i + 3] !== 255) throw Error("Expected opaque viewport");
          if (
            Math.abs(rgba[i] - rgba[0]) > 12 ||
            Math.abs(rgba[i + 1] - rgba[1]) > 12 ||
            Math.abs(rgba[i + 2] - rgba[2]) > 12
          )
            ink++;
        }
        if (ink < c.width * c.height * 0.001) throw Error("Empty viewport");
        return rgba;
      }),
    );
    const [a, b] = pixels;
    let changed = 0;
    if (b) {
      if (a.length !== b.length) throw Error("Different viewport sizes");
      for (let i = 0; i < a.length; i += 4) {
        if (
          Math.abs(a[i] - b[i]) > 12 ||
          Math.abs(a[i + 1] - b[i + 1]) > 12 ||
          Math.abs(a[i + 2] - b[i + 2]) > 12
        )
          changed++;
      }
    }
    return changed;
  }
  const reply = await page.call("Runtime.evaluate", {
    expression:
      "(" +
      compare.toString() +
      ")(" +
      JSON.stringify(images.map((x) => x.toString("base64"))) +
      ")",
    awaitPromise: true,
    returnByValue: true,
  });
  if (reply.exceptionDetails)
    throw Error(
      "Invalid or blank comparison capture: " +
        JSON.stringify(reply.exceptionDetails).slice(0, 350),
    );
  return count((reply.result as { value: unknown }).value);
}

export function match(
  spec: ShowcaseProject,
  width: number,
  height: number,
  a: Record<string, unknown>,
  b: Record<string, unknown>,
) {
  for (const input of [a, b]) {
    for (const [field, expected] of Object.entries({
      key: spec.key,
      commit: spec.commit,
      route: spec.route,
      width,
      height,
      ...context,
    })) {
      assert.equal(input[field], expected, spec.key + " " + field);
    }
  }
  assert.equal(a.status, "captured", "Missing original");
  assert(count(a.nodes) >= 10 && count(a.visible) >= 3, "Empty browser capture");
  assert.equal(digest(a.buildSha256), digest(b.buildSha256), "Different builds");
  assert.equal(
    digest(a.initialHtmlSha256),
    digest(b.initialHtmlSha256),
    "Different initial documents",
  );
  if (spec.chartCount) {
    assert.equal(b.status, "rendered", "Charts require a rendered comparison");
    assert.equal(b.mode, "execute", "Charts require execution");
  }
  if (b.status === "rendered") {
    assert(b.source === "project-map" || b.source === "served-document");
    assert(b.mode === "execute" || b.mode === "static");
    assert(count(b.visible) >= 2, "Empty reconstruction");
  } else
    assert(
      b.status === "unrenderable" && typeof b.reason === "string" && b.reason.length > 0,
      "Unknown reconstruction status",
    );
}
function identity(p: ShowcaseProject) {
  const { name, project, commit, stack, route } = p;
  return { name, project, commit, stack, route, ...context };
}

export function checkPack(spec: ShowcaseProject, dir: string): Comparison {
  const { frames, trackedChanges, trackedDiffSha256, ...meta } = read(
    path.join(dir, "comparison.json"),
  ) as Comparison;
  if (count(trackedChanges)) digest(trackedDiffSha256);
  else assert.equal(trackedDiffSha256, null);
  assert.deepEqual(meta, identity(spec), spec.key + " stale project");
  assert.equal(hash(fs.readFileSync(path.join(dir, "LICENSE"))), spec.licenseSha256);
  assert.deepEqual(
    frames.map((f) => [f.width, f.height]),
    sizes,
  );
  for (const f of frames) {
    assert.deepEqual(
      Object.keys(f).sort(),
      [
        "width",
        "height",
        "original",
        "originalSha256",
        "visible",
        "nodes",
        "buildSha256",
        "initialHtmlSha256",
        "reconstruction",
        ...("reason" in f ? ["reason"] : []),
      ].sort(),
    );
    digest(f.buildSha256);
    digest(f.initialHtmlSha256);
    assert.equal(f.buildSha256, frames[0].buildSha256);
    assert.equal(f.original, "original-" + f.width + ".png");
    image(path.join(dir, f.original), f.originalSha256, f.width, f.height);
    assert(count(f.visible) >= 3 && count(f.nodes) >= 10 && f.nodes >= f.visible);
    if (f.reason) assert.match(f.reason, /^[a-z0-9-]+$/);
    const r = f.reconstruction;
    if (spec.chartCount) assert.equal(r?.mode, "execute", "Charts require execution");
    if (!r) {
      assert(f.reason && /^[a-z0-9-]+$/.test(f.reason));
      continue;
    }
    assert.deepEqual(
      Object.keys(r).sort(),
      [
        "source",
        "image",
        "imageSha256",
        "modelSha256",
        "rendererSha256",
        "duiVersion",
        "mode",
        "changedPixels",
        "unknownLayoutReads",
        "unresolved",
        "placeholders",
        "sourceComponents",
        "sourceScreens",
        "sourceSlots",
      ].sort(),
    );
    assert.equal(r.image, "dui-" + f.width + ".png");
    image(path.join(dir, r.image), r.imageSha256, f.width, f.height);
    digest(r.modelSha256);
    digest(r.rendererSha256);
    assert(r.source === "project-map" || r.source === "served-document");
    assert.match(r.duiVersion, /^[a-zA-Z0-9.+-]+$/);
    assert(r.mode === "execute" || r.mode === "static");
    assert(count(r.changedPixels) <= f.width * f.height);
    for (const v of [
      r.unknownLayoutReads,
      r.unresolved,
      r.placeholders,
      r.sourceComponents,
      r.sourceScreens,
      r.sourceSlots,
    ])
      count(v);
  }
  return { ...meta, trackedChanges, trackedDiffSha256, frames };
}

async function pack(
  page: ChromiumPage,
  spec: ShowcaseProject,
  root: string,
  checkouts: string,
  out: string,
  accepted: string[],
) {
  const { trackedChanges, trackedDiffSha256, buildDigest } = verifyProject(
    spec,
    path.join(checkouts, spec.key),
  );
  assert(
    !trackedChanges || (trackedDiffSha256 && accepted.includes(trackedDiffSha256)),
    "Unreviewed source changes: " + spec.key,
  );
  const frames: ComparisonFrame[] = [];
  const files = new Map<string, Buffer>();
  const license = fs.readFileSync(path.join(checkouts, spec.key, spec.licenseFile));
  assert.equal(hash(license), spec.licenseSha256);
  files.set("LICENSE", license);
  for (const [width, height] of sizes) {
    const input = (side: string) => path.join(root, side, spec.key, String(width));
    const ref = input("reference"),
      rec = input("reconstructed");
    const a = read(path.join(ref, "result.json")),
      b = read(path.join(rec, "result.json"));
    match(spec, width, height, a, b);
    assert.equal(a.buildSha256, buildDigest, "Build changed after capture");
    const original = "original-" + width + ".png";
    const png = image(path.join(ref, "original.png"), a.imageSha256, width, height);
    files.set(original, png);
    const frame: ComparisonFrame = {
      width,
      height,
      original,
      originalSha256: a.imageSha256,
      visible: a.visible,
      nodes: a.nodes,
      buildSha256: a.buildSha256,
      initialHtmlSha256: a.initialHtmlSha256,
      reconstruction: null,
    };
    if (b.reason) {
      assert.match(b.reason, /^[a-z0-9-]+$/);
      frame.reason = b.reason;
    }
    if (b.status === "rendered") {
      assert(b.source === "project-map" || b.source === "served-document");
      const filename = "dui-" + width + ".png";
      const result = image(path.join(rec, "dui.png"), b.imageSha256, width, height);
      const changedPixels = await measure(page, [png, result]);
      const {
        imageSha256,
        modelSha256,
        rendererSha256,
        duiVersion,
        mode,
        unknownLayoutReads,
        unresolved,
        placeholders,
        sourceComponents,
        sourceScreens,
        sourceSlots,
      } = b;
      frame.reconstruction = {
        source: b.source,
        image: filename,
        imageSha256,
        modelSha256,
        rendererSha256,
        duiVersion,
        mode,
        changedPixels,
        unknownLayoutReads,
        unresolved,
        placeholders,
        sourceComponents,
        sourceScreens,
        sourceSlots,
      };
      files.set(filename, result);
    } else await measure(page, [png]);
    frames.push(frame);
  }
  files.set(
    "comparison.json",
    Buffer.from(
      JSON.stringify({ ...identity(spec), trackedChanges, trackedDiffSha256, frames }, null, 2) +
        "\n",
    ),
  );
  const dir = path.join(out, spec.key);
  fs.mkdirSync(dir, { recursive: true });
  for (const [filename, data] of files) fs.writeFileSync(path.join(dir, filename), data);
  checkPack(spec, dir);
  for (const f of frames)
    if (!f.reconstruction) fs.rmSync(path.join(dir, "dui-" + f.width + ".png"), { force: true });
  console.log(
    spec.key,
    frames.map((f) => f.reconstruction?.changedPixels ?? f.reason),
  );
}

// Only these files enter a published archive. No recursive copies of build output.
export function installComparisons(
  archiveDir: string,
  runs: Record<string, unknown>[],
  filter: Set<string> | null,
  root = path.resolve("fixtures/showcase"),
  catalog: ShowcaseProject[] = projects,
) {
  for (const spec of catalog) {
    if (filter && !filter.has(spec.key)) continue;
    const dir = path.join(root, spec.key);
    const comparison = checkPack(spec, dir);
    const destination = path.join(archiveDir, spec.key);
    fs.mkdirSync(destination, { recursive: true });
    for (const file of [
      "LICENSE",
      "comparison.json",
      ...comparison.frames.flatMap((f) =>
        f.reconstruction ? [f.original, f.reconstruction.image] : [f.original],
      ),
    ]) {
      fs.copyFileSync(path.join(dir, file), path.join(destination, file));
    }
    const run = runs.find((r) => r.key === spec.key);
    if (run) run.comparison = comparison;
    else {
      assert(!spec.archive, "Missing multi-route archive for " + spec.key);
      runs.push({
        key: spec.key,
        projectId: "oss-" + spec.key,
        project: spec.name,
        branch: spec.stack,
        version: spec.commit.slice(0, 8),
        diffWith: [],
        liveAvailable: false,
        comparisonOnly: true,
        comparison,
      });
    }
  }
}

if (import.meta.main) {
  const { values } = parseArgs({
    options: {
      projects: { type: "string" },
      input: { type: "string" },
      out: { type: "string" },
      only: { type: "string" },
      "accept-tracked-diff": { type: "string", multiple: true },
    },
  });
  const { projects: checkouts, input, out } = values;
  assert(checkouts && input && out, "Pass --projects <checkouts> --input <captures> --out <packs>");
  const keys = values.only?.split(",") ?? projects.map((p) => p.key);
  await withChromiumPage(async (page) => {
    for (const key of keys) {
      const spec = projects.find((p) => p.key === key);
      assert(spec, "Unknown project: " + key);
      await pack(page, spec, input, checkouts, out, values["accept-tracked-diff"] ?? []);
    }
  });
}
