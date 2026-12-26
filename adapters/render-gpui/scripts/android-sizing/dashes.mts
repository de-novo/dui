// Android's omission removes the pattern (or sets its gap to zero).
// Removing a single model declaration leaves the other parameter in force.
// Capture the renderer's regular parameter in a separate real drawable.
import assert from "node:assert/strict";
import { join } from "node:path";
import { different } from "../flutter-focus/measure.mts";
import { effect, restored, samePicture, units } from "../metric-lengths/proof.mts";
import { draw, image, report } from "../android-lengths/draw.mts";
import { context, model, type Inputs, type Doc } from "../android-lengths/model.mts";
import { versions, negatives, failingFace } from "../android-lengths/variants.mts";
import { patterns, strokes, phases } from "./controls.mts";

export async function dashes(inputs: Inputs, dir: string, w: number, h: number, z: number) {
  const key = w + "x" + h + "/" + z,
    sdk = join(dir, "sdk", key),
    out = join(dir, "dui", key),
    dest = join(dir, "variants", key);
  const docs = new Map<string, Doc>();
  const checks = [];
  for (const kind of strokes) {
    const { property, attribute, values } = patterns[kind];
    const group = { property, attribute, layout: "dashed_stroke", alternate: values[1] + "dp" };
    const source = (phase: string) => kind + "_" + phase;
    for (const phase of phases) {
      const name = source(phase);
      samePicture(image(sdk, name), image(out, name));
      samePicture(image(sdk, name), image(out, name + "_context"));
    }
    samePicture(image(sdk, source("omitted")), image(sdk, source("zero")));
    for (const p of ["one", "two", "omitted", "regular"]) {
      for (const q of ["one", "two", "omitted", "regular"])
        if (p < q) effect(image(sdk, source(p)), image(sdk, source(q)));
    }
    for (const phase of ["one", "two"]) {
      const name = source(phase),
        doc = context(model(inputs, name, w, h)),
        reference = report(out, name + "_context");
      const choices = versions(doc, group, reference);
      assert.deepEqual(
        choices.map((c) => c.unit),
        units,
      );
      for (const { copy, off, unit, basis, value } of choices) {
        const id = name + "_" + unit;
        docs.set(id, copy);
        docs.set(id + "_removed", off);
        checks.push({
          property,
          phase,
          id,
          name,
          unit,
          basis,
          value,
          regular: source("regular"),
          omitted: source("omitted"),
        });
      }
      if (phase === "one")
        for (const id of ["root", "layout.0"])
          for (const [tag, family] of negatives)
            docs.set(kind + id + tag, failingFace(doc, id, family));
    }
  }
  await draw(dest, w, h, z, docs);
  for (const kind of strokes)
    for (const id of ["root", "layout.0"])
      for (const [tag, , reason] of negatives) {
        const name = kind + id + tag,
          result = report(dest, name);
        assert.deepEqual(result.fontUnits[id], { unavailable: reason });
        const doc = docs.get(name);
        assert.ok(doc);
        const { property, attribute } = patterns[kind];
        assert.throws(
          () =>
            versions(doc, { property, attribute, layout: "dashed_stroke", alternate: "" }, result),
          /unverified face or glyphs/,
        );
      }
  return checks.map(({ id, name, regular, omitted, ...data }) => {
    const deleted = id + "_removed";
    const actual = image(dest, id),
      off = image(dest, deleted);
    restored(report(out, name + "_context"), report(dest, id));
    restored(report(out, regular + "_context"), report(dest, deleted));
    const direct = different(actual, image(sdk, name)).count;
    const fallback = different(off, image(sdk, regular)).count;
    const omission = different(off, image(sdk, omitted)).count;
    const changed = effect(actual, off);
    return { key, ...data, direct, fallback, omission, changed };
  });
}
