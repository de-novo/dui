// Load the exact compiled sheet that went to expand. Never rebuild CSS from its winners.
import fs from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { createHash } from "node:crypto";
import assert from "node:assert/strict";
import { ChromeCdp } from "../../../adapters/render-web/src/chrome.ts";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
const out = resolve(process.argv[2]);
const inputs = fs
  .readFileSync(join(out, "scan.log"), "utf8")
  .split("\n")
  .flatMap((line) => {
    const m = line.match(/input (\{.+\})$/);
    return m ? [JSON.parse(m[1])] : [];
  });
const phases = ["before", "after", "wrong", "removed", "restored"];
const pick = (phase) => inputs.filter((x) => x.phase === phase);
assert.equal(inputs.length, 90);
const models = join(out, "models");
fs.mkdirSync(models);
const fixture = JSON.parse(
  fs.readFileSync(
    "adapters/render-web/fixtures/pictures/style.hyphenation.json",
  ),
).models["style.hyphenationLimits--auto"];
const scrollers = JSON.parse(
  fs.readFileSync("adapters/render-web/fixtures/cell-sets/style.scroll.json"),
).cells;
function scrollModel(row) {
  // Adopt the verified scene geometry and replace its example and contrast
  // declarations with both physical sides from the same computed shorthand.
  const model = structuredClone(
    scrollers["style." + row.model + "=length:px"].model,
  );
  const family = row.model.startsWith("scrollMargin")
    ? "scrollMargin"
    : "scrollPadding";
  const sides = row.style.filter((d) => d.property.startsWith(family));
  assert.equal(sides.length, 2, row.id);
  const port = model.components[0].root.children[0];
  const target =
    family === "scrollMargin"
      ? port.children[0].children.at(-1).children[0]
      : port;
  assert.ok(target.style.some((d) => d.property === row.model));
  target.style = [
    ...target.style.filter((d) => !d.property.startsWith(family)),
    ...sides,
  ];
  return model;
}
function content(id) {
  if (id === "clamp")
    return "First second third fourth fifth sixth seventh eighth ninth tenth";
  if (["nowrap", "wrap", "pre"].includes(id))
    return "One two three four five six";
  return "A     B\nC     D    E";
}
for (const row of inputs) {
  row.text = content(row.id);
  if (["removed", "restored"].includes(row.phase)) continue;
  const scroll = row.model.startsWith("scroll");
  const model = scroll ? scrollModel(row) : structuredClone(fixture);
  model.files.push({
    path: "styles/app.css",
    language: "css",
    sha256: createHash("sha256").update(row.css).digest("hex"),
  });
  if (!scroll) {
    const el = model.components[0].root.children[0];
    el.style = [
      ...el.style.filter((d) => d.property === "background"),
      ...row.style,
    ];
    el.children[0].parts[0].value = row.text;
  }
  fs.writeFileSync(
    join(models, row.id + "-" + row.phase + ".json"),
    JSON.stringify(model),
  );
}

async function render(rows) {
  document.body.replaceChildren();
  const states = [];
  for (const row of rows) {
    const tile = document.createElement("article");
    document.body.append(tile);
    const root = tile.attachShadow({ mode: "open" });
    const sheet = document.createElement("style");
    sheet.textContent =
      "main{width:100%;height:96px;overflow:hidden;background:#eef3fa}.target{color:#0d3963;background:#accffb}.probe{height:40px;width:36px;position:absolute;background:#0f6098;top:200px;left:200px}.track{width:560px;height:560px;position:relative}" +
      row.css;
    const title = document.createElement("div");
    title.textContent = row.id;
    const main = document.createElement("main"),
      el = document.createElement("div");
    el.className = "target";
    main.append(el);
    root.append(sheet, title, main);
    const pad = row.input.startsWith("scroll-padding"),
      scroll = row.input.startsWith("scroll-");
    let target = el,
      port = main;
    if (scroll) {
      if (pad) {
        port = el;
        target = document.createElement("div");
        el.style.cssText = "height:96px;overflow:hidden;background:#eef3fa";
      }
      target.classList.add("probe");
      const track = document.createElement("div");
      track.className = "track";
      track.append(target);
      port.replaceChildren(track);
      const end = ["margin-bottom", "padding-auto"].includes(row.id);
      target.scrollIntoView({
        block: end ? "end" : "start",
        inline: "start",
        container: "nearest",
      });
    } else el.textContent = row.text;
    const { x, y, width, height } = tile.getBoundingClientRect();
    const value = getComputedStyle(el).getPropertyValue(row.physical);
    states.push({
      id: row.id,
      value,
      x,
      y,
      width,
      height,
      scrollLeft: port.scrollLeft,
      scrollTop: port.scrollTop,
      heightPx: el.offsetHeight,
    });
  }
  await document.fonts.ready;
  await new Promise((done) =>
    requestAnimationFrame(() => requestAnimationFrame(done)),
  );
  return states;
}
function pixels(a, b, { x, y, width, height }) {
  let count = 0;
  for (let j = y; j < y + height; j++)
    for (let i = x; i < x + width; i++) {
      const k = j * a.width + i;
      if (
        [0, 1, 2].some(
          (c) => a.pixels[k * a.channels + c] !== b.pixels[k * b.channels + c],
        )
      )
        count++;
    }
  return count;
}
const browser = await ChromeCdp.launch();
const effects = [
  [
    "width",
    "id",
    "css",
    "read",
    "before",
    "after",
    "wrong",
    "removed_rgb",
    "wrong_rgb",
    "restored_rgb",
    "reason",
  ],
];
const faults = [];
try {
  for (const [w, h] of [
    [390, 844],
    [1440, 920],
  ]) {
    const html = join(out, w + ".html");
    fs.writeFileSync(
      html,
      "<!doctype html><meta charset=utf-8><style>body{margin:0;display:grid;grid-template-columns:repeat(" +
        (w === 390 ? 3 : 6) +
        ",1fr);background:white;font:12px/24px Arial;color:#102948}article{height:132px;padding:0 4px;overflow:hidden}</style>",
    );
    const page = await browser.page(w, h);
    await browser.navigate(page, pathToFileURL(html).href);
    const frames = {},
      states = {};
    for (const phase of phases) {
      const rows = pick(phase);
      states[phase] = await browser.evaluate(
        page,
        "(" + render.toString() + ")(" + JSON.stringify(rows) + ")",
        true,
      );
      const name = join(out, w + "-" + phase + ".png");
      fs.writeFileSync(name, await browser.screenshot(page));
      frames[phase] = readPng(name);
      assert.equal(frames[phase].width, w);
      assert.equal(frames[phase].height, h);
      for (const [i, r] of states[phase].entries()) {
        if (r.value !== rows[i].expected)
          faults.push([w, phase, r.id, r.value, rows[i].expected]);
      }
    }
    fs.writeFileSync(join(out, w + ".json"), JSON.stringify(states));
    await browser.closePage(page);
    for (const [i, row] of pick("after").entries()) {
      const tile = states.after[i];
      assert.ok(
        tile.x >= 0 &&
          tile.y >= 0 &&
          tile.x + tile.width <= w &&
          tile.y + tile.height <= h,
      );
      const delta = (a, b) => pixels(frames[a], frames[b], tile);
      const removed = delta("after", "removed"),
        wrong = delta("after", "wrong"),
        restored = delta("after", "restored");
      assert.equal(delta("before", "removed"), 0, row.id);
      assert.equal(restored, 0, row.id);
      assert.ok(removed > 0 && wrong > 0, row.id);
      const reason = removed && wrong ? "-" : "computed only";
      effects.push([
        w,
        row.id,
        row.input,
        row.physical,
        states.before[i].value,
        tile.value,
        states.wrong[i].value,
        removed,
        wrong,
        restored,
        reason,
      ]);
    }
  }
} finally {
  await browser.close();
}
fs.writeFileSync(
  join(out, "effects.tsv"),
  effects.map((r) => r.join("\t")).join("\n") + "\n",
);
assert.deepEqual(faults, []);
