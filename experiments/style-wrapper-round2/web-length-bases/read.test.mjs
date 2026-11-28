import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { draw, drawWithheld } from "./fixture-page.mjs";
import { lengthDeclaration } from "./draw.mjs";
import { appliedDeclaration, usedLength } from "./read.mjs";
import {
  completedReplayLabels,
  loadSource,
  readLengths,
  swapWidthBases,
  withReference,
} from "./fixture.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const source = loadSource();
const plan = readLengths(source.css, source.context);

function sha(text) {
  return createHash("sha256").update(text).digest("hex");
}
function byId(id, rows = plan.cases) {
  return rows.find((item) => item.id === id);
}

test("authored html keeps the stylesheet and the frozen text", () => {
  assert.equal(source.oracle.includes(source.css.trim()), true);
  assert.equal(source.mixed.includes(source.css.trim()), true);
  assert.equal(source.unknown.includes(source.css.trim()), true);
  assert.equal(source.oracle.includes('data-case="em-font">Ag<'), true);
  assert.equal(source.context.text["em-font"], "Ag");
  assert.equal(source.context.parentWidthPx !== source.context.parentFontPx, true);
  assert.equal(source.context.parentFontPx !== source.context.childFontPx, true);
  assert.equal(source.context.childFontPx !== source.context.rootFontPx, true);
});

test("lowered fields separate em width, em font-size, percent, and rem", () => {
  assert.equal(plan.diagnostics.some((item) => item.code === "context-disagreement"), false);
  const emWidth = byId("em-width");
  const emFont = byId("em-font");
  const pct = byId("pct");
  const rem = byId("rem");
  assert.equal(emWidth.meaning, "length.resolve");
  assert.equal(emWidth.operation, "resolve-css-length");
  assert.deepEqual(emWidth.fields, { value: 2, unit: "em", reference: "element-font" });
  assert.deepEqual(emFont.fields, { value: 2, unit: "em", reference: "parent-font" });
  assert.deepEqual(pct.fields, { value: 50, unit: "%", reference: "containing" });
  assert.deepEqual(rem.fields, { value: 2, unit: "rem", reference: "root" });
  assert.equal(emWidth.fields.reference === pct.fields.reference, false);
  assert.equal(plan.cases.some((item) => item.id === "mixed" || item.id === "vw"), false);
  const mixed = plan.diagnostics.find((item) => item.code === "mixed-basis");
  const unknown = plan.diagnostics.find((item) => item.code === "unknown-basis" && item.id === "vw");
  assert.equal(mixed.text, "calc(1em + 50%)");
  assert.equal(unknown.unit, "vw");
  assert.equal(unknown.reference, undefined);
});

test("the completed replay labels both widths containing", () => {
  const labeled = completedReplayLabels(source.css);
  const em = labeled.fields.find((item) => item.id === "em-width" && item.property === "width");
  const pct = labeled.fields.find((item) => item.id === "pct" && item.property === "width");
  const font = labeled.fields.find((item) => item.id === "em-font" && item.property === "font-size");
  const rem = labeled.fields.find((item) => item.id === "rem" && item.property === "width");
  assert.deepEqual(em, { id: "em-width", property: "width", value: 2, unit: "em", reference: "containing" });
  assert.deepEqual(pct, { id: "pct", property: "width", value: 50, unit: "%", reference: "containing" });
  assert.equal(em.reference, pct.reference);
  assert.equal(font.reference, "containing");
  assert.equal(rem.reference, "root");
  assert.equal(byId("em-width").fields.reference === em.reference, false);
});

test("each frozen measure moves only its own used length", () => {
  const base = plan.context;
  const em = byId("em-width").fields;
  const font = byId("em-font").fields;
  const pct = byId("pct").fields;
  const rem = byId("rem").fields;
  assert.deepEqual([usedLength(em, base), usedLength(font, base), usedLength(pct, base), usedLength(rem, base)], [20, 32, 100, 40]);
  const child = { ...base, childFontPx: 14 };
  assert.equal(usedLength(em, child), 28);
  assert.equal(usedLength(font, child), 32);
  assert.equal(usedLength(pct, child), 100);
  assert.equal(usedLength(rem, child), 40);
  const parentWidth = { ...base, parentWidthPx: 240 };
  assert.equal(usedLength(pct, parentWidth), 120);
  assert.equal(usedLength(em, parentWidth), 20);
  assert.equal(usedLength(font, parentWidth), 32);
  assert.equal(usedLength(rem, parentWidth), 40);
  const parentFont = { ...base, parentFontPx: 18 };
  assert.equal(usedLength(font, parentFont), 36);
  assert.equal(usedLength(em, parentFont), 20);
  assert.equal(usedLength(pct, parentFont), 100);
  assert.equal(usedLength(rem, parentFont), 40);
  const root = { ...base, rootFontPx: 24 };
  assert.equal(usedLength(rem, root), 48);
  assert.equal(usedLength(em, root), 20);
  assert.equal(usedLength(font, root), 32);
  assert.equal(usedLength(pct, root), 100);
});

test("a losing parent-font reading and a plan-only basis swap leave the oracle bytes", () => {
  const before = sha(source.oracle);
  const losing = withReference(plan, "em-width", "parent-font");
  assert.equal(usedLength(byId("em-width", losing.cases).fields, plan.context), 32);
  assert.equal(appliedDeclaration(byId("em-width", losing.cases).fields), "2em");
  const swapped = swapWidthBases(plan);
  assert.equal(byId("em-width", swapped.cases).fields.reference, "containing");
  assert.equal(byId("pct", swapped.cases).fields.reference, "element-font");
  assert.equal(byId("em-width", swapped.cases).fields.unit, "em");
  assert.equal(byId("pct", swapped.cases).fields.unit, "%");
  assert.equal(usedLength(byId("em-width", swapped.cases).fields, plan.context), 4);
  assert.equal(usedLength(byId("pct", swapped.cases).fields, plan.context), 500);
  assert.equal(appliedDeclaration(byId("em-width", swapped.cases).fields), "2em");
  assert.equal(appliedDeclaration(byId("pct", swapped.cases).fields), "50%");
  assert.equal(sha(readFileSync(join(here, "source/oracle.html"))), before);
  assert.equal(readFileSync(join(here, "draw.mjs"), "utf8").includes("readFileSync"), false);
  assert.equal(readFileSync(join(here, "draw.mjs"), "utf8").includes("lengths.css"), false);
});

test("applied css keeps the unit and the used-length variant follows the reference", () => {
  const applied = draw(plan, plan.context, "applied");
  const used = draw(plan, plan.context, "used");
  assert.equal(applied.html.includes("width: 2em"), true);
  assert.equal(applied.html.includes("font-size: 2em"), true);
  assert.equal(applied.html.includes("width: 50%"), true);
  assert.equal(applied.html.includes("width: 2rem"), true);
  assert.equal(applied.html.includes(">Ag<"), true);
  assert.equal(used.html.includes("width: 20px"), true);
  assert.equal(used.html.includes("font-size: 32px"), true);
  assert.equal(used.html.includes("width: 100px"), true);
  assert.equal(used.html.includes("width: 40px"), true);
  assert.equal(used.html.includes("width: 2em"), false);
  const swapped = swapWidthBases(plan);
  const swapApplied = draw(swapped, plan.context, "applied");
  const swapUsed = draw(swapped, plan.context, "used");
  assert.equal(swapApplied.html.includes("width: 2em"), true);
  assert.equal(swapApplied.html.includes("width: 50%"), true);
  assert.equal(swapUsed.html.includes("width: 4px"), true);
  assert.equal(swapUsed.html.includes("width: 500px"), true);
  assert.equal(lengthDeclaration(byId("em-width"), plan.context, "used").px, 20);
  const withheld = drawWithheld(plan, plan.context);
  assert.equal(withheld.html.includes("data-case"), false);
  assert.equal(withheld.html.includes("calc("), false);
  assert.equal(withheld.html.includes("10vw"), false);
});

test("percent height needs the containing height and cannot use the width", () => {
  const fields = {value: 25, unit: "%", reference: "containing"};
  assert.equal(usedLength(fields, {parentWidthPx: 400}, "height"), null);
  assert.equal(usedLength(fields, {parentWidthPx: 400, parentHeightPx: 80}, "height"), 20);
  assert.equal(usedLength({value: 2, unit: "em", reference: "element-font"}, {}), null);
});
