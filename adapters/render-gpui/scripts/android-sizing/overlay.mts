// Exercise a single override of Android's converted omitted-gap declaration.
// Only the gap has a declared default. A missing dash removes the pattern.
import assert from "node:assert/strict";
import { context, field, model, type Doc, type Inputs } from "../android-lengths/model.mts";
import { withoutCell } from "../platform-proofs.mjs";

export function overDefault(inputs: Inputs, w: number, h: number, variant: Doc, unit: string) {
  const control = context(model(inputs, "turn_gap_omitted", w, h));
  const original = field(control.components[0].root);
  const gap = original.style.filter((d) => d.property === "borderDashGap");
  assert.equal(gap.length, 1);
  assert.deepEqual(gap[0].value, { kind: "length", unit: "dp", value: 0 });
  const overlay = structuredClone(control);
  const root = overlay.components[0].root;
  const supplied = field(variant.components[0].root);
  const other = (n: typeof original) =>
    n.style.filter((d) => d.property !== "borderDashGap").map((d) => [d.property, d.value]);
  assert.deepEqual(other(original), other(supplied));
  const one = supplied.style.filter((d) => d.property === "borderDashGap");
  assert.equal(one.length, 1);
  assert.equal(one[0].value.unit, unit);
  field(root).style.push(one[0]);
  const removed = structuredClone(overlay);
  removed.components[0].root = withoutCell(root, "style.borderDashGap=length:" + unit);
  assert.deepEqual(removed, control);
  return { overlay, removed };
}
