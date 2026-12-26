import assert from "node:assert/strict";
import fs from "node:fs";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { marks, exactMarks } from "../../../adapters/render-gpui/scripts/picture-diff.mjs";

const out = process.argv[2];
const read = (file) => JSON.parse(fs.readFileSync(file));
const groups = read(out + "/groups.json");
const records = [];
const sections = (node) => [
  ...(node.tag === "section" ? [node] : []),
  ...(node.children ?? []).flatMap(sections),
];
const prop = (node, property) => node.style?.findLast((s) => s.property === property)?.value?.value;
const canonical = (edge) => (edge === "text" ? "text text" : edge);
const count = (mask) => mask.reduce((sum, pixel) => sum + pixel, 0);
const table = (name, header, rows) =>
  fs.writeFileSync(
    out + "/" + name + ".tsv",
    [header.split(" "), ...rows].map((row) => row.join("\t")).join("\n") + "\n",
  );
const pages = [];
for (const [width, height] of [
  [390, 844],
  [1440, 920],
]) {
  for (const [name, controls] of Object.entries(groups)) {
    const dir = out + "/" + width,
      original = dir + "/original/" + name,
      gpui = dir + "/gpui/" + name;
    const chrome = read(original + ".json"),
      report = read(gpui + ".png.json");
    const nodes = sections(read(gpui + ".model.json"));
    const boxes = report.boxes.filter((b) => b.tag === "section").sort((a, b) => a.y - b.y);
    const footers = report.boxes.filter((b) => b.tag === "footer").sort((a, b) => a.y - b.y);
    assert.deepEqual(chrome.loaded, [["Edge", "loaded"]]);
    assert.deepEqual(
      chrome.supported,
      groups.edges.map(([value]) => value),
    );
    for (const rows of [chrome.rows, boxes, footers, nodes, controls]) assert.equal(rows.length, 8);
    const a = readPng(original + ".png"),
      b = readPng(gpui + ".png");
    for (const img of [a, b]) assert.deepEqual([img.width, img.height], [width, height]);
    const raw = exactMarks(a, b, 0),
      fixed = exactMarks(a, b, 24),
      nearby = marks(a, b, 24);
    pages.push([width, name, count(raw), count(fixed), count(nearby)]);
    for (const [i, ref] of chrome.rows.entries()) {
      const [label] = controls[i],
        node = nodes[i],
        box = boxes[i];
      const child = node.children?.find((c) => c.tag === "div") ?? node;
      const trim = prop(node, "textBoxTrim"),
        edge = prop(node, "textBoxEdge"),
        childEdge = prop(child, "textBoxEdge");
      const detail = name + " " + label;
      assert.equal(trim ?? "none", ref.trim.replace(/^trim-/, ""), detail);
      assert.equal(edge, canonical(ref.edge), detail);
      assert.equal(childEdge, canonical(ref.childEdge), detail);
      assert.equal(box.y, ref.y, detail);
      assert.equal(footers[i].y, box.y + box.height, detail);
      // Fixed article slots leave ten pixels above the line for overhanging ink.
      const start = (ref.y - 10) * width;
      const band = (mask) => count(mask.subarray(start, start + 100 * width));
      records.push([
        width,
        name,
        label,
        trim ?? "-",
        edge,
        childEdge,
        ref.y,
        ref.height,
        box.height,
        footers[i].y,
        band(raw),
        band(fixed),
        band(nearby),
      ]);
    }
  }
}
table(
  "rows",
  "width group control trim edge childEdge y chromeHeight gpuiHeight followingY raw exact24 marks24",
  records,
);
table("screens", "width group raw exact24 marks24", pages);
console.log(
  records.filter((r) => r[7] === r[8]).length +
    " of " +
    records.length +
    " matching section heights",
);
