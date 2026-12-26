import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { cases, groups, kinds, type Case } from "./controls.mts";
import { units } from "../metric-lengths/proof.mts";
import { ordinary } from "./variants.mts";
type Control = { pixels: number; issues: unknown[]; vsOmitted: number };
type Source = Case & {
  key: string;
  direct: number;
  issues: unknown[];
  sdkEffect: number;
  modelEffect: number;
  alternate: number;
  modelAlternate: number;
  removed?: Control;
  auto?: Control;
};
type Trial = {
  key: string;
  name: string;
  property: string;
  form: string;
  collision?: boolean;
  direct?: number;
  removed?: number;
  effect?: number;
  reasons: string[];
};
const screens = ["390x844/1", "390x844/2", "1440x920/1", "1440x920/2"];
function unique(list: string[], expected: string[]) {
  assert.equal(new Set(list).size, list.length);
  assert.deepEqual(list.sort(), expected.sort());
}
export function sourceReasons(row: Source) {
  const reasons = [];
  if (row.issues.length || row.removed?.issues.length) reasons.push("diagnostic");
  if (row.direct !== 0) reasons.push("SDK pixels differ");
  if (row.phase === "one" || row.phase === "two") {
    assert.ok(row.removed && row.auto);
    if (row.removed.pixels !== 0 || row.removed.vsOmitted !== 0) reasons.push("deletion differs");
    if (!(row.alternate > 0 && row.modelAlternate > 0)) reasons.push("alternate has no effect");
    if (!(row.sdkEffect > 0 && row.modelEffect > 0)) reasons.push("omission has no effect");
  }
  return reasons;
}
export function variantReasons(r: Trial) {
  const failures = [...r.reasons];
  if (r.collision) failures.push("deletion also removes default");
  if (r.direct !== 0) failures.push("rewrite not exact");
  if (r.removed !== 0) failures.push("deletion not exact");
  if (!r.effect) failures.push("effect unproven");
  return failures;
}
export function audit(dir: string) {
  const source: Source[] = JSON.parse(fs.readFileSync(join(dir, "results.json"), "utf8"));
  const trials: Trial[] = JSON.parse(fs.readFileSync(join(dir, "variants.json"), "utf8"));
  unique(
    source.map((r) => r.key + "/" + r.name),
    screens.flatMap((key) => cases.map((c) => key + "/" + c.name)),
  );
  const forms = [...ordinary, ...units].map((u) => "length:" + u).concat("clamp");
  assert.equal(forms.length, 33);
  const output = ["fixture\tcell\ttrials\tcandidate\treasons"];
  for (const kind of kinds) {
    const [property] = groups[kind];
    const rows = source.filter((r) => r.kind === kind);
    const base = rows.flatMap(sourceReasons);
    const named = rows.filter((r) => r.phase === "one" || r.phase === "two");
    const line = (form: string, list: string[], count: number) => {
      const failures = [...new Set([...base, ...list])];
      output.push(
        [
          kind,
          "style." + property + "=" + form,
          count,
          failures.length ? "no" : "yes",
          failures.join(" / ") || "-",
        ].join("\t"),
      );
    };
    const auto = named.flatMap((r) => {
      assert.ok(r.auto);
      const failures = [];
      if (r.auto.issues.length) failures.push("auto diagnostic");
      if (r.auto.pixels !== 0) failures.push("auto differs from SDK omission");
      if (!r.auto.vsOmitted) failures.push("auto has no visible effect");
      return failures;
    });
    line("auto", auto, named.length);
    if (kind === "round") {
      line("length:dp", [], named.length);
      continue;
    }
    for (const form of forms) {
      const selected: Trial[] = trials.filter(
        (r) => r.name.startsWith(kind + "_") && r.form === form,
      );
      unique(
        selected.map((r) => r.key + "/" + r.name),
        named.map((r) => r.key + "/" + r.name),
      );
      for (const r of selected) assert.equal(r.property, property);
      line(form, selected.flatMap(variantReasons), selected.length);
    }
  }
  assert.equal(trials.length, (kinds.length - 1) * forms.length * 2 * screens.length);
  fs.writeFileSync(join(dir, "candidates.tsv"), output.join("\n") + "\n");
  console.log(
    source.length,
    "sources",
    trials.length,
    "rewrites",
    output.filter((l) => l.includes("\tyes\t")).length,
    "candidate rows",
  );
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url)
  audit(process.argv[2]);
