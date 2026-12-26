// Check the whole runs of compare-platform-pictures.mjs --host swiftui-corners --proofs.
// node check-swiftui-corners.mjs RUNS HOST
// RUNS holds 1.json, 2.json and their 1x/ and 2x/ outputs. HOST holds SwiftUI's pictures/.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { isDeepStrictEqual } from "node:util";
import { marks } from "./picture-diff.mjs";
import { cellUses, withoutCell } from "./platform-proofs.mjs";
import { readPng } from "./png.mjs";

const [runs, host] = process.argv.slice(2);
const read = (file) => JSON.parse(fs.readFileSync(file, "utf8"));
// The ledger names the portable fixture. The live host can have a newer OS version.
const fixture = read(new URL("../../../rules/controls/measured/swiftui-corners.v1.json", import.meta.url));
const measured = read(path.join(host, "measured.v1.json"));
assert.deepEqual({ ...measured, source: fixture.source }, fixture);
const corners = ["TopLeft", "TopRight", "BottomLeft", "BottomRight"];
const cells = corners.map((corner) => `style.corner${corner}Shape=continuous`);
const total = (counts) => counts.reduce((sum, count) => sum + count, 0);

// The comparator numbers its redraws. Identify each by the entire model, including
// the three declarations that must still be present when the fourth goes away.
function omissions(dir) {
  const folder = path.join(dir, "without");
  const entries = fs.readdirSync(folder).filter((name) => /^\d+\.json$/.test(name)).map((name) => {
    const file = path.join(folder, name);
    return { model: read(file), png: file.replace(/\.json$/, ".png") };
  });
  return (model, cell) => {
    const expected = structuredClone(model);
    for (const component of expected.components) component.root = withoutCell(component.root, cell);
    const entry = entries.find((one) => isDeepStrictEqual(one.model, expected));
    assert.ok(entry, `no redraw without ${cell}`);
    return entry.png;
  };
}

// The host gate allows a one-pixel neighbourhood. Also report strict differences
// at identical coordinates, including alpha (RGB files are opaque).
function compare(a, b) {
  const counts = [0, 0, 0, 0];
  marks(a, b, 24).forEach((set, index) => {
    if (!set) return;
    const right = index % a.width >= a.width / 2;
    const bottom = Math.floor(index / a.width) >= a.height / 2;
    counts[Number(right) + 2 * Number(bottom)] += 1;
  });
  let rgb = 0;
  let alpha = 0;
  for (let pixel = 0; pixel < a.width * a.height; pixel += 1) {
    const i = pixel * a.channels;
    const j = pixel * b.channels;
    if (Math.abs(a.pixels[i] - b.pixels[j]) > 2 ||
        Math.abs(a.pixels[i + 1] - b.pixels[j + 1]) > 2 ||
        Math.abs(a.pixels[i + 2] - b.pixels[j + 2]) > 2) rgb += 1;
    if ((a.channels === 4 ? a.pixels[i + 3] : 255) !== (b.channels === 4 ? b.pixels[j + 3] : 255)) alpha += 1;
  }
  assert.equal(alpha, 0);
  return { marked: total(counts), quadrants: counts, rgb, alpha };
}

for (const scale of [1, 2]) {
  const dir = path.join(runs, `${scale}x`);
  const rows = read(path.join(runs, `${scale}.json`));
  const omitted = omissions(dir);
  const reference = (id) => readPng(path.join(host, "pictures", `${id}-light@${scale}x.png`));
  const drawn = (id) => readPng(path.join(dir, "dui", `${id}-light.png`));
  const expanded = (id) => read(path.join(dir, "expanded", `${id}-light.json`));
  for (const name of ["desktop", "mobile", "uneven", "constrained"]) {
    const id = `${name}-continuous`;
    const circular = `${name}-circular`;
    const uniform = ["desktop", "mobile"].includes(name);
    for (const sample of [id, circular, ...(uniform ? [`${name}-implicit`] : [])]) {
      const row = rows.find((one) => one.id === sample);
      assert.equal(row?.verdict, "equal", `${sample} at ${scale}x: ${row?.pixels} pixels`);
      assert.deepEqual(row.unrenderable, []);
      assert.equal(row.skipped, 0);
      const root = expanded(sample).components[0].root;
      assert.deepEqual(root.children[0].unresolvedStyle ?? [], []);
      const shapes = root.children[0].style.filter(({ property }) => /^corner.*Shape$/.test(property));
      assert.equal(shapes.length, 4);
      if (sample === circular) {
        for (const shape of shapes) assert.deepEqual(shape.value, { kind: "number", value: 1 });
      }
      const used = cellUses(root);
      for (const cell of cells) assert.equal(used.has(cell), sample !== circular, `${sample}: ${cell}`);
    }
    const native = reference(id);
    const dui = drawn(id);
    const round = reference(circular);
    const controls = {
      continuous: compare(dui, native),
      circular: compare(drawn(circular), round),
      nativeCurves: compare(native, round),
      duiCurves: compare(dui, drawn(circular)),
    };
    if (uniform) {
      const implicit = reference(`${name}-implicit`);
      const defaultDui = drawn(`${name}-implicit`);
      assert.ok(native.pixels.equals(implicit.pixels));
      assert.ok(dui.pixels.equals(defaultDui.pixels));
      controls.implicit = compare(defaultDui, implicit);
    }
    const removed = cells.map((cell, at) => {
      const png = omitted(expanded(id), cell);
      const other = readPng(png);
      const changed = compare(other, dui);
      const missed = compare(other, native);
      assert.equal(changed.marked, changed.quadrants[at], `${cell} changed other corners`);
      for (const result of [controls.nativeCurves, controls.duiCurves, changed, missed]) {
        assert.ok(result.quadrants[at] > 8, `${id}: ${cell} has no clear effect`);
      }
      // With this declaration absent, just this corner should match SwiftUI's circle.
      assert.ok(compare(other, round).quadrants[at] <= 8, `${id}: ${cell} did not revert to circular`);
      return { corner: corners[at], changed, missed, file: path.basename(png) };
    });
    console.log(JSON.stringify({ id, scale, controls, removed }));
  }
}
