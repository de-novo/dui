// Explicit verification only. Draw the CSS property in installed Chrome without
// invoking either adapter's style serializer or relying on parser acceptance.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { execFileSync } from "node:child_process";
import { ChromeCdp } from "../../../adapters/render-web/src/chrome.ts";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
const out = resolve(process.argv[2]);
assert.ok(process.env.DUI_CHROME && !fs.existsSync(out));
fs.mkdirSync(out, { recursive: true });
const version = execFileSync(process.env.DUI_CHROME, ["--version"], { encoding: "utf8" }).trim();
const rows = [
  ["Start", "28px 0px", 28, 0],
  ["End", "0px 28px", 0, 28],
  ["Extension", "-15px -13px", -15, -13],
  ["Font units", "1em 0.5em", 28, 14],
  ["Percentages", "30% 20%", 0.3, 0.2],
  ["Right to left", "10px 19px", 19, 10, "direction:rtl;unicode-bidi:bidi-override"],
  ["Overline", "0px 22px", 0, 22, "text-decoration-line:overline"],
  ["Automatic", "auto", 2, 2],
  ["Bounded", "clamp(4px, 18px, 25px) 7px", 18, 7],
];
const html = join(out, "edges.html");
const styles = `*{box-sizing:border-box}body{margin:0;color:#153653;background:#fff;font:14px Arial}main{width:340px;margin:12px auto}section{height:90px;border-bottom:1px solid #e2e9f0;padding:8px 0}small{float:right;font:12px monospace;color:#355b7b}div{margin-left:34px;width:max-content;font:28px/52px Arial;text-decoration:underline solid #c00000 4px;text-decoration-skip-ink:none;text-underline-offset:6px}`;
fs.writeFileSync(
  html,
  '<!DOCTYPE html><meta charset="utf-8"><style>' +
    styles +
    "</style><main>" +
    rows
      .map(
        ([name, value, , , extra]) =>
          "<section><small>" +
          value +
          "</small>" +
          name +
          '<div style="' +
          (extra ?? "") +
          '">Morning light</div></section>',
      )
      .join("") +
    "</main>",
);
function measure(image, index) {
  const marks = [];
  for (let y = 12 + 90 * index; y < 12 + 90 * (index + 1); y++) {
    const ink = [];
    for (let x = 0; x < image.width; x++) {
      const pos = (y * image.width + x) * image.channels;
      const red = image.pixels[pos] - image.pixels[pos + 1];
      if (red > 0) ink.push([x, red]);
    }
    if (ink.length > 8) {
      const [[first, v]] = ink,
        [last, w] = ink.at(-1);
      assert.equal(last - first + 1, ink.length);
      marks.push([first + 1 - v / 192, last + w / 192, y]);
    }
  }
  assert.equal(marks.length, 4);
  return marks[0];
}
function counts(before, after, i) {
  let changed = 0;
  for (let y = 12 + 90 * i; y < 12 + 90 * (i + 1); y++)
    for (let x = 0; x < before.width; x++) {
      const k = (y * before.width + x) * before.channels;
      if ([0, 1, 2].some((c) => before.pixels[k + c] !== after.pixels[k + c])) changed++;
    }
  return changed;
}
const chrome = await ChromeCdp.launch();
const results = [];
try {
  for (const [width, height] of [
    [390, 844],
    [1440, 920],
  ]) {
    const page = await chrome.page(width, height);
    await chrome.navigate(page, pathToFileURL(html).href);
    const frames = [];
    for (const phase of ["before", "after", "omitted"]) {
      const inputs = rows.map((r) => (phase === "after" ? r[1] : ""));
      const observe = async (values) => {
        const nodes = Array.from(document.querySelectorAll("div"));
        nodes.forEach((node, i) => node.style.setProperty("text-decoration-inset", values[i]));
        await document.fonts.ready;
        await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
        return nodes.map((n) => ({
          width: n.getBoundingClientRect().width,
          computed: getComputedStyle(n).getPropertyValue("text-decoration-inset"),
        }));
      };
      const observed = await chrome.evaluate(
        page,
        "(" + observe.toString() + ")(" + JSON.stringify(inputs) + ")",
        true,
      );
      const file = join(out, width + "-" + phase + ".png");
      fs.writeFileSync(file, await chrome.screenshot(page));
      const image = readPng(file);
      assert.equal(image.width, width);
      assert.equal(image.height, height);
      frames.push({ image, observed });
    }
    await chrome.closePage(page);
    const [before, after, reset] = frames;
    assert.deepEqual(reset.image.pixels, before.image.pixels);
    assert.deepEqual(reset.observed, before.observed);
    for (const [i, [name, css, left, right]] of rows.entries()) {
      const full = measure(before.image, i),
        short = measure(after.image, i);
      const basis = css.includes("%") ? before.observed[i].width : 1;
      assert.equal(before.observed[i].width, after.observed[i].width);
      const changed = counts(before.image, after.image, i);
      const shifts = [short[0] - full[0], full[1] - short[1]];
      const expected = [left * basis, right * basis];
      results.push({
        width,
        height,
        name,
        css,
        full,
        short,
        shifts,
        expected,
        changed,
        computed: after.observed[i].computed,
      });
      console.log(
        width,
        name,
        changed,
        shifts.map((x) => x.toFixed(3)),
        expected,
      );
      assert.equal(full[2], short[2]);
      assert.ok(changed > 8);
      // Layout units round to 1/64 px. Each edge sample also has 8-bit alpha.
      assert.ok(
        shifts.every((n, j) => Math.abs(n - expected[j]) < 1 / 64 + 2 / 192),
        name,
      );
    }
  }
} finally {
  await chrome.close();
}
fs.writeFileSync(
  join(out, "measurements.json"),
  JSON.stringify({ version, results }, null, 2) + "\n",
);
