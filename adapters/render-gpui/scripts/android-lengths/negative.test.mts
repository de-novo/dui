import assert from "node:assert/strict";
import fs from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import type { Report } from "../metric-lengths/proof.mts";
import { groups, resources, stem } from "./controls.mts";
import { convert, context, model } from "./model.mts";
import { failingFace, versions } from "./variants.mts";

test("only the exact secondary missing-face symptom accompanies a rejected local fade measurement", async (t) => {
  const g = groups.find((g) => g.property === "scrollEdgeEffectLength");
  assert.ok(g);
  const res = fs.mkdtempSync(join(tmpdir(), "android-face-"));
  t.after(() => fs.rmSync(res, { recursive: true, force: true }));
  resources(res);
  const inputs = await convert(res);
  const base = context(model(inputs, stem(g, "original"), 390, 844));
  const doc = failingFace(base, "layout.0", "Absent Android metric face");
  const ids = ["root", "room", "layout.0", "layout.0/0-content", "layout.1", "layout.2"];
  const missing = { unavailable: "missing face" };
  const ok = {
    family: "Droid Sans Fallback",
    size: 18,
    ch: 9,
    ex: 9,
    cap: 9,
    ic: 18,
    lh: 20,
    rch: 9,
    rex: 9,
    rcap: 9,
    ric: 18,
    rlh: 20,
  };
  const symptom = {
    property: "fontExtentPadding",
    text: "View",
    reason: "the font does not say how far its tallest glyphs reach",
    unrenderable: false,
  };
  const report: Report = {
    error: undefined,
    open: [],
    texts: [],
    unresolved: [symptom],
    unrenderable: [],
    boxes: ids.map((id) => ({ id, x: 0, y: 0, width: 100, height: 80 })),
    fontUnits: Object.fromEntries(ids.map((id, i) => [id, i < 2 ? ok : missing])),
  };
  const expected = (e: unknown) => e instanceof Error && e.message === "unverified face or glyphs";
  assert.throws(() => versions(doc, g, report), expected);
  for (const bad of [
    { unresolved: [] },
    { unresolved: [symptom, symptom] },
    { unresolved: [{ ...symptom, text: "Other" }] },
    { open: ["extra"] },
    { unrenderable: ["extra"] },
    { error: "extra" },
    { texts: ["extra"] },
    { fontUnits: { ...report.fontUnits, "layout.2": ok } },
    { fontUnits: { ...report.fontUnits, "layout.0": { unavailable: "missing metric glyph" } } },
    { fontUnits: { ...report.fontUnits, root: missing } },
  ])
    assert.throws(
      () => versions(doc, g, { ...report, ...bad }),
      (e) => !expected(e),
    );
  assert.throws(() => versions(base, g, report), /unexpected unavailable font/);
});
