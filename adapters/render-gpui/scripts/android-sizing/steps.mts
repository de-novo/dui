// A match in font size alone is diagnostic. Never infer a glyph basis from
// the fitted advance, or substitute a font for Android's label.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { units } from "../metric-lengths/proof.mts";
import { field, model, type Inputs, type Doc } from "../android-lengths/model.mts";
import { draw, image, report } from "../android-lengths/draw.mts";
import { different } from "../flutter-focus/measure.mts";
import { cellUses, sameLength, withoutCell } from "../platform-proofs.mjs";
import { details } from "./compare.mts";
import { widths } from "./controls.mts";

export const ordinary = [
  "px",
  "rem",
  "em",
  "pt",
  "dp",
  "vw",
  "vh",
  "svw",
  "svh",
  "lvw",
  "lvh",
  "dvw",
  "dvh",
  "vmin",
  "vmax",
  "cqw",
  "cqh",
  "cqi",
  "cqb",
  "cqmin",
  "cqmax",
]
  .map((u) => "length:" + u)
  .concat("clamp");
export const stepForms = [...ordinary, ...units.map((u) => "length:" + u), "auto"];
function control(dir: string, name: string) {
  return fs
    .readFileSync(join(dir, name + ".txt"), "utf8")
    .trim()
    .split(" ");
}
function replace(
  doc: Doc,
  property: string,
  form: string,
  value: { kind: string; value?: unknown; unit?: string },
) {
  const copy = structuredClone(doc),
    root = copy.components[0].root;
  const list = field(root).style.filter((s) => s.property === property);
  assert.equal(list.length, 1);
  assert.ok(!list[0].when);
  list[0].value = value;
  const cell = "style." + property + "=" + form;
  assert.ok(cellUses(root).has(cell));
  const off = structuredClone(copy);
  off.components[0].root = withoutCell(root, cell);
  assert.ok(!field(off.components[0].root).style.some((s) => s.property === property));
  return { copy, off };
}
export async function steps(inputs: Inputs, dir: string, w: number, h: number, z: number) {
  const key = w + "x" + h + "/" + z,
    sdk = join(dir, "sdk", key),
    out = join(dir, "dui", key),
    dest = join(dir, "steps", key);
  const docs = new Map<string, Doc>();
  const checks = [];
  const missing = [];
  for (const width of widths)
    for (const phase of ["one", "two"]) {
      const base = "step_" + width + "_" + phase;
      const doc = model(inputs, base, w, h);
      const stride = field(doc.components[0].root).style.filter(
        (d) => d.property === "textFitStep",
      );
      assert.equal(stride.length, 1);
      const amount = Number(control(sdk, base)[1]) / z;
      assert.deepEqual(stride[0].value, { kind: "length", unit: "sp", value: amount });
      const fontSize = Number(control(sdk, "mode_" + width + "_none")[4]) / z;
      assert.equal(fontSize, details(out, "mode_" + width + "_none", z).lines[0].size / z);
      const context = {
        fontSize,
        rootFontSize: doc.documentStyle.rootFontSize.value,
        screen: { width: w, height: h },
      };
      for (const form of ordinary) {
        const value = sameLength({ kind: "length", unit: "dp", value: amount }, form, context);
        assert.ok(value);
        const { copy, off } = replace(doc, "textFitStep", form, value);
        const id = base + "_" + form.replace(":", "_");
        docs.set(id, copy);
        const removed = base + "_removed";
        if (docs.has(removed)) assert.deepEqual(off, docs.get(removed));
        else docs.set(removed, off);
        checks.push({ base, form, id, removed, reference: base, property: "textFitStep" });
      }
      const metrics = report(out, base).fontUnits;
      for (const unit of units) {
        const node = unit.startsWith("r") ? "root" : "layout.0";
        const evidence = metrics[node];
        assert.ok(evidence && "unavailable" in evidence);
        missing.push({
          key,
          base,
          property: "textFitStep",
          form: "length:" + unit,
          reason: evidence.unavailable,
        });
      }
      for (const [prefix, property] of [
        ["step", "textFitStep"],
        ["preset", "textFitSizes"],
      ]) {
        const name = prefix + "_" + width + "_" + phase,
          id = name + "_auto",
          removed = name + "_removed";
        const { copy, off } = replace(model(inputs, name, w, h), property, "auto", {
          kind: "keyword",
          value: "auto",
        });
        docs.set(id, copy);
        if (docs.has(removed)) assert.deepEqual(off, docs.get(removed));
        else docs.set(removed, off);
        checks.push({
          base: name,
          property,
          form: "auto",
          id,
          removed,
          reference: prefix + "_" + width + "_omitted",
        });
      }
    }
  await draw(dest, w, h, z, docs);
  const scored = checks.map(({ base, form, id, removed, reference, property }) => {
    const actual = image(dest, id),
      off = image(dest, removed);
    const omitted = base.replace(/_[^_]+$/, "_omitted");
    const native = image(sdk, reference);
    const size = details(dest, id, z).lines[0].size;
    const expected = Number(control(sdk, reference)[4]);
    return {
      key,
      base,
      property,
      form,
      size,
      expected,
      pixels: different(actual, native).count,
      model: different(actual, image(out, reference)).count,
      deleted: different(off, image(sdk, omitted)).count,
      changed: different(actual, off).count,
    };
  });
  return [...scored, ...missing];
}
