// Compare the original and changed SDK amounts, and each actual cell removal.
// Keep the failed controls in the same replay as the passing scenes.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { adapterRoot, drawInDui, option } from "./chrome-models.mjs";
import { optionPath } from "./option-path.mts";
import { proofsPath } from "./platform-proofs.mjs";
import { read, sizes } from "./metric-lengths/flutter.mts";
import { cases, originals } from "./flutter-focus/controls.mts";
import { exact, measure, type Measurement } from "./flutter-focus/measure.mts";
import { redraw } from "./flutter-focus/redraw.mts";
import {
  archive,
  findings,
  publish,
  verified,
  verifyInputs,
  type Score,
} from "./flutter-focus/ledger.mts";

export async function runFocus() {
  const filter = option("--filter");
  const selected = verified.filter(([, name]) => !filter || filter === name);
  assert.ok(
    selected.length && (!process.argv.includes("--filter") || filter),
    "unknown Flutter scene",
  );
  const recording = process.argv.includes("--proofs");
  if (recording) assert.ok(!filter, "cannot record a filtered replay");
  const source = optionPath("--host-data", archive);
  verifyInputs(source);
  const base = optionPath("--out", "target/focus-checks");
  fs.mkdirSync(base, { recursive: true });
  const out = fs.mkdtempSync(join(base, "proof-"));
  const save = (name: string, data: unknown) =>
    fs.writeFileSync(join(out, name + ".json"), JSON.stringify(data, null, 2) + "\n");
  console.log("Flutter focus proof directory", out);
  for (const [w, h] of sizes) {
    const dir = w + "x" + h + "/controls";
    fs.cpSync(join(source, dir), join(out, dir), { recursive: true });
  }
  process.env.DUI_DRAW_FONTS = join(adapterRoot, "fonts");
  process.env.DUI_DRAW_BOXES = "1";
  process.env.DUI_DRAW_FONT_UNITS = "1";
  originals(out);
  await drawInDui(join(out, "jobs.tsv"));
  const direct: Measurement[] = [];
  for (const [w, h] of sizes)
    for (const z of [1, 2]) for (const group of cases) direct.push(measure(out, group, w, h, z));
  save("direct", direct);
  assert.deepEqual(
    direct,
    read(join(archive, "direct.json")),
    "direct or negative control changed",
  );
  const scores: Score[] = [];
  for (const [w, h] of sizes)
    for (const z of [1, 2])
      for (const group of selected) {
        assert.ok(
          direct.some(
            (r) =>
              r.property === group[0] &&
              r.given === group[1] &&
              r.width === w &&
              r.height === h &&
              r.scale === z &&
              exact(r),
          ),
        );
        const rows = await redraw(out, group, w, h, z);
        scores.push(...rows);
        console.log(group[1], w, h, z, rows.length, "rewrites with both amounts and deletions");
      }
  save("scores", scores);
  save("findings", findings(direct, scores, selected));
  if (recording) {
    const file = option("--proofs");
    publish(file && !file.startsWith("--") ? resolve(file) : proofsPath, direct, scores);
  }
}
