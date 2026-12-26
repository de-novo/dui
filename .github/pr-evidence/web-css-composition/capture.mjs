// Replay the built stylesheet tested by Rust. Compare RGB only inside the static stage.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { ChromeCdp } from "../../../adapters/render-web/src/chrome.ts";
import {
  differences,
  inputs,
  phases,
  picture,
  records,
  sizes,
} from "./proof.mjs";

const out = resolve(process.argv[2]);
const rows = records(out, "scan.log", "axis-input");
assert.equal(rows.length, inputs.length * phases.length);
const groups = new Map();
for (const input of inputs) {
  const pair = input.includes("mask") ? "mask-position" : "perspective-origin";
  const read = input === "view-transition-name" ? input : pair;
  const entries = rows.filter((r) => r.input === input);
  assert.deepEqual(
    entries.map((r) => r.phase),
    phases,
  );
  const [absent, present, wrong, removed, restored] = entries;
  const values = (row) => row.style.map((d) => [d.property, d.value]);
  assert.deepEqual(values(absent), values(removed), input);
  assert.deepEqual(values(present), values(restored), input);
  assert.notDeepEqual(values(present), values(wrong), input);
  assert.notDeepEqual(values(present), values(absent), input);
  assert.equal(present.css, restored.css);
  assert.equal(absent.css, removed.css);
  groups.set(input, { read, entries });
}

// Preserve the real expanded declarations and their source spans in the drawing input.
fs.mkdirSync(join(out, "models"));
for (const row of rows) {
  const { input, phase, model, css, style } = row;
  const target = model.components[0].root.children[0];
  const properties = [
    "maskLayers",
    "perspectiveOriginX",
    "perspectiveOriginY",
    "isolation",
  ];
  assert.deepEqual(
    target.style.filter((d) => properties.includes(d.property)),
    style,
    input,
  );
  const sheet = model.files.find((f) => f.path === "styles/app.css");
  assert.equal(sheet.sha256, createHash("sha256").update(css).digest("hex"));
  fs.writeFileSync(
    join(out, "models", input + "-" + phase + ".json"),
    JSON.stringify(model) + "\n",
  );
}

const scene =
  "<!doctype html><meta charset=utf-8><style>body{margin:0}</style><style id=sheet></style>" +
  "<main class=stage><div class=target><div class=probe></div></div></main>";

async function render(css, input, read) {
  document.querySelector("#sheet").textContent = css;
  await new Promise((done) =>
    requestAnimationFrame(() => requestAnimationFrame(done)),
  );
  const style = getComputedStyle(document.querySelector(".target"));
  return {
    accepts: CSS.supports(
      input,
      input === "view-transition-name" ? "Hero" : "10px",
    ),
    value: style.getPropertyValue(read),
  };
}

const changed = (a, b) => differences(a, b, 280, 180).rgb;

const browser = await ChromeCdp.launch();
const failures = [];
const results = [];
try {
  for (const [w, h] of sizes) {
    for (const [input, { read, entries }] of groups) {
      const page = await browser.page(w, h);
      const html = join(out, read + ".html");
      fs.writeFileSync(html, scene);
      await browser.navigate(page, pathToFileURL(html).href);
      const frames = {};
      const observations = [];
      for (const { css, phase, expected, style } of entries) {
        const args = [css, input, read]
          .map((arg) => JSON.stringify(arg))
          .join(",");
        const actual = await browser.evaluate(
          page,
          "(" + render.toString() + ")(" + args + ")",
          true,
        );
        observations.push({ phase, expected, actual, style });
        if (!actual.accepts || actual.value !== expected)
          failures.push({ w, input, phase, actual, expected });
        const file = picture(out, w, input, phase, "source");
        fs.writeFileSync(file, await browser.screenshot(page));
        frames[phase] = readPng(file);
        assert.equal(frames[phase].width, w);
        assert.equal(frames[phase].height, h);
      }
      await browser.closePage(page);
      const rgb = {
        absent: changed(frames.present, frames.absent),
        wrong: changed(frames.present, frames.wrong),
        removed: changed(frames.absent, frames.removed),
        restored: changed(frames.present, frames.restored),
      };
      results.push({ w, h, input, read, observations, rgb });
      if (!rgb.absent || !rgb.wrong || rgb.removed || rgb.restored)
        failures.push({ w, input, rgb });
    }
  }
} finally {
  await browser.close();
  fs.writeFileSync(
    join(out, "results.json"),
    JSON.stringify({ results, failures }, null, 2) + "\n",
  );
}
console.table(results.map(({ w, input, rgb }) => ({ w, input, ...rgb })));
assert.deepEqual(failures, []);
