import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
import { model, removal } from "./model.mts";
import { recorded, baseline, redraw, type Row } from "./records.mts";
const [, , dir, tool] = process.argv;
const rows: Row[] = JSON.parse(readFileSync(join(dir, "facts.json"), "utf8"));
assert.deepEqual(rows, recorded());
const jobs: string[] = [];
for (const row of rows) {
  const { id, width, height, scale } = row;
  function add(name: string, doc: object) {
    const base = join(dir, name);
    writeFileSync(base + ".json", JSON.stringify(doc));
    jobs.push([base + ".json", base + ".png", width, height, scale].join("\t"));
  }
  add(id, model(row));
  if (redraw(row)) {
    const off = rows.find((r) => r.id === baseline(row));
    assert.ok(off);
    add(id + "-removed", removal(row, off));
  }
}
const list = join(dir, "jobs.tsv");
writeFileSync(list, jobs.join("\n") + "\n");
execFileSync(tool, [list], { env: { ...process.env, DUI_DRAW_BOXES: "1" }, stdio: "inherit" });
