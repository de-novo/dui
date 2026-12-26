// Chrome receives compiled declarations, never JSON reconstructed as CSS.
import fs from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import assert from "node:assert/strict";
import { ChromeCdp } from "../../../adapters/render-web/src/chrome.ts";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
const out = resolve(process.argv[2]);
fs.mkdirSync(out);
const inputs = fs
  .readFileSync("crates/dui-expand/tests/cascade/absolute_lengths.txt", "utf8")
  .trimEnd()
  .split("\n")
  .filter((s) => s && !s.startsWith("#"))
  .flatMap((line) => {
    const [template, names] = line.split("|").map((s) => s.trim());
    return names.split(/\s+/).map((name) => ({ name, template }));
  });
const forms = [
  "24px",
  ".25in",
  ".635cm",
  "6.35mm",
  "25.4Q",
  "1.5pc",
  "2.4e1PX",
  "8px",
  "24pzz",
];
const examples = [
  "width",
  "height",
  "top",
  "left",
  "margin-left",
  "padding-top",
  "border-top-width",
  "border-radius",
  "outline-width",
  "column-gap",
  "grid-template-columns",
  "text-indent",
  "font-size",
  "letter-spacing",
  "word-spacing",
  "text-shadow",
  "box-shadow",
  "translate",
  "clip-path",
  "background-image",
];
const probes = examples.map((name) => inputs.find((e) => e.name === name));
const fixture = join(out, "index.html");
fs.writeFileSync(
  fixture,
  `<!doctype html><meta charset="utf-8"><style>
body{margin:0;background:white;color:#0c2745;font:14px/20px Arial}
main{display:grid;grid-template-columns:repeat(4,94px);width:376px;margin:0 auto}
section{height:144px;overflow:hidden}
small{display:block;height:30px;font:11px/13px Arial;overflow-wrap:anywhere}
article{position:relative;overflow:hidden;width:88px;height:106px;background:#f1f5fa}
section div{position:relative;box-sizing:content-box;width:52px;height:48px;margin:10px;background:#93c5fd;border:solid #0b5998 2px}
.grid{display:grid;grid-template-columns:14px 1fr}
.grid span{background:#0b5998}
.grid span+span{background:#38bdf8}
.outline{outline:solid #0e7690 1px}
</style><style id="sheet"></style><main></main>`,
);
const browser = await ChromeCdp.launch();
try {
  for (const [w, h] of [
    [390, 844],
    [1440, 920],
  ]) {
    const page = await browser.page(w, h);
    await browser.navigate(page, pathToFileURL(fixture).href);
    const evaluate = (fn, ...args) =>
      browser.evaluate(
        page,
        "(" + fn.toString() + ")(..." + JSON.stringify(args) + ")",
        true,
      );
    const measured = await evaluate(
      (inputs, forms) => {
        const sheet = document.querySelector("#sheet");
        const el = document.createElement("div");
        el.className = "target";
        document.body.append(el);
        const observations = [];
        for (const { name, template } of inputs) {
          const rule = (word) =>
            ".target{" + name + ":" + template.replace("@", word) + "}";
          const base =
            ".target{position:relative;display:block;border-style:solid;outline-style:solid;column-rule-style:solid;background-image:linear-gradient(red,blue);mask-image:linear-gradient(red,blue)}" +
            rule("12px");
          const value = (extra) => {
            sheet.textContent = base + extra;
            return getComputedStyle(el).getPropertyValue(name);
          };
          const before = value("");
          const records = forms.map((token) => [
            token,
            CSS.supports(name, template.replace("@", token)),
            value(rule(token)),
          ]);
          observations.push({ name, before, records, removed: value("") });
        }
        const bounds = ["padding:-1cm", "padding:2pc -1%", "margin:-.25in"].map(
          (rule) => {
            sheet.textContent = ".target{padding:1pc;margin:0;" + rule + "}";
            const style = getComputedStyle(el);
            return [
              rule,
              CSS.supports(rule),
              style.paddingTop,
              style.marginTop,
            ];
          },
        );
        el.remove();
        sheet.textContent = "";
        return { dpr: devicePixelRatio, observations, bounds };
      },
      inputs,
      forms,
    );
    assert.equal(measured.dpr, 1);
    assert.deepEqual(measured.bounds, [
      ["padding:-1cm", false, "16px", "0px"],
      ["padding:2pc -1%", false, "16px", "0px"],
      ["margin:-.25in", true, "16px", "-24px"],
    ]);
    for (const r of measured.observations)
      assert.equal(r.before, r.removed, r.name);
    fs.writeFileSync(join(out, w + ".json"), JSON.stringify(measured));
    const frames = {};
    for (const phase of [
      "before",
      "after",
      "reference",
      "wrong",
      "invalid",
      "omitted",
    ]) {
      const rects = await evaluate(
        async (probes, forms, phase) => {
          const container = document.querySelector("main");
          const rules = [];
          if (!container.children.length)
            for (const [index, { name }] of probes.entries()) {
              const cell = document.createElement("section");
              const label = document.createElement("small");
              label.textContent = name;
              const frame = document.createElement("article");
              const tile = document.createElement("div");
              tile.id = "test" + index;
              if (name === "column-gap" || name === "grid-template-columns") {
                tile.className = "grid";
                tile.innerHTML = "<span></span><span></span>";
              } else {
                tile.textContent = "A b ab";
                if (name === "outline-width") tile.className = "outline";
              }
              frame.append(tile);
              cell.append(label, frame);
              container.append(cell);
            }
          for (const [i, { name, template }] of probes.entries()) {
            const rule = (word) =>
              "#test" +
              i +
              "{" +
              name +
              ":" +
              template.replace("@", word) +
              "}";
            rules.push(rule("12px"));
            const other = {
              after: forms[1 + (i % 6)],
              reference: "24px",
              wrong: "8px",
              invalid: "24pzz",
            }[phase];
            if (other) rules.push(rule(other));
          }
          document.querySelector("#sheet").textContent = rules.join("\n");
          await document.fonts.ready;
          await new Promise((done) =>
            requestAnimationFrame(() => requestAnimationFrame(done)),
          );
          return [...document.querySelectorAll("article")].map((el) => {
            let { x, y, width, height } = el.getBoundingClientRect();
            return { x, y, width, height };
          });
        },
        probes,
        forms,
        phase,
      );
      const file = join(out, w + "-" + phase + ".png");
      fs.writeFileSync(file, await browser.screenshot(page));
      frames[phase] = readPng(file);
      if (phase === "before") frames.rects = rects;
      else assert.deepEqual(rects, frames.rects);
    }
    const counts = frames.rects.map(({ x, y, width, height }, i) => {
      assert.ok(x >= 0 && y >= 0 && x + width <= w && y + height <= h);
      function delta(a, b) {
        let n = 0;
        for (let yy = y; yy < y + height; yy++)
          for (let xx = x; xx < x + width; xx++) {
            const pos = yy * w + xx;
            if (
              [0, 1, 2].some(
                (c) =>
                  a.pixels[pos * a.channels + c] !==
                  b.pixels[pos * b.channels + c],
              )
            )
              n++;
          }
        return n;
      }
      return [
        w,
        examples[i],
        forms[1 + (i % 6)],
        delta(frames.after, frames.reference),
        delta(frames.after, frames.before),
        delta(frames.after, frames.wrong),
        delta(frames.invalid, frames.before),
        delta(frames.omitted, frames.before),
      ];
    });
    fs.writeFileSync(
      join(out, w + ".tsv"),
      counts.map((r) => r.join("\t")).join("\n") + "\n",
    );
    for (const [
      ,
      ,
      token,
      equivalent,
      removed,
      wrong,
      invalid,
      restored,
    ] of counts) {
      assert.equal(equivalent + invalid + restored, 0, token);
      assert.ok(removed > 8 && wrong > 8, token);
    }
    await browser.closePage(page);
  }
} finally {
  await browser.close();
}
