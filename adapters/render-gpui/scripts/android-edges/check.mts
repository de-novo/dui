// Compare every source, context, and single-declaration deletion with
// the saved pre-change results. Keep the original metric gate in charge
// of eligibility, including its measured-font and negative controls.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { read } from "../metric-lengths/flutter.mts";

const [toolPath, archive, draw] = process.argv.slice(2).map((p) => resolve(p));
const load = (name: string) => import(pathToFileURL(join(toolPath, name)).href);
const { convert } = await load("model.mts");
const { findings } = await load("ledger.mts");
type Row = {
  w: number;
  h: number;
  z: number;
  layout: string;
  property: string;
  direct: number[];
  measured: number[];
  deleted: number;
  changed: number[];
  error?: string;
};
const before: Row[] = read(join(archive, "direct.json"));
const after: Row[] = read(join(draw, "direct.json"));
const counts = (row: Row) => [...row.direct, ...row.measured, row.deleted];
const key = ({ w, h, z, layout, property }: Row) => [w, h, z, layout, property].join("/");
const recorded = new Map(before.map((row) => [key(row), row]));
assert.equal(recorded.size, 36);
for (const row of after) {
  const id = key(row);
  const old = recorded.get(id);
  assert.ok(old && recorded.delete(id), id);
  assert.deepEqual(row.changed, old.changed, id);
  assert.equal(row.direct.length, 3, id);
  assert.equal(row.measured.length, old.measured.length, id);
  const prior = counts(old);
  assert.ok(
    counts(row).every((n, i) => Number.isSafeInteger(n) && n >= 0 && n <= prior[i]),
    id,
  );
  if (row.layout === "scrollbar_left") assert.equal(row.error, old.error, id);
  else assert.equal(row.error, undefined, id);
  if (["dashed_stroke", "scrollbar_left", "fading_edge"].includes(row.layout)) {
    assert.deepEqual(row.direct, [0, 0, 0], id);
    assert.deepEqual(row.measured, [0, 0, 0], id);
    if (row.layout !== "dashed_stroke") assert.equal(row.deleted, 0, id);
  }
}
assert.equal(recorded.size, 0);
const scores = read(join(draw, "scores.json"));
const original = read(join(archive, "scores.json"));
assert.deepEqual(
  scores.filter((row: Row) => row.property.startsWith("initialScrollOffset")),
  original,
);
const cells = findings(after, scores, await convert(join(archive, "source/res")));
for (const [name, value] of Object.entries(read(join(archive, "findings.json"))))
  assert.equal(cells[name], value, name);
fs.writeFileSync(join(draw, "findings.json"), JSON.stringify(cells, null, 2) + "\n");
console.log(
  after.length,
  "groups with no increase in differing pixels",
  Object.keys(cells).length,
  "verified cells",
);
