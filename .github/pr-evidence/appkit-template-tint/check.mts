import assert from "node:assert/strict";
import { join } from "node:path";
import { readFileSync, writeFileSync } from "node:fs";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { marks } from "../../../adapters/render-gpui/scripts/picture-diff.mjs";
import { sha, tiles, validate, type Sheet } from "./sheets.mts";

const dir = process.argv[2] ?? join(import.meta.dirname, "captures");
const sheets: Sheet[] = process.argv[2]
  ? JSON.parse(readFileSync(join(dir, "facts.json"), "utf8"))
  : readFileSync(join(import.meta.dirname, "facts.jsonl"), "utf8")
      .trimEnd()
      .split("\n")
      .map((line) => JSON.parse(line));
validate(sheets);
const results = [
  "sheet\tstate\trgbaSHA256\tchangedFromInitial\tpeakFromInitial\tcomparedWith\tchanged\tpeak",
];
const comparisons = ["id\tsdkSHA256\tgpuiSHA256\tdifferent\tpeakRGB\tmarks"];
function diff(a: Buffer, b: Buffer) {
  assert.equal(a.length, b.length);
  let changed = 0,
    peak = 0;
  for (let i = 0; i < a.length; i += 4) {
    let d = 0;
    for (let j = i; j < i + 4; j++) d = Math.max(d, Math.abs(a[j] - b[j]));
    if (d) changed++;
    peak = Math.max(peak, d);
  }
  return [changed, peak];
}
const cases = new Map(sheets.map((s) => [s.id, tiles(dir, s)]));
const control: Record<string, string> = {
  "parent-tint": "tint",
  copy: "parent",
  "disabled-reset": "disabled",
  "disabled-tint": "disabled",
  "emphasis-tint": "emphasis",
  "emphasis-reset": "emphasis",
  "disabled-ink": "disabled",
  "selected-ink": "emphasis",
};
function picture(s: Sheet, name: string, kind: string) {
  const path = join(dir, name + "-" + kind + ".png");
  const p = readPng(path);
  assert.deepEqual([p.width, p.height, p.channels], [s.width * s.scale, s.height * s.scale, 4]);
  if (process.argv[2] && kind === "gpui") {
    const report = JSON.parse(readFileSync(path + ".json", "utf8"));
    assert.equal(report.error, undefined);
    for (const k of ["open", "unresolved", "unrenderable", "texts"])
      assert.deepEqual(report[k], []);
    assert.deepEqual(
      report.boxes.map((b: Record<string, number>) => [b.id, b.x, b.y, b.width, b.height]).sort(),
      [
        ["child", (s.width - s.side) / 2, (s.height - s.side) / 2, s.side, s.side],
        ["parent", 0, 0, s.width, s.height],
      ],
    );
  }
  return p;
}
for (const s of sheets) {
  const { id, scheme, calls } = s;
  const template = calls[0].template;
  const at = cases.get(id);
  const opposite = cases.get(id.replace(scheme, scheme === "light" ? "dark" : "light"));
  assert.ok(at && opposite);
  assert.deepEqual(at("opposite"), opposite("initial"));
  assert.notDeepEqual(at("disabled"), at("initial"));
  for (const c of calls) {
    const name = c.case,
      pixels = at(name);
    const other = control[name] ?? "initial";
    const base = diff(pixels, at("initial"));
    const [changed, peak] = diff(pixels, at(other));
    results.push([id, name, sha(pixels), ...base, other, changed, peak].join("\t"));
    if (!template) {
      assert.ok(
        pixels.equals(
          at(
            ["disabled", "disabled-tint", "disabled-reset"].includes(name) ? "disabled" : "initial",
          ),
        ),
      );
    } else if (["secondary", "disabled-ink", "selected-ink"].includes(name)) {
      assert.ok(peak <= 1);
    } else if (
      ["tint", "copy", "disabled", "disabled-tint", "emphasis", "opposite"].includes(name)
    ) {
      assert.ok(changed > 8 && peak > 24, id + " " + name);
    } else assert.equal(changed, 0, id + " " + name);
  }
  if (template) assert.ok(!at("copy").equals(at("tint")));
  const initial = picture(s, id + "-initial", "gpui");
  for (const name of template ? ["initial", "tint", "reset"] : ["initial"]) {
    const key = id + "-" + name;
    const native = picture(s, key, "sdk"),
      gpui = name === "initial" ? initial : picture(s, key, "gpui");
    const [n, peak] = diff(native.pixels, gpui.pixels);
    const visible = marks(native, gpui, 24).reduce((a: number, b: number) => a + b, 0);
    comparisons.push([key, sha(native.pixels), sha(gpui.pixels), n, peak, visible].join("\t"));
    if (template && name !== "tint") assert.ok(visible > 8, key);
    else assert.ok(visible === 0 && peak <= 2, key + " peak " + peak);
    if (template && name === "initial") {
      const ordinary = id.replace("template", "ordinary") + "-initial";
      assert.ok(gpui.pixels.equals(picture(s, ordinary, "gpui").pixels));
      assert.ok(!native.pixels.equals(picture(s, ordinary, "sdk").pixels));
    }
    if (name === "reset") {
      assert.ok(native.pixels.equals(picture(s, id + "-initial", "sdk").pixels));
      assert.ok(gpui.pixels.equals(initial.pixels));
      const removed = picture(s, id + "-removed", "gpui");
      assert.ok(removed.pixels.equals(picture(s, id + "-tint", "gpui").pixels));
      assert.ok(!removed.pixels.equals(gpui.pixels));
    }
  }
}
for (const [file, lines] of [
  ["controls.tsv", results],
  ["pairs.tsv", comparisons],
  ["facts.jsonl", sheets.map((s) => JSON.stringify(s))],
] as const) {
  const text = lines.join("\n") + "\n";
  if (process.argv[2]) writeFileSync(join(dir, file), text);
  else assert.equal(readFileSync(join(import.meta.dirname, file), "utf8"), text, file);
}
console.log(
  "320 SDK controls, 32 pairs, 8 reset removals, 8 identical model trees with distinct SDK output",
);
