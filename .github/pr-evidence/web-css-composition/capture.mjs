// Replay the built stylesheet tested by Rust. Compare RGB only inside the static stage.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { ChromeCdp } from "../../../adapters/render-web/src/chrome.ts";

const out = resolve(process.argv[2]);
const phases = ["absent", "present", "wrong", "removed", "restored"];
const inputs = [
  "-webkit-mask-position-x",
  "-webkit-mask-position-y",
  "-webkit-perspective-origin-x",
  "-webkit-perspective-origin-y",
  "view-transition-name",
];
const rows = fs
  .readFileSync(join(out, "scan.log"), "utf8")
  .split("\n")
  .flatMap((line) => {
    const hit = line.match(/axis-input (\{.+\})$/);
    return hit ? [JSON.parse(hit[1])] : [];
  });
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

// Give the geometry a visible subject. A named element isolates the child's blend
// with the ancestor backdrop even though computed isolation itself can stay auto.
function scene(read) {
  const subject = {
    "mask-position": ".target{background:#1164ba}",
    "perspective-origin":
      "i{display:block;width:60px;height:42px;background:#1164ba;transform:translate3d(58px,23px,50px)}",
    "view-transition-name":
      "i{display:block;width:100%;height:100%;background:#1b8cc5;mix-blend-mode:multiply}",
  }[read];
  return (
    "<!doctype html><meta charset=utf-8><style>body{margin:0}main{padding:40px;width:200px;height:100px;background:#f5bc61}" +
    subject +
    "</style><style id=sheet></style><main><div class=target><i></i></div></main>"
  );
}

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

function changed(a, b) {
  assert.equal(a.width, b.width);
  assert.equal(a.height, b.height);
  assert.ok(a.width >= 280 && a.height >= 180);
  let count = 0;
  for (let y = 0; y < 180; y++) {
    for (let x = 0; x < 280; x++) {
      const k = y * a.width + x;
      if (
        [0, 1, 2].some(
          (c) => a.pixels[k * a.channels + c] !== b.pixels[k * b.channels + c],
        )
      )
        count++;
    }
  }
  return count;
}

const browser = await ChromeCdp.launch();
const failures = [];
const results = [];
try {
  for (const [w, h] of [
    [390, 844],
    [1440, 920],
  ]) {
    for (const [input, { read, entries }] of groups) {
      const page = await browser.page(w, h);
      const html = join(out, read + ".html");
      fs.writeFileSync(html, scene(read));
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
        const file = join(out, [w, input, phase].join("-") + ".png");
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
