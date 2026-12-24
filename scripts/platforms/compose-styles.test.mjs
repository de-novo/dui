import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { factTree } from "../../adapters/render-gpui/scripts/style-cases.mjs";

const { cases } = JSON.parse(readFileSync(new URL("../../rules/controls/measured/compose-styles.v1.json", import.meta.url), "utf8"));
const every = (node) => [node, ...(node.children ?? []).flatMap(every)];
const parts = (name) => every(factTree("Compose")(cases[`style.${name}`]));
/// The last value of a property on the first element that declares it.
const valueOf = (name, property) =>
  parts(name)
    .map(({ style = [] }) => style.findLast((one) => one.property === property)?.value)
    .find(Boolean);

test("every fact of the style cases is converted", () => {
  const open = Object.keys(cases).flatMap((name) => every(factTree("Compose")(cases[name])).flatMap(({ unresolvedStyle = [] }) => unresolvedStyle.map(({ text }) => `${name}: ${text}`)));
  assert.deepEqual(open, []);
});

test("the mode of a line height is Compose's own", () => {
  const modes = ["fixed", "minimum", "tight", "per_line"];
  assert.deepEqual(
    modes.map((name) => valueOf(`line_height_${name}_low`, "lineHeightMode").value),
    ["fixed", "minimum", "tight", "per-line"],
  );
});

test("a bullet has a size and a gap of its own", () => {
  for (const name of ["bullets_default", "bullets_large"]) {
    for (const property of ["listMarkerSize", "listMarkerGap"]) assert(valueOf(name, property), `${name} ${property}`);
  }
});

test("a background that is merged is one outline", () => {
  assert.equal(valueOf("text_background_merged", "textBackgroundJoin").value, "merged");
  assert.equal(valueOf("text_background_plain", "textBackgroundJoin").value, "separate");
});
