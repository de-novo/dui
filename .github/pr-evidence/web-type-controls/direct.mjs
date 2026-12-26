// Opt-in reference measurements. This path does not use the model renderer.
import fs from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { execFileSync } from "node:child_process";
import assert from "node:assert/strict";
import { ChromeCdp } from "../../../adapters/render-web/src/chrome.ts";
import { marks } from "../../../adapters/render-gpui/scripts/picture-diff.mjs";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
const out = resolve(process.argv[2]);
assert.ok(process.env.DUI_CHROME && !fs.existsSync(out));
fs.mkdirSync(out, { recursive: true });
const version = execFileSync(process.env.DUI_CHROME, ["--version"], { encoding: "utf8" }).trim();
const fonts = ["Caps", "Boxes"];
for (const face of [...fonts, "Palette"]) {
  const file = "cell-" + face.toLowerCase() + ".ttf";
  fs.copyFileSync("adapters/render-web/fixtures/cell-fonts/" + file, join(out, file));
}
const caps = "font-variant-caps",
  synth = "font-synthesis-small-caps",
  pos = "font-synthesis-position";
const variants = [
  "small-caps",
  "all-small-caps",
  "petite-caps",
  "all-petite-caps",
  "unicase",
  "titling-caps",
  "var(--effective)",
  "normal",
];
const groups = [];
for (const face of fonts)
  for (const mode of ["auto", "none"]) {
    groups.push(
      variants.map((value, i) => [
        face,
        caps,
        value,
        `${synth}:${mode};`,
        i === 7 ? "small-caps" : "normal",
        i === 7 ? "all-small-caps" : i % 2 ? "small-caps" : "all-small-caps",
      ]),
    );
  }
groups.push([
  ...["sub", "super"].map((v) => [
    "Boxes",
    pos,
    "none",
    "font-variant-position:" + v,
    "auto",
    "auto",
  ]),
  ...["sub", "super"].map((v) => ["Boxes", "font-variant-position", v, "", "normal", "normal"]),
  ...["Caps", "Boxes"].flatMap((f) =>
    ["small-caps", "petite-caps"].map((v) => [f, synth, "none", caps + ":" + v, "auto", "auto"]),
  ),
]);
groups.push([
  ...["italic", "oblique"].flatMap((style) =>
    ["none", "oblique-only"].map((v) => [
      "Boxes",
      "font-synthesis-style",
      v,
      "font-style:" + style,
      "auto",
      "auto",
    ]),
  ),
  ["Boxes", "font-synthesis-weight", "none", "font-weight:700", "auto", "auto"],
  ["Boxes", "font-feature-settings", '"smcp" 1', "", "normal", "normal"],
  ["Caps", "font-feature-settings", '"smcp" 1', "", "normal", "normal"],
  ["Caps", "font-feature-settings", '"c2sc" 1', "", "normal", "normal"],
]);
// Identical input texts distinguish actual substitutions from aliases.
// The third frame asks for the nearest equivalent instead of the real value.
for (const mode of ["auto", "none"]) {
  groups.push(
    [
      "small-caps",
      "petite-caps",
      "all-small-caps",
      "all-petite-caps",
      "unicase",
      "titling-caps",
      "small-caps",
      "unicase",
    ].map((value, i) => [
      "Caps",
      caps,
      value,
      synth + ":" + mode + ";",
      "normal",
      [
        "petite-caps",
        "small-caps",
        "all-petite-caps",
        "all-small-caps",
        "small-caps",
        "normal",
        "normal",
        "normal",
      ][i],
    ]),
  );
}
groups.push(
  fonts.flatMap((face) =>
    ["small-caps", "all-small-caps", "petite-caps", "unicase"].map((v) => [
      face,
      caps,
      v,
      "width:104px;line-height:32px;white-space:normal",
      "normal",
      "normal",
    ]),
  ),
);
groups.push(
  fonts.flatMap((face) => [
    [face, pos, "auto", "font-variant-position:super", "none", "none"],
    [face, pos, "auto", "font-variant-position:sub", "none", "none"],
    [
      face,
      "font-feature-settings",
      '"smcp" 0',
      "font-variant-caps:small-caps",
      "normal",
      '"smcp" 1',
    ],
    [face, caps, "small-caps", "font-feature-settings:'smcp' 0", "normal", "all-small-caps"],
  ]),
);
groups.push(
  ["light", "dark", "normal", "var(--pick)"].flatMap((value) =>
    ["Palette", "Boxes"].map((face) => [
      face,
      "font-palette",
      value,
      "--pick:dark",
      value === "normal" ? "light" : "normal",
      value === "light" ? "dark" : "light",
    ]),
  ),
);
// The synthetic weight change can be real and still fit entirely in the
// edge neighborhood allowed by the ordinary picture comparison.
groups.push(
  [30, 48, 60, 64, 72, 80, 90, 96].map((size) => [
    "Boxes",
    "font-synthesis-weight",
    "none",
    "font-weight:700;line-height:96px;font-size:" + size + "px",
    "auto",
    "auto",
  ]),
);
const samples = ["Ab 1e", "aBc 5Z", "e\u0301d Zo", "ABC 42", "Plain", "Fix Qa", "AB ab", "Mix 17"];
const css =
  [...fonts, "Palette"]
    .map(
      (face) =>
        "@font-face{font-family:DuiCell" + face + ";src:url(cell-" + face.toLowerCase() + ".ttf)}",
    )
    .join("") +
  "*{box-sizing:border-box}body{margin:0;background:white;color:#14294e;font:14px Arial;--effective:small-caps}main{margin:auto;width:352px}section{height:100px;border-bottom:1px solid #dce4ed;padding:12px 0}small{float:right;color:#54677a}div{font-size:30px;line-height:48px;width:324px;white-space:nowrap}";
function changed(a, b, row) {
  let count = 0;
  for (let y = 100 * row; y < 100 * (row + 1); y++)
    for (let x = 0; x < a.width; x++) {
      const i = (y * a.width + x) * a.channels;
      if ([0, 1, 2].some((c) => a.pixels[i + c] !== b.pixels[i + c])) count++;
    }
  return count;
}
async function apply(values) {
  const elements = [...document.querySelectorAll("div")];
  elements.forEach((el, i) => {
    el.style.setProperty(values[i][1], values[i][2]);
    el.getBoundingClientRect();
  });
  await document.fonts.ready;
  await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  return {
    dpr: devicePixelRatio,
    loaded: [...document.fonts].filter((f) => f.status === "loaded").map((f) => f.family),
    cells: elements.map((el, i) => ({
      supported: CSS.supports(values[i][1], values[i][2]),
      computed: getComputedStyle(el).getPropertyValue(values[i][1]),
      height: el.getBoundingClientRect().height,
      lines: el.getBoundingClientRect().height / parseFloat(getComputedStyle(el).lineHeight),
    })),
  };
}
const measurements = [];
const chrome = await ChromeCdp.launch();
try {
  for (const [w, h] of [
    [390, 844],
    [1440, 920],
  ]) {
    const page = await chrome.page(w, h);
    for (const [group, rows] of groups.entries()) {
      const texts =
        group === 11
          ? rows.map(() => "Ab")
          : group === 8
            ? rows.map(() => "Ab cD Ef")
            : group >= 9
              ? rows.map(() => "Ab Z")
              : group >= 6
                ? ["Ab Z", "Ab Z", "Ab Z", "Ab Z", "Ab Z", "Ab Z", "ABC", "plain"]
                : samples;
      const html = join(out, group + ".html");
      fs.writeFileSync(
        html,
        '<!DOCTYPE html><meta charset="utf-8"><style>' +
          css +
          "</style><main>" +
          rows
            .map(([family, property, value, style, base], i) =>
              group === 11
                ? '<section style="padding:0;font-synthesis-weight:auto"><div style="font-family:DuiCellBoxes;' +
                  style +
                  '">' +
                  texts[i] +
                  "</div></section>"
                : '<section style="' +
                  property +
                  ":" +
                  base +
                  '"><small>' +
                  family +
                  " · " +
                  value +
                  "</small>" +
                  property +
                  '<div style="font-family:DuiCell' +
                  family +
                  ";" +
                  style +
                  '">' +
                  texts[i] +
                  "</div></section>",
            )
            .join("") +
          "</main>",
      );
      await chrome.navigate(page, pathToFileURL(html).href);
      const captures = {};
      for (const phase of ["before", "after", "contrast", "omitted"]) {
        const values = rows.map(([f, p, v, , , wrong]) => [
          f,
          p,
          phase === "after" ? v : phase === "contrast" ? wrong : "",
        ]);
        const result = await chrome.evaluate(
          page,
          "(" + apply.toString() + ")(" + JSON.stringify(values) + ")",
          true,
        );
        assert.equal(result.dpr, 1);
        for (const [face] of rows) assert.ok(result.loaded.includes("DuiCell" + face));
        const file = join(out, [w, group, phase].join("-") + ".png");
        fs.writeFileSync(file, await chrome.screenshot(page));
        const image = readPng(file);
        assert.equal(image.width, w);
        assert.equal(image.height, h);
        captures[phase] = { image, result };
      }
      assert.deepEqual(captures.before.image.pixels, captures.omitted.image.pixels);
      const changedPixels = marks(captures.before.image, captures.after.image, 24);
      const results = rows.map(([family, property, value, style, baseline, wrong], i) => ({
        w,
        h,
        group,
        family,
        property,
        value,
        style,
        baseline,
        wrong,
        text: texts[i],
        ...captures.after.result.cells[i],
        score: changedPixels
          .subarray(w * 100 * i, w * 100 * (i + 1))
          .reduce((sum, p) => sum + p, 0),
        difference: changed(captures.before.image, captures.after.image, i),
        wrongDifference: changed(captures.contrast.image, captures.after.image, i),
      }));
      console.log(w, group, results.map((x) => x.difference).join(","));
      measurements.push(...results);
    }
    await chrome.closePage(page);
  }
} finally {
  await chrome.close();
}
fs.writeFileSync(
  join(out, "measurements.json"),
  JSON.stringify({ version, measurements }, null, 2) + "\n",
);
// A change from normal does not suffice when the nearest alternative is identical.
for (const w of [390, 1440]) {
  const group = (n) => measurements.filter((m) => m.w === w && m.group === n);
  for (const n of [0, 1, 2])
    for (const row of group(n)) {
      assert.equal(row.supported, true);
      if (row.value === "titling-caps") assert.equal(row.difference, 0);
      else assert.ok(row.difference > 8 && row.wrongDifference > 8);
    }
  for (const row of group(3)) assert.equal(row.difference, 0);
  for (const row of [...group(4), ...group(5), ...group(9)]) {
    if (row.property === pos || row.value === "oblique-only") {
      assert.equal(row.supported, false);
      assert.equal(row.difference, 0);
    }
  }
  for (const n of [6, 7]) {
    const rows = group(n);
    for (const row of rows.slice(0, 4)) {
      assert.ok(row.difference > 8);
      assert.equal(row.wrongDifference, 0);
    }
    assert.equal(rows[4].wrongDifference === 0, n === 7);
    assert.equal(rows[5].difference, 0);
    assert.equal(rows[6].difference, 0);
  }
  assert.ok(group(11)[6].score > 8);
  for (const row of group(10)) {
    assert.equal(row.supported, true);
    if (row.family === "Palette") assert.ok(row.difference > 8 && row.wrongDifference > 8);
    else assert.equal(row.difference, 0);
  }
  for (const row of group(8)) assert.ok(row.difference > 8);
  assert.ok(group(8).some((row) => row.lines > 1));
}
