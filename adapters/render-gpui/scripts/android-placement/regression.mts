// The initial pass recorded the SDK control differences and renderer
// diagnostics before adding the placement rules. Keep failed groups too.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { inventory } from "./audit.mts";

type Raw = {
  key: string;
  id: string;
  change: number[];
  all: ({ error: string } | { diff: number; issues: unknown[] })[];
};
const read = (dir: string, name: string) =>
  JSON.parse(fs.readFileSync(join(dir, name + ".json"), "utf8"));

export function regression(dir: string) {
  const baseline: Raw[] = read(dir, "before");
  const rows = read(dir, "results");
  const groups = inventory(rows);
  const table = ["group\tXML attribute\texact of 12\tindependent\tremaining reasons"];
  for (const { id, input, exact, rejected } of groups)
    table.push(
      [id, input, exact, rejected.length ? "no" : "yes", rejected.join(" / ") || "-"].join("\t"),
    );
  assert.equal(fs.readFileSync(join(dir, "groups.tsv"), "utf8"), table.join("\n") + "\n");
  const current: Raw[] = rows;
  const originals = new Set<string>();
  let before = 0,
    after = 0,
    improved = 0;
  for (const item of baseline) {
    const k = item.key + "/" + item.id;
    assert.ok(!originals.has(k));
    originals.add(k);
    const now = current.find((r) => r.key === item.key && r.id === item.id);
    assert.ok(now, k);
    assert.deepEqual(now.change, item.change, k);
    assert.equal(item.all.length, 3);
    item.all.forEach((old, i) => {
      const next = now.all[i];
      if ("error" in old) {
        assert.deepEqual(next, old, k);
        return;
      }
      assert.ok("diff" in next, k);
      assert.ok(next.diff <= old.diff, k);
      if (!old.issues.length) assert.deepEqual(next.issues, [], k);
      if (!old.diff && !old.issues.length) before++;
      if (!next.diff && !next.issues.length) after++;
      if (next.diff < old.diff) improved++;
    });
  }
  assert.equal(originals.size, 42 * 4);
  assert.equal(before, 220);
  const passed = groups.filter((g) => !g.rejected.length).map((g) => g.id);
  for (const id of [
    "gravity_x_ltr",
    "gravity_x_rtl",
    "stack_ltr",
    "stack_rtl",
    "relative_end_ltr",
    "relative_end_rtl",
    "relative_baseline",
    "baseline_image",
    "baseline_boxes",
    "frame_plain",
    "frame_margins",
    "row_margins",
    "column_margins",
    "relative_alignend",
    "relative_aligntop",
  ])
    assert.ok(passed.includes(id), id);
  console.log(
    JSON.stringify({
      originalWindows: originals.size * 3,
      before,
      after,
      improved,
      independent: passed.length,
      total: groups.reduce((n, g) => n + g.exact, 0),
    }),
  );
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url)
  regression(process.argv[2]);
