import fs from "node:fs";
import assert from "node:assert/strict";
import { join } from "node:path";
import {
  difference,
  exactMarks,
} from "../../../adapters/render-gpui/scripts/picture-diff.mjs";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
const out = process.argv[2];
const json = (file) => JSON.parse(fs.readFileSync(join(out, file)));
const ids = fs
  .readFileSync("crates/dui-expand/tests/cascade/typography.tsv", "utf8")
  .trimEnd()
  .split("\n")
  .slice(1)
  .map((line) => line.split("\t")[0]);
const result = [
  ["width", "family", "key", "category", "ordinary", "raw_gt2", "reason"],
];
const effects = [["width", "id", "renderer", "removed", "wrong"]];
const faults = [];
function pair(a, b) {
  assert.equal(a.width, b.width);
  assert.equal(a.height, b.height);
  return [
    difference(a, b, 24).pixels,
    exactMarks(a, b, 2).reduce((x, y) => x + y, 0),
  ];
}
function save(name, rows) {
  fs.writeFileSync(
    join(out, name + ".tsv"),
    rows.map((r) => r.join("\t")).join("\n") + "\n",
  );
}
for (const w of [390, 1440]) {
  const png = (folder, name) => {
    const p = readPng(join(out, folder, name + ".png"));
    assert.equal(p.width, w);
    assert.equal(p.height, w === 390 ? 844 : 920);
    return p;
  };
  const classify = (row) =>
    row.pixels < 0 || row.undrawn
      ? "undrawn"
      : row.pixels > 8
        ? "different"
        : row.reported.length
          ? "diagnostic"
          : "clean";
  const files = json("caps/variants-" + w + "/manifest.json");
  const names = new Map(Object.entries(files.cases).map(([k, v]) => [v, k]));
  for (const [id, f] of Object.entries(files.fallbacks))
    for (const mode of ["dark", "light"]) names.set(f[mode], id + "/" + mode);
  for (const [group, folder, list] of [
    ["controls", "caps/" + w + "/controls", "caps/checks-" + w],
    ["mixed", "mixed-" + w, "mixed-" + w],
    ["pictures", "pictures-" + w, "pictures-" + w],
    ["lines", "lines-" + w, "lines-" + w],
  ]) {
    const rows = json(list + ".json");
    const counts = {};
    if (group === "controls") assert.equal(rows.length, 161);
    if (group === "mixed") assert.equal(rows.length, 48);
    if (group === "lines") assert.equal(rows.length, 3 * ids.length);
    for (const row of rows) {
      const key =
        group === "controls" ? (names.get(row.name) ?? row.name) : row.name;
      const category = classify(row);
      counts[category] = (counts[category] ?? 0) + 1;
      const chrome = png(folder + "/chrome", row.name),
        dui = png(folder + "/dui", row.name);
      const metrics = pair(chrome, dui);
      assert.equal(metrics[0], row.pixels);
      result.push([
        w,
        group,
        key,
        category,
        ...metrics,
        row.reported.join("; "),
      ]);
      if (group === "lines") {
        const source = png("source-" + w, row.name.replace(/\.json$/, ""));
        for (const [target, p] of [
          ["css-to-model", chrome],
          ["css-to-dui", dui],
        ]) {
          const d = pair(source, p);
          result.push([
            w,
            target,
            key,
            d[0] > 8 ? "different" : category,
            ...d,
            row.reported.join("; "),
          ]);
        }
      }
    }
    console.log(w, group, counts);
  }
  for (const id of ids) {
    for (const side of ["source", "chrome", "dui"]) {
      const [base, after, wrong] = ["before", "after", "wrong"].map((phase) =>
        side === "source"
          ? png("source-" + w, id + "-" + phase)
          : png("lines-" + w + "/" + side, id + "-" + phase + ".json"),
      );
      const removal = pair(base, after)[0],
        counter = pair(wrong, after)[0];
      effects.push([w, id, side, removal, counter]);
      const inactive = ["manual-limit", "forced"].includes(id);
      if (
        inactive ? removal !== 0 || counter !== 0 : removal <= 8 || counter <= 8
      )
        faults.push([w, id, side, removal, counter]);
    }
  }
}
save("comparisons", result);
save("effects", effects);
assert.deepEqual(faults, []);
