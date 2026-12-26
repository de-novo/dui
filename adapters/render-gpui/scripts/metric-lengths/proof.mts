// Re-express one visible absolute length using only the units measured for
// this element during layout. Keep the general sameLength path conservative.
import assert from "node:assert/strict";
import { cellUses, withoutCell } from "../platform-proofs.mjs";
import { marks } from "../picture-diff.mjs";
import type { Picture } from "../pixels.mts";

const local = ["ch", "ex", "cap", "ic", "lh"] as const;
type Local = (typeof local)[number];
type Unit = Local | `r${Local}`;
export const units: Unit[] = [...local, ...local.map((unit) => `r${unit}` as const)];

type Declaration = {
  property: string;
  value: { kind: string; unit?: string; value: number | string };
  when?: unknown;
};
export type Node = {
  location: object;
  id: string;
  style: Declaration[];
  children: Node[];
  unresolvedStyle?: unknown[];
};
type Metric =
  | ({ family: string; size: number; unavailable?: never } & Record<Unit, number>)
  | { unavailable: string };
export type Report = {
  error?: string;
  boxes: { id: string; x: number; y: number; width: number; height: number }[];
  texts: unknown[];
  fontUnits: Record<string, Metric>;
  open: unknown[];
  unresolved: unknown[];
  unrenderable: unknown[];
};

export function ready(report: Report) {
  assert.equal(report.error, undefined);
  for (const issues of [report.open, report.unresolved, report.unrenderable])
    assert.deepEqual(issues, []);
  assert.ok(report.boxes.length > 0);
  assert.ok(report.fontUnits, "missing font measurements");
}

function declaration(node: Node, property: string) {
  const matches = node.style.filter((d) => d.property === property);
  assert.equal(matches.length, 1, node.id + " needs one " + property);
  assert.ok(!matches[0].when);
  return matches[0].value;
}

function context(node: Node, report: Report, expectedFamily: string) {
  const row = report.fontUnits[node.id];
  assert.ok(row && Object.hasOwn(report.fontUnits, node.id), "no measured face for " + node.id);
  assert.ok(!("unavailable" in row), "unverified face or glyphs");
  const family = declaration(node, "fontFamily");
  const size = declaration(node, "fontSize");
  assert.equal(family.kind, "keyword");
  assert.equal(String(family.value).replace(/^["']|["']$/g, ""), expectedFamily);
  assert.equal(row.family, expectedFamily);
  assert.ok(size.kind === "length" && ["dp", "px"].includes(size.unit ?? ""));
  assert.ok(Number.isFinite(row.size) && row.size > 0 && row.size === size.value);
  for (const unit of units) {
    assert.ok(Number.isFinite(row[unit]) && row[unit] > 0, "missing measured " + unit);
  }
  return row;
}

function target(root: Node, property: string) {
  const found: Node[] = [];
  const seen = new Set<string>();
  function visit(node: Node) {
    assert.ok(!seen.has(node.id) && !node.unresolvedStyle?.length);
    for (const d of node.style) {
      if (/^(font|lineHeight|lineSpacing|textScale|zoom|writingMode)/.test(d.property)) {
        assert.ok(
          ["fontFamily", "fontSize"].includes(d.property),
          "requires plain horizontal text",
        );
      }
    }
    seen.add(node.id);
    if (node.style.some((d) => d.property === property)) found.push(node);
    for (const child of node.children) visit(child);
  }
  visit(root);
  assert.equal(found.length, 1, "ambiguous declaration " + property);
  return found[0];
}

function basis(root: Node, node: Node, report: Report, family: string) {
  const own = context(node, report, family);
  const document = context(root, report, family);
  for (const u of local) assert.equal(own[`r${u}`], document[u], "wrong root " + u);
  return own;
}

// A separate replay can validate a measured default plus a single override.
// The original single-declaration check below stays strict.
export function measuredBasis(root: Node, property: string, report: Report, family: string) {
  ready(report);
  assert.ok(!/^(font|lineHeight|lineSpacing|textScale)/.test(property));
  const node = target(root, property);
  return { node, own: basis(root, node, report, family) };
}

export function alternatives(root: Node, property: string, report: Report, family: string) {
  ready(report);
  // The parent's metrics govern font-size and line-height. Only independent
  // box lengths whose source and controls are directly proven belong here.
  assert.ok(!/^(font|lineHeight|lineSpacing|textScale)/.test(property));
  const node = target(root, property);
  const original = declaration(node, property);
  assert.ok(original.kind === "length" && ["dp", "px"].includes(original.unit ?? ""));
  const amount = original.value;
  assert.ok(typeof amount === "number" && Number.isFinite(amount) && amount !== 0);
  const own = basis(root, node, report, family);
  const cell = "style." + property + "=length:" + original.unit;
  const omitted = withoutCell(root, cell);
  assert.ok(cellUses(root).has(cell) && !cellUses(omitted).has(cell));
  return units.map((unit) => {
    const tree = structuredClone(root);
    const length = declaration(target(tree, property), property);
    length.unit = unit;
    length.value = amount / own[unit];
    assert.ok(Number.isFinite(length.value) && length.value !== 0);
    const alternate = "style." + property + "=length:" + unit;
    assert.deepEqual(withoutCell(tree, alternate), omitted);
    return { tree, cell: alternate, unit, value: length.value, basis: own[unit], original };
  });
}

export function samePicture(a: Picture, b: Picture) {
  assert.deepEqual([a.width, a.height, a.channels], [b.width, b.height, b.channels]);
  assert.equal(a.channels, 4);
  assert.equal(a.pixels.length, a.width * a.height * 4);
  assert.ok(
    Buffer.from(a.pixels.buffer, a.pixels.byteOffset, a.pixels.length).equals(b.pixels),
    "different RGBA pixels",
  );
}

export function restored(base: Report, other: Report) {
  ready(base);
  ready(other);
  assert.deepEqual(other.boxes, base.boxes);
  assert.deepEqual(other.texts, base.texts);
  assert.deepEqual(other.fontUnits, base.fontUnits);
}

export function effect(base: Picture, other: Picture) {
  const visible = marks(base, other, 24).reduce((n: number, v: number) => n + v, 0);
  assert.ok(visible > 8, "no visible effect");
  return visible;
}
