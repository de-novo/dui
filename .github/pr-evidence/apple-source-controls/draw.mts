import assert from "node:assert/strict";
import { writeFileSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
import { checkRows, model, properties, type Row } from "./source.mts";
import { withoutCell } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";

const [, , dir, tool] = process.argv;
const rows: Row[] = JSON.parse(readFileSync(join(dir, "facts.json"), "utf8"));
checkRows(rows);
const pinned = readFileSync(new URL("facts.jsonl", import.meta.url), "utf8")
  .trimEnd()
  .split("\n")
  .map((line) => JSON.parse(line));
assert.deepEqual(rows, pinned, "SDK call inputs or measured frames changed");
const jobs = [];
for (const row of rows) {
  const { id, series, width, height, scale, variant } = row;
  for (const remove of variant === "bound" ? [false, true] : [false]) {
    const doc = model(row, remove);
    if (remove) {
      const cell =
        "style." + properties[series] + "=" + (series === "copies" ? "inherit" : "currentcolor");
      const root = model(row).components[0].root;
      assert.notDeepEqual(doc.components[0].root, root);
      assert.deepEqual(doc.components[0].root, withoutCell(root, cell));
      const off = rows.find((r) => r.id === id.replace(/bound$/, "off"));
      assert.ok(off);
      assert.deepEqual(doc.components[0].root, model(off).components[0].root);
    }
    const base = join(dir, remove ? id.replace(/bound$/, "removed") : id);
    writeFileSync(base + ".json", JSON.stringify(doc));
    jobs.push([base + ".json", base + ".png", width, height, scale].join("\t"));
  }
}
assert.equal(jobs.length, 96);
const list = join(dir, "jobs.tsv");
writeFileSync(list, jobs.join("\n") + "\n");
execFileSync(tool, [list], { env: { ...process.env, DUI_DRAW_BOXES: "1" }, stdio: "inherit" });
