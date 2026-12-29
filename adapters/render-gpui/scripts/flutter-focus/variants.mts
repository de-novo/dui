// Two independent amounts must survive each rewrite. The rendered default
// stays in place, including when the widget supplies a one-line caret height.
import assert from "node:assert/strict";
import { cellUses, rewrittenModel, withoutCell } from "../platform-proofs.mjs";
import {
  alternatives,
  measuredBasis,
  units,
  type Node,
  type Report,
} from "../metric-lengths/proof.mts";
import { family } from "../metric-lengths/flutter.mts";
import { expanded, type Case } from "./controls.mts";

type Doc = ReturnType<typeof expanded>;
export type Variant = { form: string; doc: Doc; basis?: number; value?: number };
const metricForms = units.map((u) => "length:" + u);
export const ordinary = [
  "px",
  "rem",
  "em",
  "pt",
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
  "sp",
]
  .map((u) => "length:" + u)
  .concat(["clamp", "token", "inherit"]);
export const forms = (property: string) =>
  property === "caretHeight"
    ? metricForms.filter((f) => f !== "length:lh")
    : [...ordinary, ...metricForms];

function heights(root: Node, control: Node, report: Report) {
  const property = "caretHeight";
  const { node, own } = measuredBasis(root, property, report, family);
  const writes = node.style.filter((d) => d.property === property);
  assert.equal(writes.length, 2);
  const [base, explicit] = writes;
  assert.ok(!base.when && !explicit.when);
  assert.deepEqual(base.value, { kind: "length", value: 1, unit: "lh" });
  assert.equal(explicit.value.kind, "length");
  assert.equal(explicit.value.unit, "dp");
  assert.equal(node.id, "case.0");
  const amount = explicit.value.value;
  assert.ok(typeof amount === "number" && Number.isFinite(amount) && amount > 0);
  assert.deepEqual(withoutCell(root, "style.caretHeight=length:dp"), control);
  const index = node.style.indexOf(explicit);
  return units
    .filter((unit) => unit !== "lh")
    .map((unit) => {
      const tree = structuredClone(root);
      const value = amount / own[unit];
      assert.equal(Math.fround(value * own[unit]), amount);
      tree.children[0].style[index].value = { kind: "length", unit, value };
      assert.deepEqual(withoutCell(tree, "style.caretHeight=length:" + unit), control);
      return { unit, tree, value, basis: own[unit] };
    });
}

export function variants(
  group: Case,
  root: Node,
  omitted: Node,
  report: Report,
  screen: { width: number; height: number },
): Variant[] {
  const [property] = group;
  assert.ok(
    property === "lensFocusOffsetX" ||
      property === "caretHeight" ||
      property === "caretCornerRadius",
  );
  const cell = "style." + property + "=length:dp";
  const prefix = "style." + property + "=";
  assert.deepEqual(withoutCell(root, cell), omitted);
  const metric =
    property === "caretHeight"
      ? heights(root, omitted, report)
      : alternatives(root, property, report, family);
  const doc = expanded(root, undefined);
  const wrap = (tree: Node) => ({ ...doc, components: [{ ...doc.components[0], root: tree }] });
  const list: Variant[] = metric.map(({ unit, tree, value, basis }) => ({
    form: "length:" + unit,
    doc: wrap(tree),
    value,
    basis,
  }));
  if (property !== "caretHeight")
    for (const form of ordinary) {
      const result = rewrittenModel(doc, cell, form, screen);
      assert.ok(result);
      const next = result.model.components[0].root;
      assert.ok(cellUses(next).has(prefix + form));
      const removed = withoutCell(next, prefix + form);
      // Inheritance also places the value on the parent. Leave that declaration
      // alone in the omission redraw to test the link to the child itself.
      if (form === "inherit") assert.deepEqual(withoutCell(removed, cell), omitted);
      else assert.deepEqual(removed, omitted);
      list.push({ form, doc: result.model });
    }
  assert.deepEqual(list.map((v) => v.form).sort(), forms(property).sort());
  return list;
}

export function drop(doc: Doc, property: string, form: string): Doc {
  const cell = "style." + property + "=" + form;
  const root = doc.components[0].root;
  assert.ok(cellUses(root).has(cell));
  const stripped = withoutCell(root, cell);
  assert.ok(!cellUses(stripped).has(cell));
  return { ...doc, components: [{ ...doc.components[0], root: stripped }] };
}
