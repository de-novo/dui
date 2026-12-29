import assert from "node:assert/strict";
import fs from "node:fs";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { marks, exactMarks } from "../../../adapters/render-gpui/scripts/picture-diff.mjs";
const out = process.argv[2];
const json = (f) => JSON.parse(fs.readFileSync(f));
const count = (mask) => mask.reduce((n, v) => n + v, 0);
const raw = (a, b) => count(exactMarks(a, b, 0));
const nearby = (a, b) => count(marks(a, b, 24));
const { manifest } = json(out + "/cases.json");
const screens = [],
  web = [],
  native = [];
function save(file, header, rows) {
  fs.writeFileSync(
    out + "/" + file + ".tsv",
    [header.replaceAll(" ", "\t"), ...rows.map((r) => r.map((x) => x ?? "-").join("\t"))].join(
      "\n",
    ) + "\n",
  );
}
function band(image, top, height) {
  const stride = image.width * image.channels;
  return { ...image, height, pixels: image.pixels.subarray(top * stride, (top + height) * stride) };
}
function paragraphs(node) {
  return [...(node.tag === "p" ? [node] : []), ...(node.children ?? []).flatMap(paragraphs)];
}
function prop(p, key) {
  return p.style?.findLast((s) => s.property === key)?.value?.value;
}
for (const width of [390, 1440]) {
  const dir = out + "/" + width;
  for (const { name } of manifest) {
    const original = dir + "/original/" + name;
    const gp = dir + "/gpui/" + name + ".png";
    const chrome = readPng(original + ".png"),
      paint = readPng(gp);
    const removed = ["Weight", "Style"].map((which) =>
      readPng(dir + "/gpui/" + name + "-without-" + which + ".png"),
    );
    const { rows, fonts, supports } = json(original + ".json"),
      report = json(gp + ".json");
    const model = json(dir + "/models/" + name + ".json");
    const blocks = report.boxes.filter((b) => b.tag === "p").sort((a, b) => a.y - b.y);
    const ps = paragraphs(model.components[0].root);
    assert.equal(rows.length, blocks.length, name);
    assert.equal(ps.length, blocks.length, name);
    const issues = [
      ...new Set([...report.unresolved, ...report.unrenderable].map((x) => x.property)),
    ];
    screens.push([
      width,
      name,
      raw(chrome, paint),
      nearby(chrome, paint),
      fonts
        .filter((f) => f[3] === "loaded")
        .map((f) => f.slice(0, 3).join("/"))
        .join("|"),
      supports.at(-1)[1],
      issues.join("|") || "-",
    ]);
    for (const [i, r] of rows.entries()) {
      const b = blocks[i],
        p = ps[i];
      const a = band(chrome, r.y, 64),
        d = band(paint, r.y, 64);
      const ref = rows[i < 3 ? 0 : 3].y;
      const fragments = b.textLines ?? [];
      const font = fragments[0]?.style.font;
      web.push([
        width,
        name,
        r.name,
        r.style,
        r.weight,
        r.synthesisWeight,
        r.synthesisStyle,
        prop(p, "fontStyle"),
        prop(p, "fontWeight"),
        prop(p, "fontSynthesisWeight"),
        prop(p, "fontSynthesisStyle"),
        font?.synthesis?.weight ?? true,
        font?.synthesis?.style ?? true,
        r.y,
        b.y,
        r.width,
        fragments.reduce((sum, t) => sum + t.width, 0),
        raw(a, d),
        nearby(a, d),
        raw(a, band(chrome, ref, 64)),
        raw(d, band(paint, ref, 64)),
        ...removed.flatMap((img) => [raw(d, band(img, r.y, 64)), nearby(d, band(img, r.y, 64))]),
      ]);
    }
  }
}
save("screens", "width page raw marks24 loaded obliqueOnly issues", screens);
save(
  "rows",
  "width page control cssStyle cssWeight chromeWeight chromeStyle fontStyle fontWeight modelWeight modelStyle layoutWeight layoutStyle chromeY gpuiY chromeWidth gpuiWidth raw marks24 chromeEffect gpuiEffect dropWeight dropWeightMarks24 dropStyle dropStyleMarks24",
  web,
);
// The Android SDK frames start at the origin of a 411×891 device. Use the exact
// capture extent for Chrome-independent raw counts, as the host comparison does.
function sdkFrame(image, { width, height }) {
  const { channels } = image;
  assert(image.width >= width && image.height >= height);
  const pixels = Buffer.alloc(width * height * channels);
  for (let y = 0; y < height; y++) {
    const offset = y * image.width * channels;
    pixels.set(image.pixels.subarray(offset, offset + width * channels), y * width * channels);
  }
  return { pixels, channels, width, height };
}
for (const scale of [1, 2]) {
  const dir = out + "/compose-" + scale;
  assert(fs.existsSync(dir + ".json"));
  const compared = json(dir + ".json");
  for (const row of compared) {
    const name = row.id + "-" + row.scene;
    const a = readPng(dir + "/original/" + name + ".png");
    const d = readPng(dir + "/dui/" + name + ".png");
    const metrics = json(dir + "/dui/" + name + ".png.json").texts;
    const extra = [390, 1440].map((w) => sdkFrame(readPng(dir + "/" + w + "-" + name + ".png"), a));
    const plain = "style.font_synthesis_none-" + row.scene + ".png";
    const originalNone = readPng(dir + "/original/" + plain);
    const paintedNone = readPng(dir + "/dui/" + plain);
    for (const file of fs
      .readdirSync(dir + "/remove")
      .filter((f) => f.startsWith(name + "-") && f.endsWith(".png"))) {
      const cell = file.slice(name.length + 1, -4);
      const omitted = readPng(dir + "/remove/" + file);
      native.push([
        scale,
        row.id,
        row.scene,
        cell,
        row.verdict,
        raw(a, sdkFrame(d, a)),
        nearby(a, sdkFrame(d, a)),
        raw(d, omitted),
        nearby(d, omitted),
        metrics.map((t) => t.width).join("|"),
        raw(a, originalNone),
        raw(d, paintedNone),
        ...extra.flatMap((img) => [raw(a, img), raw(sdkFrame(d, a), img)]),
      ]);
    }
  }
}
save(
  "native",
  "scale case scene cell verdict raw marks24 removal removalMarks24 lineWidth originalVsNone gpuiVsNone raw390 extentDelta390 raw1440 extentDelta1440",
  native,
);
