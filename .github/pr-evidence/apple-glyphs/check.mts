// Compare glyph placement independently of the paint paths' edge colors.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join } from "node:path";
import { inflateRawSync } from "node:zlib";
import { inputs, rows, variants, modes } from "./scenes.mts";
import { readPng, writePng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { read, sizes } from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import { ready } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { withoutCell } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";

const [before, after, out] = process.argv.slice(2);
const archive = join(out, "captures");
fs.mkdirSync(archive, { recursive: true });
const hash = (rgba: Buffer) => createHash("sha256").update(rgba).digest("hex");
const scores = [
  "view\tadvance\tmode\trow\ttextKitWidth\toldWidth\twidth\ttextKitX\ttextKitInk\toldInk\tink\toldMaskDiff\tmaskDiff\toldVsSDK\tvsSDK\tvsOrdinary",
];
const files = ["view\tkey\tsha256"];
type Row = {
  id: string;
  text: string;
  family: string;
  glyphs: number[];
  x: number[];
  width: number;
};
type Run = { node: string; x: number; width: number; text: string };
type View = { w: number; h: number; s: number; tag: string; dir: string };
const picture = (dir: string, key: string) => readPng(join(dir, key + ".png")).pixels;
const report = (dir: string, key: string) => read(join(dir, key + ".png.json"));

function record(v: View, key: string, data: Buffer) {
  assert.equal(data.length, v.w * v.h * v.s * v.s * 4);
  files.push([v.tag, key, hash(data)].join("\t"));
  if (!key.startsWith("omitted-") && !key.startsWith("other-")) {
    writePng(join(archive, v.tag + "-" + key + ".png"), v.w * v.s, v.h * v.s, data);
  }
}
function draw(v: View, tool: string, dir: string) {
  fs.mkdirSync(dir, { recursive: true });
  const models = inputs(v.w, v.h);
  const jobs = [];
  for (const [key, input] of models) {
    const root = input.components[0].root;
    const mode = key.split("-")[1];
    assert.deepEqual(
      withoutCell(root, "style.fixedGlyphAdvance=length:dp"),
      models.get("omitted-" + mode)!.components[0].root,
    );
    const path = join(dir, key);
    fs.writeFileSync(path + ".model", JSON.stringify(input));
    jobs.push([path + ".model", path + ".png", v.w, v.h, v.s, 1].join("\t"));
  }
  const list = join(dir, "draw.tsv");
  fs.writeFileSync(list, jobs.join("\n") + "\n");
  execFileSync(tool, [list], {
    stdio: "inherit",
    env: {
      ...process.env,
      DUI_DRAW_FONTS: "adapters/render-gpui/fonts",
      DUI_DRAW_BOXES: "1",
      DUI_DRAW_FONT_UNITS: "1",
    },
  });
  for (const key of models.keys()) ready(report(dir, key));
}
function sdk(v: View) {
  const answers = new Map<string, Buffer>();
  for (let pass = 0; pass < 2; pass++) {
    execFileSync(join(out, "glyphs"), [v.dir, String(v.w), String(v.h), String(v.s)], {
      stdio: "inherit",
    });
    for (const key of Object.keys(variants))
      for (const suffix of ["", "-clip"]) {
        const name = key + suffix;
        const bytes = inflateRawSync(fs.readFileSync(join(v.dir, name + ".deflate")));
        if (pass) assert.ok(bytes.equals(answers.get(name)!));
        else {
          answers.set(name, bytes);
          record(v, name + "-sdk", bytes);
        }
      }
  }
  return answers;
}
// Per-row bounds in device pixels, relative to the label. Group placement
// must preserve the exact set of inked pixels after the rectangular cut.
function compare(
  v: View,
  row: number,
  clip: boolean,
  host: Buffer,
  plain: Buffer,
  old: Buffer,
  current: Buffer,
) {
  const stride = v.w * v.s;
  const first = (40 + row * 80) * v.s * stride;
  const end = first + 80 * v.s * stride;
  const edge = (32 + 105) * v.s;
  let oldMask = 0,
    mask = 0,
    oldSdk = 0,
    nowSdk = 0,
    raw = 0;
  const bands = [new Set<number>(), new Set<number>(), new Set<number>(), new Set<number>()];
  for (let i = first; i < end; i++) {
    const x = i % stride;
    const want = clip && x >= edge ? 0xffffffff : plain.readUInt32LE(i * 4);
    const a = host.readUInt32LE(i * 4),
      b = old.readUInt32LE(i * 4),
      c = current.readUInt32LE(i * 4);
    oldMask += Number((b === 0xffffffff) !== (want === 0xffffffff));
    mask += Number((c === 0xffffffff) !== (want === 0xffffffff));
    oldSdk += Number(a !== b);
    nowSdk += Number(a !== c);
    raw += Number(c !== want);
    if (a !== 0xffffffff) bands[0].add(x - 32 * v.s);
    if (b !== 0xffffffff) bands[1].add(x - 32 * v.s);
    if (c !== 0xffffffff) bands[2].add(x - 32 * v.s);
    if (want !== 0xffffffff) bands[3].add(x - 32 * v.s);
  }
  const spans = bands.map((xs) => {
    assert.ok(xs.size);
    const result = [];
    for (const x of [...xs].sort((a, b) => a - b))
      if (!xs.has(x - 1)) {
        let last = x;
        while (xs.has(last + 1)) last++;
        result.push(x + "-" + last);
      }
    return result.join(",");
  });
  assert.equal(spans.pop(), spans[2], "horizontal ink differs from ordinary text");
  return { spans, oldMask, mask, oldSdk, nowSdk, raw };
}
function extent(runs: Run[], id: string, text: string) {
  const parts = runs.filter((r) => r.node === id + ".0");
  assert.equal(parts.map((r) => r.text).join(""), text);
  assert.equal(parts[0].x, 32);
  const end = parts.at(-1)!;
  return end.x + end.width - 32;
}
function checkOrigins(facts: Row[], a: number) {
  const [plain, column, hidden, mark, rtl, ligature] = facts;
  assert.deepEqual(plain.x, [0, a, 2 * a, 3 * a, 4 * a]);
  assert.deepEqual(column.x, [0, a, 61, 61 + a, 61 + 2 * a, 61 + 3 * a, 238 - a]);
  assert.deepEqual(hidden.x, [0, a, a, 2 * a, 3 * a]);
  assert.deepEqual([mark.x[0], mark.x[2], mark.x[3]], [0, a, 2 * a]);
  assert.ok(mark.glyphs[1] > 0 && mark.x[1] > 0 && mark.x[1] < a);
  assert.deepEqual(rtl.x, [3 * a, 2 * a, a, 0]);
  assert.deepEqual(ligature.x, [0, a, a, 2 * a, 2 * a, 3 * a, 3 * a, 4 * a]);
  assert.equal(ligature.glyphs.filter(Boolean).length, 4);
}

function cropped(v: View, group: Buffer) {
  const pixels = Buffer.from(group);
  const stride = v.w * v.s * 4;
  for (let i = 0; i < pixels.length; i += stride)
    pixels.fill(255, i + (32 + 105) * v.s * 4, i + stride);
  return pixels;
}

function trial(v: View) {
  const orig = join(v.dir, "before"),
    live = join(v.dir, "after");
  const refs = sdk(v);
  draw(v, before, orig);
  draw(v, after, live);
  for (const [key, advance] of Object.entries(variants)) {
    const facts: Row[] = read(join(v.dir, key + ".json")).rows;
    assert.deepEqual(facts, read(join(v.dir, key + "-clip.json")).rows);
    if (advance) checkOrigins(facts, advance);
    const plain = picture(live, key + "-normal");
    assert.ok(cropped(v, picture(live, key + "-group")).equals(picture(live, key + "-clip")));
    assert.ok(cropped(v, refs.get(key)!).equals(refs.get(key + "-clip")!));
    assert.ok(plain.equals(picture(orig, key + "-normal")));
    for (const mode of modes) {
      const name = key + "-" + mode;
      const clip = mode === "clip";
      const host = refs.get(key + (clip ? "-clip" : ""))!;
      const old = picture(orig, name),
        current = picture(live, name);
      record(v, name + "-before", old);
      record(v, name + "-after", current);
      if (!advance) assert.ok(current.equals(old));
      const prev: Run[] = report(orig, name).texts,
        now: Run[] = report(live, name).texts;
      assert.deepEqual(now, report(live, key + "-normal").texts);
      if (advance)
        assert.deepEqual(
          now.filter((r) => r.node === "column.0").map((r) => r.x),
          [32, 93, 270 - advance],
        );
      for (const [i, [id, text, family]] of rows.entries()) {
        const f = facts[i];
        assert.deepEqual([f.id, f.text, f.family], [id, text, family]);
        const oldWidth = extent(prev, id, text),
          width = extent(now, id, text);
        if (advance) assert.equal(width, f.width, id);
        const { spans, oldMask, mask, oldSdk, nowSdk, raw } = compare(
          v,
          i,
          clip,
          host,
          plain,
          old,
          current,
        );
        if (mode === "normal" && i < 3) assert.equal(nowSdk, 0);
        if (advance && mode !== "normal") assert.ok(oldMask > mask, id);
        if (id !== "combining" || v.s === 1) assert.equal(mask, 0);
        if (advance && id !== "combining") assert.equal(spans[0], spans[2], id);
        scores.push(
          [
            v.tag,
            key,
            mode,
            id,
            f.width,
            oldWidth,
            width,
            f.x.join(","),
            ...spans,
            oldMask,
            mask,
            oldSdk,
            nowSdk,
            raw,
          ].join("\t"),
        );
      }
    }
  }
}
for (const [w, h] of sizes)
  for (const s of [1, 2]) {
    const tag = w + "x" + h + "-" + s,
      dir = join(out, tag);
    fs.mkdirSync(dir, { recursive: true });
    trial({ w, h, s, tag, dir });
    console.log(tag, "done");
  }
for (const [name, data] of [
  ["scores", scores],
  ["frames", files],
] as const)
  fs.writeFileSync(join(out, name + ".tsv"), data.join("\n") + "\n");
