// These are equivalents in the model, never additional Android XML spellings.
import assert from "node:assert/strict";
import { join } from "node:path";
import { face, field, type Doc } from "../android-lengths/model.mts";
import { draw, image, report } from "../android-lengths/draw.mts";
import { different } from "../flutter-focus/measure.mts";
import { measuredBasis, ready, restored, units, type Report } from "../metric-lengths/proof.mts";
import { cellUses, sameLength } from "../platform-proofs.mjs";
import { cases, type Case } from "./controls.mts";
import { documentOf, remove } from "./model.mts";

export const ordinary =
  "px rem em pt dp vw vh svw svh lvw lvh dvw dvh vmin vmax cqw cqh cqi cqb cqmin cqmax sp".split(
    " ",
  );
function metrics(doc: Doc, c: Case, base: Report) {
  const root = doc.components[0].root;
  if (c.kind !== "space" && c.kind !== "size")
    return measuredBasis(root, c.property, base, face).own;
  // The marker has an explicit line box with a single invisible space.
  // Verify its own metrics without treating it as an element-only fixture.
  ready(base);
  const local = base.fontUnits[field(root).id],
    top = base.fontUnits[root.id];
  assert.ok(local && top && !("unavailable" in top));
  if ("unavailable" in local) {
    assert.equal(local.unavailable, "line differs from the natural line");
    return local;
  }
  assert.deepEqual([local.family, local.size, top.family, top.size], [face, 16, face, 18]);
  for (const unit of units) {
    assert.ok(Number.isFinite(local[unit]) && local[unit] > 0);
    if (unit.startsWith("r")) assert.equal(local[unit], top[unit.slice(1) as keyof typeof top]);
  }
  return local;
}

export function changes(doc: Doc, c: Case, base: Report, width: number, height: number) {
  const own = metrics(doc, c, base);
  const forms = [...ordinary, ...units].map((u) => "length:" + u).concat("clamp");
  const expected = remove(doc, c.property).components[0].root;
  return forms.map((form) => {
    const copy = structuredClone(doc);
    const root = copy.components[0].root;
    const d = field(root)
      .style.filter((d) => d.property === c.property)
      .at(-1);
    assert.ok(
      d && d.value.kind === "length" && d.value.unit === "dp" && d.value.value === c.amount,
    );
    const unit = units.find((u) => "length:" + u === form);
    if (unit && "unavailable" in own) return { form, blocked: own.unavailable };
    const basis = unit && !("unavailable" in own) ? own[unit] : null;
    const value =
      unit && basis !== null
        ? { kind: "length", unit, value: c.amount / basis }
        : sameLength(d.value, form, { fontSize: 16, rootFontSize: 18, screen: { width, height } });
    assert.ok(value);
    d.value = value;
    const cell = "style." + c.property + "=" + form;
    assert.ok(cellUses(root).has(cell));
    const off = remove(copy, c.property, form);
    assert.ok(!cellUses(off.components[0].root).has(cell));
    // Deleting the px cell also removes a px default. Keep that outcome.
    const collision = form === "length:px" && cellUses(expected).has(cell);
    if (!collision) assert.deepEqual(off.components[0].root, expected);
    return { copy, off, form, collision, basis };
  });
}

export async function replay(dir: string, w: number, h: number, z: number) {
  const key = w + "x" + h + "/" + z,
    sdk = join(dir, "sdk", key),
    out = join(dir, "dui", key);
  const rows = [];
  for (const c of cases) {
    if ((c.phase !== "one" && c.phase !== "two") || c.kind === "round") continue;
    const dest = join(dir, "variants", key, c.name);
    const docs = new Map<string, Doc>();
    const original = report(out, c.name),
      omitted = c.kind + "_omitted";
    const choices = changes(documentOf(c, w, h, z), c, original, w, h);
    // Delete each cell independently. Share the draw only when the entire
    // resulting document is identical, including its source and environment.
    const deleted = (collision: boolean | undefined) =>
      collision ? "default_removed" : "override_removed";
    for (const { copy, off, form, blocked, collision } of choices) {
      if (blocked !== undefined) continue;
      assert.ok(copy && off);
      docs.set(form, copy);
      const key = deleted(collision);
      const previous = docs.get(key);
      if (previous) assert.deepEqual(off, previous);
      else docs.set(key, off);
    }
    await draw(dest, w, h, z, docs);
    const target = image(sdk, c.name),
      fallback = image(sdk, omitted);
    for (const { form, collision, basis, blocked } of choices) {
      if (blocked !== undefined) {
        rows.push({ key, name: c.name, property: c.property, form, reasons: [blocked] });
        continue;
      }
      const actual = image(dest, form),
        off = image(dest, deleted(collision));
      const reasons = [];
      for (const [ref, variant] of [
        [original, form],
        [report(out, omitted), deleted(collision)],
      ] as const) {
        try {
          restored(ref, report(dest, variant));
        } catch (error) {
          if (!(error instanceof assert.AssertionError)) throw error;
          reasons.push(variant + " report differs");
        }
      }
      rows.push({
        key,
        name: c.name,
        property: c.property,
        form,
        basis,
        collision,
        direct: different(actual, target).count,
        removed: different(off, fallback).count,
        effect: different(actual, off).count,
        reasons,
      });
    }
  }
  return rows;
}
