// Keep partial measurements even if one side fails or declines to draw.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import {
  differences,
  inputs,
  phases,
  picture,
  sides,
  sizes,
} from "./proof.mjs";

const out = resolve(process.argv[2]);
const failures = [];
const rows = [];
const effects = [];
const controls = [
  ["present", "absent", true],
  ["present", "wrong", true],
  ["present", "removed", true],
  ["absent", "removed", false],
  ["present", "restored", false],
];
function load(context, read) {
  try {
    return read();
  } catch (error) {
    failures.push({ ...context, error: String(error) });
    return null;
  }
}
function count(a, b, stage = false) {
  if (!a || !b) return null;
  return stage ? differences(a, b, 280, 180) : differences(a, b);
}

for (const [w, h] of sizes) {
  const report = load({ w }, () => {
    const items = JSON.parse(
      fs.readFileSync(join(out, w + ".json.gpui"), "utf8"),
    );
    assert.equal(items.length, inputs.length * phases.length);
    return new Map(items.map((item) => [item.name, item]));
  });
  for (const input of inputs) {
    const frames = {};
    for (const phase of phases) {
      const id = { w, input, phase };
      const frame = (frames[phase] = {});
      for (const side of sides) {
        frame[side] = load({ ...id, side }, () => {
          const image = readPng(picture(out, w, input, phase, side));
          assert.deepEqual([image.width, image.height], [w, h]);
          return image;
        });
      }
      const item = report?.get(input + "-" + phase + ".json");
      const paired = count(frame.dui, frame.chrome);
      const row = {
        ...id,
        ordinary: item?.pixels ?? null,
        paired,
        sourceWeb: count(frame.source, frame.chrome, true),
        sourceGpui: count(frame.source, frame.dui, true),
        diagnostics: [...(item?.reported ?? []), ...(item?.undrawn ?? [])],
      };
      rows.push(row);
      if (
        !item ||
        item.pixels !== 0 ||
        !item.equal ||
        row.diagnostics.length ||
        paired?.rgb !== 0
      )
        failures.push({
          ...id,
          reason: "model pictures differ or lack a clean report",
          item,
          paired,
        });
    }
    for (const side of sides) {
      for (const [left, right, change] of controls) {
        const a = frames[left][side],
          b = frames[right][side];
        const stage = count(a, b, true);
        const full = count(a, b);
        const effect = { w, input, side, left, right, stage, full };
        effects.push(effect);
        if (!stage || (change ? stage.rgb === 0 : full.rgb !== 0))
          failures.push({
            ...effect,
            reason: change ? "missing effect in stage" : "unstable replay",
          });
      }
    }
  }
}

function table(name, header, data) {
  const lines = [header, ...data].map((row) =>
    row.map((x) => x ?? "missing").join("\t"),
  );
  fs.writeFileSync(join(out, name + ".tsv"), lines.join("\n") + "\n");
}
table(
  "gpui",
  [
    "width",
    "input",
    "phase",
    "ordinary",
    "paired_rgb",
    "paired_gt2",
    "source_web_rgb",
    "source_gpui_rgb",
    "diagnostics",
  ],
  rows.map((r) => [
    r.w,
    r.input,
    r.phase,
    r.ordinary,
    r.paired?.rgb,
    r.paired?.gt2,
    r.sourceWeb?.rgb,
    r.sourceGpui?.rgb,
    JSON.stringify(r.diagnostics),
  ]),
);
table(
  "effects",
  [
    "width",
    "input",
    "side",
    "left",
    "right",
    "stage_rgb",
    "stage_gt2",
    "full_rgb",
    "full_gt2",
  ],
  effects.map((r) => [
    r.w,
    r.input,
    r.side,
    r.left,
    r.right,
    r.stage?.rgb,
    r.stage?.gt2,
    r.full?.rgb,
    r.full?.gt2,
  ]),
);
fs.writeFileSync(
  join(out, "comparison.json"),
  JSON.stringify({ rows, effects, failures }, null, 2) + "\n",
);
console.log(
  rows.length,
  "picture pairs,",
  effects.length,
  "control comparisons,",
  failures.length,
  "failures",
);
assert.equal(
  failures.length,
  0,
  "See comparison.json and the raw renderer reports",
);
