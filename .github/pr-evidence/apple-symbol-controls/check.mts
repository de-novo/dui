// Retain failures alongside the positive controls. A successful alternate does
// not turn a failed reset or independent omission into evidence.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import { join } from "node:path";
import { model } from "../apple-symbol-modes/model.mts";
import { measure, report } from "../apple-symbol-modes/check.mts";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { withoutCell, cellUses } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
import { controlTree } from "../../../adapters/native-map/controls.mjs";
import { convertElement } from "../../../scripts/platforms/convert.mjs";
import { location } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { button, expand } from "./buttons.mts";
const toExpand = [];
const [dir, tool, expander] = process.argv.slice(2);
const rows = JSON.parse(fs.readFileSync(join(dir, "facts.json"), "utf8"));
const properties = {
  geometric: ["symbolScale", "medium", "small"],
  thermometer: ["symbolVariableValueMode", "draw", "auto"],
  dial: ["symbolVariableValueMode", "color", "auto"],
  button: ["controlSize", "regular", "extra-large"],
  scale: ["symbolScale", "medium", "small"],
  variant: ["symbolVariant", "none", "rectangle"],
  flat: ["symbolColorRenderingMode", "flat", "auto"],
  draw: ["symbolVariableValueMode", "draw", "auto"],
  color: ["symbolVariableValueMode", "color", "auto"],
  template: ["contentTintColor", "currentcolor", "none"],
  control: ["controlSize", "regular", "extra-large"],
  value: ["symbolVariableValue", "none", "number"],
};
const key = (r) => r.id.replace(/[^-]+$/, "off");
const cells = new Map();
const jobs = [];
const docs = new Map();
const seen = new Set();
for (const r of rows) {
  const { id, width, height, scale, index, series, variant, facts: f } = r;
  assert.equal(id, [series, width, scale, index, variant].join("-"));
  assert.ok(!seen.has(id));
  seen.add(id);
  const doc = series === "button" ? button(r) : model(r);
  if (series !== "button") {
    const args = { systemName: f.name, ...("value" in f ? { variableValue: f.value } : {}) };
    const node = controlTree(
      { platform: "ios", type: "SwiftUI.Image", arguments: args, location },
      convertElement,
    );

    doc.extractor.name = "catalyst-sdk";
    const root = doc.components[0].root;
    const child = root.children[0];
    assert.deepEqual(node.symbol, child.symbol);
    child.style.push(...(node.style ?? []).filter((d) => d.property === "symbolVariableValue"));
  }
  const root = doc.components[0].root;
  const child = series === "button" ? root.children[0].children[0].children[0] : root.children[0];
  docs.set(id, doc);
  function schedule(name: string, record: object) {
    const path = join(dir, name);
    fs.writeFileSync(path + ".json", JSON.stringify(record));
    if (series === "button") toExpand.push(path + ".json", path + ".expanded.json");
    jobs.push(
      [
        path + (series === "button" ? ".expanded.json" : ".json"),
        path + ".png",
        width,
        height,
        scale,
        1,
      ].join("\t"),
    );
  }
  schedule(id, doc);
  if (variant === "off") continue;
  const [prop, a, b] = properties[series];
  const value =
    {
      reset: "auto",
      template: "currentcolor",
      original: "none",
      nil: "none",
      some: "number",
      extraLarge: "extra-large",
    }[variant] ?? variant;
  assert.ok([a, b].includes(value));
  const cell = "style." + prop + "=" + value;
  const declares = cellUses(child).has(cell);
  assert.equal(declares, variant !== "nil");
  const removed = structuredClone(doc);
  const stripped = withoutCell(root, cell);
  removed.components[0].root = stripped;
  assert.deepEqual(stripped, docs.get(key(r)).components[0].root);
  cells.set(id, declares ? cell : "absent:" + cell);
  schedule(id + "-removed", removed);
}
assert.equal(seen.size, Object.keys(properties).length * 6);
expand(dir, expander, toExpand);
const list = join(dir, "draw.tsv");
fs.writeFileSync(list, jobs.join("\n") + "\n");
execFileSync(tool, [list], { env: { ...process.env, DUI_DRAW_BOXES: "1" }, stdio: "inherit" });
const scores = [];
for (const row of rows) {
  const { id, variant } = row;
  let problem = "";
  function read(name: string) {
    const path = join(dir, name + ".png");
    if (!name.endsWith("-sdk")) {
      const data = JSON.parse(fs.readFileSync(path + ".json", "utf8"));
      if (row.series === "control") {
        assert.ok(
          data.unrenderable.length > 0 &&
            data.unrenderable.every(
              (d) => d.property === "controlSize" && d.reason === "no native GPUI API",
            ),
        );
        problem = "unrenderable";
      } else if (row.series === "button") {
        assert.equal(data.error, undefined);
        for (const k of ["open", "unresolved", "unrenderable"]) if (data[k].length) problem = k;
        if (data.texts.map((t) => t.text).join("") !== row.facts.text) problem = "label";
        assert.ok(data.boxes.length > 2);
      } else report(row, data);
    }
    return readPng(path);
  }
  const off = key(row);
  const s = measure(
    row,
    read(id + "-sdk"),
    read(id),
    read(off + "-sdk"),
    read(variant === "off" ? off : id + "-removed"),
    read(off),
  );
  const cell = cells.get(id) ?? "-";
  const baseline = scores.find((item) => item.id === off);
  const result =
    problem ||
    (s.edges !== 0 || s.square >= 4 * row.scale
      ? "pixels"
      : variant === "off"
        ? "baseline"
        : cell.startsWith("absent:")
          ? "not declared"
          : baseline.result !== "baseline"
            ? "off pixels"
            : s.joint <= 8
              ? "no joint effect"
              : s.joint < 0.85 * Math.max(s.native, s.drawn)
                ? "effect disagreement"
                : "shown");
  scores.push({ ...s, cell, result });
  console.log(id, result, s.edges, s.square, s.native, s.drawn, s.joint);
}
fs.writeFileSync(
  join(dir, "scores.tsv"),
  [Object.keys(scores[0]), ...scores.map((s) => Object.values(s))]
    .map((a) => a.join("\t"))
    .join("\n") + "\n",
);
