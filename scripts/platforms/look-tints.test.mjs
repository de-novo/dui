import assert from "node:assert/strict";
import { test } from "node:test";
import { over } from "./look-facts.mjs";
import { shadesOfTint } from "./look-tints.mjs";

const TINTS = { light: "#0088ff", dark: "#0091ff" };
const APP = "#ff2d55";
const WINDOW = { light: "#ffffff", dark: "#000000" };

/// The colors of a look with one that is a quarter of the tint over `grounds`, after the step.
function quarterOver(grounds) {
  const mixed = (tint) => Object.fromEntries(["light", "dark"].map((scheme) => [scheme, over(`${tint[scheme]}40`, grounds[scheme])]));
  const colors = { tint: { ...TINTS }, window: { ...WINDOW }, fill: { ...mixed(TINTS), source: "measured" } };
  shadesOfTint(colors, { [APP]: { fill: mixed({ light: APP, dark: APP }) } }, { bases: ["tint"], window: "window" });
  return colors.fill;
}

test("a shade of the tint over the window of both schemes lets through what it stands on", () => {
  assert.deepEqual(quarterOver(WINDOW), { light: "$tint/0.25", dark: "$tint/0.25", source: "measured" });
});

test("a shade over one fixed color keeps it", () => {
  assert.deepEqual(quarterOver({ light: "#ffffff", dark: "#ffffff" }), { light: "$tint/0.25 over #ffffff", dark: "$tint/0.25 over #ffffff", source: "measured" });
});
