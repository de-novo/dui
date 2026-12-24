import assert from "node:assert/strict";
import { test } from "node:test";

import { casesLeftOut, reportLeftOut } from "./picture-left-out.mts";

const both = { light: {}, dark: {} };
const cases: [string, { kind: string; scenes?: Record<string, unknown> }][] = [
  ["button", { kind: "button", scenes: both }],
  ["form", { kind: "form", scenes: both }],
  ["form.plain", { kind: "form", scenes: both }],
  ["blocks", { kind: "blocks", scenes: both }],
  ["badge", { kind: "button", scenes: both }],
  ["chip", { kind: "button", scenes: both }],
  ["value", { kind: "button" }],
];
const pictures: Record<string, string[]> = { chip: ["light"], badge: [], value: ["light"] };

test("every case that is not compared is named with its reason", () => {
  const found = casesLeftOut(cases, {
    isDrawn: ({ kind }) => kind !== "form",
    isCompared: ({ kind }) => kind !== "blocks",
    scenesOf: (id) => pictures[id] ?? ["light", "dark"],
  });
  assert.deepEqual(reportLeftOut(found, "uikit"), [
    "uikit: 2 cases left out, no look draws the kind: form, form.plain",
    "uikit: 1 cases left out, not compared with this host: blocks",
    "uikit: 1 cases left out, no picture of the host: badge",
    "uikit: 1 cases left out, no picture of the host in dark: chip",
  ]);
});
