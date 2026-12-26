import assert from "node:assert/strict";
import fs from "node:fs";
import { createHash } from "node:crypto";
import { join } from "node:path";
import { cellUses, rewrittenModel } from "../platform-proofs.mjs";
import { field, type Doc } from "../android-lengths/model.mts";
import { cases, type Case } from "./controls.mts";
import { documentOf, remove } from "./model.mts";

export const widths = [2, 4, 10];
export const originals = cases.filter(
  (c) => ["one", "two"].includes(c.phase) && ["dash", "gap", "clip", "round"].includes(c.kind),
);
export const id = (c: Case, stroke: number) => c.kind + "_" + stroke;
export function sample(kind: string, phase: string) {
  const c = cases.find((c) => c.kind === kind && c.phase === phase);
  assert.ok(c);
  return c;
}
// Explicit SDK numbers, never a prediction about missing Android attributes.
// Include the thin stroke on each side of the renderer's device-width boundary.
const patterns = [
  { width: 2, dash: [6, 4], gap: [4, 2] },
  { width: 4, dash: [8, 8], gap: [4, 4] },
  { width: 10, dash: [20, 20], gap: [10, 10] },
];
export function resetResources(res: string) {
  const rows = [];
  for (const kind of ["clip", "round", "gap", "dash"] as const) {
    const clip = kind === "clip" || kind === "round";
    for (const pattern of clip ? patterns.slice(0, 1) : patterns) {
      const c = sample(kind, "one");
      const name = id(c, pattern.width);
      const api = kind === "clip" ? "scope" : kind === "round" ? "outline" : kind;
      for (const phase of ["one", "two", "omitted"]) {
        const amount = sample(kind, phase).amount;
        rows.push([name + "_" + phase, api, amount, c.width, c.height, pattern.width, amount]);
      }
      if (kind === "gap" || kind === "dash") {
        const [one, two] = pattern[kind];
        rows.push([name + "_regular", kind, one, c.width, c.height, pattern.width, two]);
      }
    }
  }
  fs.mkdirSync(join(res, "layout"), { recursive: true });
  fs.writeFileSync(join(res, "..", "shapes.tsv"), rows.map((r) => r.join("\t")).join("\n") + "\n", {
    flag: "wx",
  });
}
function scoped(doc: Doc) {
  const room = doc.components[0].root.children[0];
  const node = field(doc.components[0].root);
  const parent = {
    ...room,
    id: "scope",
    style: room.style.filter((d) => !d.property.startsWith("overflow")),
    children: [node],
  };
  room.children = [parent];
}
export function reference(c: Case, w: number, h: number, z: number, stroke: number) {
  const doc = documentOf(c, w, h, z);
  if (c.kind === "clip") scoped(doc);
  if (c.kind === "gap" || c.kind === "dash") {
    const width = field(doc.components[0].root).style.filter((d) => d.property === "borderWidth");
    assert.equal(width.length, 1);
    width[0].value.value = stroke;
  }
  doc.files[0].sha256 = createHash("sha256")
    .update(JSON.stringify({ source: c, stroke, root: doc.components[0].root }))
    .digest("hex");
  return doc;
}
export function reset(doc: Doc, c: Case, form: string) {
  const cell = "style." + c.property + "=";
  const copy = structuredClone(doc);
  if (form === "auto") {
    const owner = field(copy.components[0].root);
    const source = owner.style.filter((d) => d.property === c.property).at(-1);
    assert.ok(source);
    owner.style.push({ ...source, value: { kind: "keyword", value: "auto" } });
  } else {
    assert.ok(c.kind === "clip" && ["inherit", "token"].includes(form));
    const result = rewrittenModel(copy, cell + "length:dp", form, {});
    assert.ok(result);
    Object.assign(copy, result.model);
  }
  assert.ok(cellUses(copy.components[0].root).has(cell + form));
  const off = remove(copy, c.property, form);
  assert.ok(!cellUses(off.components[0].root).has(cell + form));
  if (form === "auto") assert.deepEqual(off, doc);
  return { copy, off };
}
