// A reset must replace a visibly different value. In particular, a regular
// dash reference is an explicit pattern. Android omission is checked separately.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { sizes } from "../android-lengths/controls.mts";
import { draw, image, report } from "../android-lengths/draw.mts";
import type { Doc } from "../android-lengths/model.mts";
import { different } from "../flutter-focus/measure.mts";
import { ready, restored } from "../metric-lengths/proof.mts";
import { id, originals, widths } from "./controls.mts";
import { reference, reset, sample } from "./resets.mts";

async function compare(dir: string, w: number, h: number, z: number) {
  const key = w + "x" + h + "/" + z,
    sdk = join(dir, "sdk", key),
    out = join(dir, "dui", key);
  const docs = new Map<string, Doc>();
  const trials = [];
  for (const c of originals) {
    const strokeCase = c.kind === "gap" || c.kind === "dash";
    for (const stroke of strokeCase ? widths : [2]) {
      const group = id(c, stroke);
      const source = group + "_" + c.phase;
      const other = group + "_" + (c.phase === "one" ? "two" : "one");
      const omitted = group + "_omitted";
      const base = reference(c, w, h, z, stroke);
      docs.set(source, base);
      docs.set(omitted, reference(sample(c.kind, "omitted"), w, h, z, stroke));
      for (const form of c.kind === "clip" ? ["token", "inherit"] : ["auto"]) {
        const { copy, off } = reset(base, c, form, { width: w, height: h });
        const name = source + "_" + form;
        docs.set(name, copy);
        docs.set(name + "_off", off);
        const expected = strokeCase ? group + "_regular" : form === "auto" ? omitted : source;
        const deleted = form === "auto" ? source : omitted;
        trials.push({
          key,
          property: c.property,
          group,
          source,
          other,
          omitted,
          expected,
          deleted,
          name,
          form,
          strokeCase,
        });
      }
    }
  }
  await draw(out, w, h, z, docs);
  return trials.map((t) => {
    const { source, other, omitted, expected, deleted, name } = t;
    const ref = (n: string) => image(sdk, n),
      model = (n: string) => image(out, n);
    const base = ref(source),
      target = ref(expected),
      off = ref(deleted),
      wrong = ref(other);
    const actual = model(name),
      removed = model(name + "_off");
    const issues = [];
    for (const n of [name, name + "_off", source, other, omitted]) {
      const r = report(out, n);
      assert.equal(r.error, undefined);
      const open = [...r.open, ...r.unresolved, ...r.unrenderable];
      if (open.length) issues.push({ n, open });
      else ready(r);
    }
    if (!issues.length) {
      for (const [base, variant] of [
        [deleted, name + "_off"],
        [t.strokeCase ? source : expected, name],
      ]) {
        try {
          restored(report(out, base), report(out, variant));
        } catch (error) {
          if (!(error instanceof assert.AssertionError)) throw error;
          issues.push({ n: variant, open: ["geometry or font evidence differs from " + base] });
        }
      }
    }
    return {
      ...t,
      issues,
      sourceError: different(model(source), base).count,
      alternateError: different(model(other), wrong).count,
      omissionError: different(model(omitted), ref(omitted)).count,
      baseChange: different(base, wrong).count,
      direct: different(actual, target).count,
      removed: different(removed, off).count,
      wrong: different(target, wrong).count,
      effect: different(actual, removed).count,
      sdkEffect: different(target, off).count,
      vsOmitted: different(target, ref(omitted)).count,
    };
  });
}
const dir = process.argv[2];
const rows = [];
for (const [w, h] of sizes)
  for (const z of [1, 2]) {
    rows.push(...(await compare(dir, w, h, z)));
    fs.writeFileSync(join(dir, "resets.json"), JSON.stringify(rows, null, 2) + "\n");
    console.log(w, h, z, rows.length);
  }
