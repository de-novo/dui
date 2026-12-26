import fs from "node:fs";
import { pathToFileURL } from "node:url";
import path from "node:path";
import assert from "node:assert/strict";

const tools = pathToFileURL(path.resolve("adapters/render-gpui/scripts") + "/");
const { readPng } = await import(new URL("png.mjs", tools));
const { marks, exactMarks } = await import(new URL("picture-diff.mjs", tools));
const root = process.argv[2];
const json = (f) => JSON.parse(fs.readFileSync(f));
const cases = json(root + "/cases.json");
const count = (a) => {
  let n = 0;
  for (const flag of a) n += flag;
  return n;
};
const reports = [],
  lines = [],
  winners = [];
function rgb(a, b) {
  assert.deepEqual([a.width, a.height], [b.width, b.height]);
  let pixels = 0,
    abs = 0;
  for (let j = 0; j < a.width * a.height; j++) {
    let n = 0;
    for (let k = 0; k < 3; k++)
      n += Math.abs(a.pixels[j * a.channels + k] - b.pixels[j * b.channels + k]);
    if (n) pixels++;
    abs += n;
  }
  return [pixels, abs];
}
function properties(element, found) {
  if (typeof element !== "object" || !element) return;
  if (Array.isArray(element.style))
    for (const item of element.style) {
      if (
        ["textAutospace", "textSpacingTrim", "textBoxEdge", "textBoxTrim"].includes(item.property)
      )
        found.add(item.property + "=" + item.value.value);
    }
  for (const child of element.children ?? []) properties(child, found);
}
for (const [w, h] of [
  [390, 844],
  [1440, 920],
]) {
  const dir = root + "/" + w;
  for (const { name, declaration } of cases) {
    const file = (stage) => dir + "/" + stage + "/" + name + ".png";
    const model = json(dir + "/models/" + name + ".json");
    const found = new Set();
    for (const component of model.components) properties(component.root, found);
    winners.push([w, name, declaration, [...found].join("|")]);
    const chrome = readPng(file("original"));
    assert.deepEqual([chrome.width, chrome.height], [w, h]);
    const computed = json(dir + "/original/" + name + ".json");
    const unchanged = fs.readFileSync(file("before")).equals(fs.readFileSync(file("after")));
    const changed = unchanged ? 0 : rgb(readPng(file("before")), readPng(file("after")))[0];
    for (const stage of ["before", "after"]) {
      const img = readPng(file(stage));
      const report = json(file(stage) + ".json");
      assert(!report.error);
      const blocks = report.boxes.filter((b) => b.tag === "p").sort((a, b) => a.y - b.y);
      assert.equal(blocks.length, computed.length, name);
      const issues = [...report.unresolved, ...report.unrenderable].map(
        (x) => x.property || x.reason,
      );
      reports.push([
        w,
        name,
        stage,
        ...rgb(img, chrome),
        count(exactMarks(img, chrome, 2)),
        count(marks(img, chrome, 24)),
        changed,
        unchanged,
        issues.join("|"),
        blocks.length,
        computed.length,
      ]);
      for (const [i, c] of computed.entries()) {
        const b = blocks[i];
        const fragments = b?.textLines ?? [];
        const spans = new Map();
        for (const part of fragments) {
          const line = spans.get(part.line) ?? {
            width: 0,
            text: "",
            left: Infinity,
            right: -Infinity,
          };
          line.width += part.width;
          line.left = Math.min(line.left, part.x);
          line.right = Math.max(line.right, part.x + part.width);
          line.text += part.text;
          spans.set(part.line, line);
        }
        const measured = [...spans.values()];
        lines.push([
          w,
          name,
          stage,
          i,
          c.autospace,
          c.trim,
          c.edge,
          c.text,
          c.box[3],
          b?.height,
          c.ranges.map((r) => r[2]).join(","),
          measured.map((t) => t.width).join(","),
          measured.map((t) => t.right - t.left).join(","),
          measured.map((t) => t.text).join("|"),
        ]);
      }
    }
  }
}
function save(name, header, rows) {
  fs.writeFileSync(
    root + "/" + name + ".tsv",
    [
      header.replaceAll(" ", "\t"),
      ...rows.map((r) => r.map((v) => (v === "" ? "-" : v)).join("\t")),
    ].join("\n") + "\n",
  );
}
save(
  "screens",
  "width case stage rawPixels absoluteRGB exact2 marks24 changedPixels samePNG issues paragraphs chromeParagraphs",
  reports,
);
save(
  "lines",
  "width case stage row autospace trim edge original chromeHeight height chromeRanges lineWidths extents visible",
  lines,
);
save("values", "width case css model", winners);
console.log("Comparison count", reports.length);
for (const r of reports.filter((r) => !r[8])) console.log(r.slice(0, 9).join(" "));

// Compare each value with its control inside each renderer.
const rows = ["width\tcase\tcontrol\toriginal\tbefore\tafter"];
for (const w of [390, 1440]) {
  const p = (stage, id) => readPng(root + "/" + w + "/" + stage + "/" + id + ".png");
  for (const { name } of cases) {
    const [group, key] = name.split("-");
    if (!key || key === "omitted") continue;
    const controls = ["omitted"];
    if (key === "normal" && group !== "trim") controls.push("off");
    if (group === "trim" && key !== "all") controls.push("all");
    if (group === "edge" && key !== "text") controls.push("text");
    for (const id of controls) {
      const control = group + "-" + id;
      rows.push(
        [
          w,
          name,
          control,
          ...["original", "before", "after"].map((k) => rgb(p(k, name), p(k, control))[0]),
        ].join("\t"),
      );
    }
  }
}
fs.writeFileSync(root + "/effects.tsv", rows.join("\n") + "\n");

// Retain rejected declarations as well as measured values.
const { tests } = json(root + "/syntax/probe.json");
save(
  "support",
  "property value CSS.supports computed",
  tests.map((t) => [t.prop, t.value || "(omitted)", t.value ? t.ok : "-", t.actual]),
);
const omitted = new Map(tests.filter((t) => !t.value).map((t) => [t.prop, t.widths]));
save(
  "measurements",
  "property value text width differenceFromOmitted",
  tests.flatMap((t) =>
    Object.entries(t.widths ?? {}).map(([text, width]) => [
      t.prop,
      t.value || "(omitted)",
      text.replaceAll("\n", "\\n"),
      width,
      width - omitted.get(t.prop)[text],
    ]),
  ),
);
