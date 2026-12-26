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
import { overDefault } from "./overlay.mts";
import { patterns, strokes } from "./controls.mts";

function rejectUnavailable(dest: string, docs: Map<string, Doc>) {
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
}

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
    const source = (phase: string) => "turn_" + kind + "_" + phase;
    const fallbackPhase = z === 1 ? "regular" : "thin";
    // These source and control pairs are mandatory for equivalence. Direct
    // comparisons also retain the independent one-dp boundary and wide stroke.
    for (const phase of ["one", "two", "omitted", "zero"]) {
      const name = source(phase);
      samePicture(image(sdk, name), image(out, name));
      samePicture(image(sdk, name), image(out, name + "_context"));
    }
    // Test the independent regular-parameter control even when it fails.
    // Save that failure on every affected row, alongside the deletion error.
    const regular = source(fallbackPhase);
    samePicture(image(out, regular), image(out, regular + "_context"));
    const regularError = different(image(sdk, regular), image(out, regular)).count;
    samePicture(image(sdk, source("omitted")), image(sdk, source("zero")));
    for (const p of ["one", "two", "omitted", fallbackPhase]) {
      for (const q of ["one", "two", "omitted", fallbackPhase])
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
        if (kind === "gap") {
          const { overlay, removed } = overDefault(inputs, w, h, copy, unit);
          docs.set(id + "_overlay", overlay);
          docs.set(id + "_off", removed);
        }
        checks.push({
          property,
          phase,
          id,
          name,
          unit,
          basis,
          value,
          regular,
          regularError,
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
  rejectUnavailable(dest, docs);
  return checks.map(({ id, name, regular, omitted, ...data }) => {
    const deleted = id + "_removed";
    const actual = image(dest, id),
      off = image(dest, deleted);
    restored(report(out, name + "_context"), report(dest, id));
    restored(report(out, regular + "_context"), report(dest, deleted));
    const direct = different(actual, image(sdk, name)).count;
    const fallback = different(off, image(sdk, regular)).count;
    samePicture(actual, image(sdk, name));
    samePicture(off, image(out, regular));
    assert.equal(fallback, data.regularError);
    const omission = different(off, image(sdk, omitted)).count;
    const changed = effect(actual, off);
    let restoredDefault = null;
    if (data.property === "borderDashGap") {
      restored(report(out, name + "_context"), report(dest, id + "_overlay"));
      restored(report(out, omitted + "_context"), report(dest, id + "_off"));
      samePicture(image(dest, id + "_overlay"), image(sdk, name));
      restoredDefault = different(image(dest, id + "_off"), image(sdk, omitted)).count;
      assert.equal(restoredDefault, 0);
    }
    return {
      key,
      ...data,
      direct,
      fallback,
      omission,
      changed,
      restoredDefault,
      failure: [
        fallback ? "regular control differs from SDK" : "",
        omission ? "single deletion differs from SDK omission" : "",
      ]
        .filter(Boolean)
        .join(" and "),
    };
  });
}
