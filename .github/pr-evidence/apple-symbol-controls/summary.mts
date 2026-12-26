// Require every size, density and example in a family, including the
// independent off picture. A single favorable frame never earns a finding.
import assert from "node:assert/strict";
import { join } from "node:path";
import fs from "node:fs";
import { screens } from "../apple-symbol-modes/records.mts";
const dir = process.argv[2];
const table = [];
const records = [];
const reasons = new Map<string, string[]>();
const ids = new Set<string>();
const photos = new Map();
for (const [w, h] of screens)
  for (const scale of [1, 2]) {
    const folder = join(dir, w + "x" + h + "-" + scale);
    const facts = JSON.parse(fs.readFileSync(join(folder, "facts.json"), "utf8"));
    const [columns, ...body] = fs
      .readFileSync(join(folder, "scores.tsv"), "utf8")
      .trimEnd()
      .split("\n");
    if (!table.length) table.push(columns);
    assert.equal(columns, table[0]);
    assert.equal(body.length, 72);
    assert.equal(facts.length, body.length);
    for (const [i, line] of body.entries()) {
      const r = facts[i];
      const row = Object.fromEntries(columns.split("\t").map((k, n) => [k, line.split("\t")[n]]));
      assert.deepEqual([r.width, r.height, r.scale, r.id], [w, h, scale, row.id]);
      assert.ok(!ids.has(row.id) && [0, 1].includes(r.index));
      ids.add(row.id);
      if (r.variant !== "off") {
        assert.equal(row.removed, photos.get(row.id.replace(/[^-]+$/, "off")));
      }
      photos.set(row.id, row.gpui);
      const key = [r.series, r.variant, row.cell].join("\t");
      const items = reasons.get(key) ?? [];
      items.push(row.result);
      reasons.set(key, items);
      table.push(line);
      records.push(JSON.stringify(r));
    }
  }
assert.equal(ids.size, 288);
assert.equal(reasons.size, 36);
const summary = ["series\tvariant\tcell\tpassed\tresults"];
for (const [key, values] of reasons) {
  assert.equal(values.length, 8);
  const pass = values.filter((v) => v === "shown" || v === "baseline").length;
  const counts = Object.entries(Object.groupBy(values, (v) => v))
    .map(([k, list]) => list.length + " " + k)
    .join(", ");
  summary.push([key, pass, counts].join("\t"));
}
for (const [name, lines] of [
  ["facts.jsonl", records],
  ["scores.tsv", table],
  ["results.tsv", summary],
])
  fs.writeFileSync(join(dir, name), lines.join("\n") + "\n");
