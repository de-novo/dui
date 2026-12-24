import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { bindingFor, controlTree } from "./controls.mjs";

const { platforms } = JSON.parse(readFileSync(new URL("../../rules/controls/bindings.v1.json", import.meta.url), "utf8"));
const location = { file: "app", line: 1, column: 1 };
const shown = (type, given) => controlTree({ platform: "flutter", type, arguments: given, location }, () => ({})).control;

test("a named constructor makes the control of its class", () => {
  assert.deepEqual(shown("material.FilledButton.tonal", { child: "Go" }), { ...shown("material.FilledButton", { child: "Go" }), variant: "tonal" });
  assert.deepEqual(shown("material.ElevatedButton.icon", { label: "Go" }).variant, "elevated");
  assert.equal(shown("material.FloatingActionButton.large", { child: "+" }).size, "large");
  assert.equal(shown("cupertino.CupertinoButton.filled", { child: "Go", sizeStyle: "CupertinoButtonSize.small" }).size, "small");
  // A constructor that no rule knows stays open.
  assert.equal(bindingFor("flutter", "material.TabBar.secondary"), undefined);
});

test("every named constructor belongs to a class of the table", () => {
  for (const [platform, { constructors = {}, classes }] of Object.entries(platforms))
    for (const name of Object.keys(constructors)) assert.ok(classes[name.slice(0, name.lastIndexOf("."))], `${platform} ${name}`);
});
