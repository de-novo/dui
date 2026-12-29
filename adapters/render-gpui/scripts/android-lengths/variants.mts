// Metric declarations are independent model variants of an already exact
// non-text layout. They never provide a font substitute for an SDK label.
import assert from "node:assert/strict";
import { alternatives, measuredBasis, type Node, type Report } from "../metric-lengths/proof.mts";
import { withoutCell } from "../platform-proofs.mjs";
import type { Group } from "./controls.mts";
import { declaration, field, face, type Doc } from "./model.mts";

function axis(root: Node, g: Group, report: Report) {
  const property = g.property;
  if (property !== "initialScrollOffsetX" && property !== "initialScrollOffsetY") return [];
  const dimension = property === "initialScrollOffsetX" ? "width" : "height";
  const port = field(root);
  assert.ok(!port.style.some((d) => /^(padding|border|scrollbar)/.test(d.property)));
  const boxes = report.boxes.filter((b) => b.id === port.id);
  assert.equal(boxes.length, 1);
  const basis = boxes[0][dimension];
  assert.equal(basis, declaration(root, dimension).value);
  assert.ok(Number.isFinite(basis) && basis > 0);
  const amount = declaration(root, property).value;
  assert.ok(typeof amount === "number");
  const tree = structuredClone(root);
  const length = declaration(tree, property);
  length.value = (100 * amount) / basis;
  length.unit = "percent";
  return [
    {
      unit: "percent",
      basis,
      value: length.value,
      tree,
      cell: "style." + property + "=length:percent",
    },
  ];
}
export function versions(doc: Doc, g: Group, report: Report) {
  const root = doc.components[0].root;
  assert.notEqual(g.property, "textFitStep");
  rejectNegative(root, g, report);
  const { node } = measuredBasis(root, g.property, report, face);
  assert.equal(node.id, "layout.0");
  const original = declaration(root, g.property);
  assert.equal(original.unit, "dp");
  const removed = withoutCell(root, "style." + g.property + "=length:dp");
  const choices = [...alternatives(root, g.property, report, face), ...axis(root, g, report)];
  return choices.map(({ tree, cell, unit, basis, value }) => {
    const copy = structuredClone(doc);
    copy.components[0].root = tree;
    const off = structuredClone(doc);
    off.components[0].root = withoutCell(tree, cell);
    assert.deepEqual(off.components[0].root, removed);
    return { copy, off, unit, basis, value };
  });
}

export const negatives = [
  ["absent", "Absent Android metric face", "missing face"],
  ["latin", "Roboto Mono", "missing metric glyph"],
] as const;
export function failingFace(doc: Doc, id: string, family: string) {
  const copy = structuredClone(doc);
  const root = copy.components[0].root;
  const node = id === root.id ? root : field(root);
  assert.equal(node.id, id);
  const fonts = node.style.filter((d) => d.property === "fontFamily");
  assert.equal(fonts.length, 1);
  fonts[0].value.value = family;
  return copy;
}

// A missing local font also prevents the View in the fade control from
// measuring its extent padding. Check that precise failure before ready()
// rejects the report. This path can only reject, never supply a metric.
function rejectNegative(root: Node, g: Group, report: Report) {
  if (!report.fontUnits) return;
  const local = field(root);
  for (const node of [root, local]) {
    const row = report.fontUnits[node.id];
    if (!row || !("unavailable" in row)) continue;
    const font = node.style.filter((d) => d.property === "fontFamily");
    assert.equal(font.length, 1);
    const control = negatives.find(([, name]) => name === font[0].value.value);
    assert.ok(control, "unexpected unavailable font");
    const reason = control[2];
    assert.equal(report.error, undefined);
    assert.deepEqual(report.open, []);
    assert.deepEqual(report.unrenderable, []);
    assert.deepEqual(report.texts, []);
    const fade = g.property === "scrollEdgeEffectLength";
    const padding = fade && node === local && reason === "missing face";
    assert.deepEqual(
      report.unresolved,
      padding
        ? [
            {
              property: "fontExtentPadding",
              text: "View",
              reason: "the font does not say how far its tallest glyphs reach",
              unrenderable: false,
            },
          ]
        : [],
    );
    const ids: string[] = [];
    function collect(n: Node) {
      ids.push(n.id);
      for (const child of n.children) collect(child);
    }
    collect(root);
    if (fade) ids.push(local.id + "/0-content");
    ids.sort();
    assert.deepEqual(report.boxes.map((b) => b.id).sort(), ids);
    assert.deepEqual(Object.keys(report.fontUnits).sort(), ids);
    for (const id of ids) {
      const inherited = id === root.id || id === root.children[0].id;
      const metric = report.fontUnits[id];
      if (inherited === (node === root)) assert.deepEqual(metric, { unavailable: reason });
      else {
        assert.ok(!("unavailable" in metric));
        assert.equal(metric.family, face);
      }
    }
    throw new Error("unverified face or glyphs");
  }
}
