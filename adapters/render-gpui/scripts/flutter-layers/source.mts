// Flutter 3.50.4, scripts/platforms/flutter-host/test/layer_blend_test.dart.
// Use the public Paint getter captured by the host, never a saved dui model.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { convertElements } from "../../../../scripts/platforms/convert.mjs";
import { cellUses, withoutCell } from "../platform-proofs.mjs";

export const sizes = [
  [390, 844],
  [1440, 920],
] as const;

// The expected correspondence is an assertion on conversion, not a source of styles.
const modes = {
  clear: "clear",
  src: "source",
  dst: "destination",
  srcIn: "source-in",
  dstIn: "destination-in",
  srcOut: "source-out",
  dstOut: "destination-out",
  srcATop: "source-atop",
  dstATop: "destination-atop",
  dstOver: "destination-over",
  xor: "xor",
  plus: "plus",
  modulate: "modulate",
};
export const targets = Object.entries(modes).map(([id, value]) => ({
  id,
  cell: "style.blendMode=" + value,
}));
export type Rect = [number, number, number, number];
type Box = { id: string; row: number; children: Box[] };
type Scene = { root: Box; boxes: Record<string, Rect>; fontSize: number; brightness: string };
type Fact = { platform: string; path: string; value: unknown; unit?: string };
type Decl = { property: string; value: { kind: string; value: unknown } };
type Element = {
  id: string;
  kind: "element";
  tag: "div";
  style: Decl[];
  location: object;
  children: Element[];
};
const input = "facts.jsonl";
const paint = "dart:ui.Paint.blendMode";

function readRows(text: string) {
  let start = 0;
  const rows = text
    .trimEnd()
    .split("\n")
    .map((line, i) => {
      const location = {
        file: input,
        line: i + 1,
        column: 1,
        start,
        end: start + Buffer.byteLength(line),
      };
      start = location.end + 1;
      const source: Fact[] = JSON.parse(line);
      const facts = source.map((fact) => {
        assert.equal(fact.platform, "Flutter");
        assert.ok(
          Object.keys(fact).every((k) => ["path", "value", "unit", "platform"].includes(k)),
        );
        return { ...fact, from: { location, text: line, syntax: "inline" } };
      });
      return { location, facts, source };
    });
  const mapped = convertElements(rows.map((r) => r.facts));
  return rows.map(({ location, source }, i) => {
    const { style, unresolvedStyle } = mapped[i];
    assert.deepEqual(unresolvedStyle, []);
    return { location, source, style: style as Decl[] };
  });
}

export function sceneFrom(
  text: string,
  modes: Scene,
  omitted: Scene,
  width: number,
  height: number,
) {
  const rows = readRows(text);
  const boxes = modes.boxes;
  assert.deepEqual(boxes.root, [0, 0, width, height]);
  assert.deepEqual(omitted.boxes, boxes);
  assert.equal(omitted.brightness, modes.brightness);
  assert.equal(omitted.fontSize, modes.fontSize);
  const expected = new Map(targets.map(({ id, cell }) => [id + ".layer", cell]));
  expected.set("srcOver.layer", "style.blendMode=normal");
  const seen = new Set<string>();
  function build(box: Box, control: Box): Element {
    const { id, children } = box;
    assert.ok(!seen.has(id) && Object.hasOwn(boxes, id), id);
    seen.add(id);
    assert.equal(control.id, id);
    assert.equal(control.children.length, children.length);
    const { source, location, style } = rows[box.row];
    assert.deepEqual(
      rows[control.row].source,
      source.filter((fact) => fact.path !== paint),
    );
    const key = expected.get(id);
    const inputs = source.filter((fact) => fact.path === paint);
    const writes = style.filter((d) => d.property === "blendMode");
    assert.equal(inputs.length, key ? 1 : 0, id);
    assert.equal(writes.length, inputs.length, id);
    if (key) {
      assert.equal(inputs[0].value, id.split(".")[0]);
      assert.deepEqual([...cellUses({ style: writes })], [key], id);
      expected.delete(id);
    }
    return {
      id,
      kind: "element",
      tag: "div",
      location,
      style,
      children: children.map((child, i) => build(child, control.children[i])),
    };
  }
  const root = build(modes.root, omitted.root);
  assert.equal(expected.size, 0, "missing named Paint layer");
  assert.equal(seen.size, Object.keys(boxes).length);
  const sha256 = createHash("sha256").update(text).digest("hex");
  const model = (tree: Element) => ({
    schemaVersion: 1,
    extractor: { name: "flutter-layer", version: "1" },
    documentStyle: {
      rootFontSize: { value: modes.fontSize, unit: "px" },
      colorScheme: modes.brightness,
    },
    files: [{ path: input, language: "json", sha256 }],
    components: [{ id: "facts.jsonl#scene", name: "scene", location: root.location, root: tree }],
  });
  const omissions = targets.map(({ id, cell }) => {
    const removed = withoutCell(root, cell);
    assert.ok(!cellUses(removed).has(cell));
    assert.equal(cellUses(removed).size, cellUses(root).size - 1);
    return { id, cell, model: model(removed) };
  });
  return { model: model(root), boxes, omissions };
}

export function measuredScene(dir: string, width: number, height: number) {
  const { modes, omitted } = JSON.parse(readFileSync(join(dir, "cases.json"), "utf8"));
  return sceneFrom(readFileSync(join(dir, input), "utf8"), modes, omitted, width, height);
}
