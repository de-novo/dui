import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { convertElement } from "../../../scripts/platforms/convert.mjs";
import { declare, location, px } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { withoutCell } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";

import { cell, type Row } from "./records.mts";
const keyword = (value: string) => ({ kind: "keyword", value });
function styles(facts: Row["facts"]["child"]) {
  const { style, unresolvedStyle, ...rest } = convertElement(
    facts.map((f) => ({ ...f, from: { location, syntax: "inline", text: JSON.stringify(f) } })),
  );
  assert.deepEqual(unresolvedStyle, []);
  assert.deepEqual(rest, {});
  return style;
}
function box(id: string, w: number, h: number, x: number, y: number) {
  return {
    id,
    kind: "element",
    location,
    style: [
      declare("display", keyword("block")),
      declare("position", keyword("absolute")),
      declare("left", px(x)),
      declare("top", px(y)),
      declare("width", px(w)),
      declare("height", px(h)),
    ],
  };
}
export function model(row: Row) {
  const { width: w, height: h, facts: f } = row;
  const child = box("child", f.width, f.height, (w - f.width) / 2, (h - f.height) / 2);
  child.style.push(...styles(f.child));
  const image = f.name
    ? { tag: "Image", symbol: { set: "sf-symbols", name: f.name } }
    : {
        tag: "img",
        props: { src: { kind: "literal", value: "data:image/png;base64," + f.template } },
      };
  const parent = box("parent", w, h, 0, 0);
  parent.style.push(
    declare("background", { kind: "color", value: "#ffffff" }),
    ...styles(f.parent),
  );
  const root = { ...parent, tag: "div", children: [{ ...child, ...image }] };
  return {
    schemaVersion: 1,
    extractor: { name: "macos-sdk", version: "1" },
    documentStyle: { rootFontSize: { value: 13, unit: "px" }, colorScheme: "light" },
    files: [
      {
        path: location.file,
        language: "json",
        sha256: createHash("sha256").update(JSON.stringify(f)).digest("hex"),
      },
    ],
    components: [{ id: "scene", name: "scene", location, root }],
  };
}
export function removal(row: Row, off: Row) {
  const doc = model(row);
  const property = row.series === "tint" ? "contentTintColor" : "symbolRenderingMode";
  const value = ["reset", "default"].includes(row.variant)
    ? row.series === "tint"
      ? "none"
      : "automatic"
    : row.variant;
  assert.equal(cell(row), "style." + property + "=" + value);
  const root = doc.components[0].root;
  const target = root.children[0].style.at(-1);
  assert.equal(target.property, property);
  assert.deepEqual(target.value, keyword(value));
  const stripped = { ...root, children: [withoutCell(root.children[0], cell(row))] };
  assert.notDeepEqual(stripped, root);
  assert.deepEqual(stripped, model(off).components[0].root);
  doc.components[0].root = stripped;
  return doc;
}
