import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { factTree } from "../../adapters/render-gpui/scripts/style-cases.mjs";

const { cases } = JSON.parse(readFileSync(new URL("../../rules/controls/measured/gtk-styles.v1.json", import.meta.url), "utf8"));
const every = (node) => [node, ...(node.children ?? []).flatMap(every)];
const parts = (name) => every(factTree("GTK")(cases[`style-${name}`]));
/// The last value of a property on the first element that declares it.
const valueOf = (name, property) =>
  parts(name)
    .map(({ style = [] }) => style.findLast((one) => one.property === property)?.value)
    .find(Boolean)?.value;

test("every fact of the style cases is converted", () => {
  const open = Object.keys(cases).flatMap((name) => every(factTree("GTK")(cases[name])).flatMap(({ unresolvedStyle = [] }) => unresolvedStyle.map(({ text }) => `${name}: ${text}`)));
  assert.deepEqual(open, []);
});

test("a label reports its baseline rounded up and draws its text at whole points", () => {
  // The room over the baselines of the font at 12 and 18 px: 11.625 and 17.4375.
  const tops = (name) => cases[`style-${name}`].parts.labels.map(({ frame }) => frame.y);
  assert.deepEqual(tops("baseline_top"), [18 - 11, 18 - 17]);
  assert.equal(tops("baseline_child_1")[0], 15 + 18 - 11);
});

test("hinted font metrics are whole points", () => {
  assert.deepEqual(cases["style-advances_whole"].geometry.frame, { width: 221, height: 18 + 5 });
  assert.equal(valueOf("advances_whole", "fontMetricsRounding"), "whole");
  assert.equal(valueOf("advances_whole", "glyphAdvanceRounding"), "whole");
  assert.equal(valueOf("advances_exact", "glyphAdvanceRounding"), undefined);
  // Its baseline lies 17.4375 under the top, and is drawn there.
  assert.equal(valueOf("advances_exact", "glyphPlacement"), "free");
});

test("tabs keep the alignment of the text after them", () => {
  assert.equal(valueOf("tabs_aligned", "tabStops"), "center 40px, end 110px, decimal 180px");
});

test("a text tag's background is as high as the line, whatever background-full-height says", () => {
  for (const name of ["background_line", "background_glyphs"]) assert.equal(valueOf(name, "textBackgroundHeight"), "line");
});
