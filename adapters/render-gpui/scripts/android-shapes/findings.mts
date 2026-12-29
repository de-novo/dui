// Produce local, reviewable evidence only. Never touch the central proof ledger.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { isProof } from "../platform-proofs.mjs";
import { audit } from "./audit.mts";
import { units } from "../metric-lengths/proof.mts";
import { originals, widths, id, groups } from "./controls.mts";

type Trial = {
  key: string;
  property: string;
  name: string;
  form: string;
  strokeCase: boolean;
  issues: unknown[];
  direct: number;
  removed: number;
  sourceError: number;
  alternateError: number;
  omissionError: number;
  effect: number;
  sdkEffect: number;
  wrong: number;
  baseChange: number;
  vsOmitted: number;
};
export function resetReasons(t: Trial) {
  const reasons = [];
  if (t.issues.length) reasons.push("diagnostic");
  if ([t.direct, t.removed, t.sourceError, t.alternateError, t.omissionError].some((n) => n !== 0))
    reasons.push("control pixels differ");
  if (!(t.wrong > 8 && t.baseChange > 8 && t.effect > 8 && t.effect === t.sdkEffect))
    reasons.push("missing or inconsistent visible change");
  if (t.strokeCase) reasons.push("explicit SDK pattern only");
  return reasons;
}
export function findings(dir: string) {
  audit(dir);
  const proposals: Record<string, string> = {};
  const rows = fs.readFileSync(join(dir, "candidates.tsv"), "utf8").trim().split("\n").slice(1);
  for (const row of rows) {
    const [group, cell, count, ok] = row.split("\t");
    if (ok !== "yes" || count !== "8") continue;
    if (group !== "clip" && group !== "gap" && group !== "dash") continue;
    const [property, amount] = groups[group];
    const form = cell.split("=")[1];
    if (group !== "clip" && !units.some((u) => form === "length:" + u)) continue;
    if (form === "auto") continue;
    assert.equal(cell, "style." + property + "=" + form);
    proposals[cell] =
      form === "length:dp"
        ? "shown in shape.clip_one (light)"
        : "same picture as the proven shape." + group + "_one (light) with " + amount + " dp";
  }
  const resets: Trial[] = JSON.parse(fs.readFileSync(join(dir, "resets.json"), "utf8"));
  const expected: string[] = [];
  for (const key of ["390x844/1", "390x844/2", "1440x920/1", "1440x920/2"])
    for (const c of originals)
      for (const width of c.kind === "gap" || c.kind === "dash" ? widths : [2])
        for (const form of c.kind === "clip" ? ["token", "inherit"] : ["auto"])
          expected.push(
            [key, id(c, width) + "_" + c.phase + "_" + form, c.property, form].join("/"),
          );
  assert.deepEqual(
    resets.map((t) => [t.key, t.name, t.property, t.form].join("/")).sort(),
    expected.sort(),
  );
  const resetRows = ["window\tname\tcell\tstatus"];
  for (const t of resets) {
    const failures = resetReasons(t);
    resetRows.push(
      [t.key, t.name, "style." + t.property + "=" + t.form, failures.join(" / ") || "exact"].join(
        "\t",
      ),
    );
  }
  for (const form of ["auto", "inherit", "token"]) {
    const trials = resets.filter((t) => t.property === "overflowClipRadius" && t.form === form);
    assert.equal(trials.length, 8);
    if (trials.some((t) => resetReasons(t).length)) continue;
    proposals["style.overflowClipRadius=" + form] =
      form === "auto"
        ? "shown in shape.round_2_one_auto (light)"
        : "same picture as the proven shape.clip_2_one (light) with 16 dp";
  }
  for (const finding of Object.values(proposals)) assert.ok(isProof(finding), finding);
  fs.writeFileSync(join(dir, "reset-controls.tsv"), resetRows.join("\n") + "\n");
  fs.writeFileSync(join(dir, "findings.json"), JSON.stringify(proposals, null, 2) + "\n");
  const table = ["host\tcell\ttrials\treference"];
  for (const cell of Object.keys(proposals).sort())
    table.push(["android-shapes", cell, 8, proposals[cell]].join("\t"));
  fs.writeFileSync(join(dir, "host.tsv"), table.join("\n") + "\n");
  console.log(Object.keys(proposals).length, "local Android shape findings");
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url)
  findings(process.argv[2]);
