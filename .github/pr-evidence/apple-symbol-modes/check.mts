import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { marks, exactMarks } from "../../../adapters/render-gpui/scripts/picture-diff.mjs";
import { largestSquare } from "../../../adapters/render-gpui/scripts/picture-solids.mts";
import { cell, isMode, target, redraw, checkRows, type Row } from "./records.mts";

type Picture = { width: number; height: number; channels: number; pixels: Buffer };
export const digest = (p: Picture) => createHash("sha256").update(p.pixels).digest("hex");
function sum(bits: Uint8Array) {
  let n = 0;
  for (let i = 0; i < bits.length; i++) n += bits[i];
  return n;
}
export function report(row: Row, result: Record<string, unknown>) {
  const { width: w, height: h, facts: f } = row;
  assert.equal(result.error, undefined);
  for (const name of ["open", "unresolved", "unrenderable", "texts"])
    assert.deepEqual(result[name], []);
  assert.ok(Array.isArray(result.boxes));
  assert.equal(result.boxes.length, 2);
  assert.deepEqual(
    Object.fromEntries(result.boxes.map((b) => [b.id, [b.x, b.y, b.width, b.height]])),
    { parent: [0, 0, w, h], child: [(w - f.width) / 2, (h - f.height) / 2, f.width, f.height] },
  );
}
export function measure(
  row: Row,
  sdk: Picture,
  gpui: Picture,
  off: Picture,
  removed: Picture,
  base: Picture,
) {
  for (const p of [sdk, gpui, off, removed, base]) {
    assert.deepEqual(
      [p.width, p.height, p.channels],
      [row.width * row.scale, row.height * row.scale, 4],
    );
    assert.equal(p.pixels.length, p.width * p.height * 4);
  }
  assert.ok(
    removed.pixels.equals(base.pixels),
    "redraw diverged from the independent omission: " + row.id,
  );
  let maxRGB = 0;
  for (let i = 0; i < sdk.pixels.length; i += 4) {
    if (sdk.pixels[i + 3] !== 255 || gpui.pixels[i + 3] !== 255)
      throw new Error("expected opaque canvas");
    for (let c = 0; c < 3; c++)
      maxRGB = Math.max(maxRGB, Math.abs(sdk.pixels[i + c] - gpui.pixels[i + c]));
  }
  const strict = exactMarks(sdk, gpui, 2);
  const square = largestSquare(strict, sdk.width)?.side ?? 0;
  const edges = sum(marks(sdk, gpui, 24));
  const native = marks(sdk, off, 24);
  const drawn = marks(gpui, removed, 24);
  let joint = 0;
  for (let i = 0; i < native.length; i++) joint += native[i] & drawn[i];
  const a = sum(native),
    b = sum(drawn);
  return {
    id: row.id,
    sdk: digest(sdk),
    gpui: digest(gpui),
    removed: redraw(row) ? digest(removed) : "-",
    over2: sum(strict),
    maxRGB,
    square,
    edges,
    native: a,
    drawn: b,
    joint,
  };
}

export type Score = ReturnType<typeof measure>;
export function findings(rows: Row[], scores: Score[]) {
  checkRows(rows);
  const results = new Map(scores.map((s) => [s.id, s]));
  assert.equal(results.size, scores.length);
  assert.equal(results.size, rows.length);
  const cells: Record<string, string> = {};
  for (const row of rows) {
    const s = results.get(row.id);
    assert.ok(s, row.id);
    if (redraw(row)) {
      const baseline = results.get(
        row.id.replace(/[^-]+$/, row.variant === "default" ? "absent" : "off"),
      );
      assert.equal(s.removed, baseline?.gpui);
    }
    if (isMode(row)) {
      // Zero marks at the platform limit, with a stricter check for flat regions:
      // even 3 RGB levels of error across a 4-point square disqualify the picture.
      assert.equal(s.edges, 0, row.id);
      assert.ok(s.square < 4 * row.scale, row.id);
      if (target(row)) {
        assert.ok(s.joint > 8 && s.joint >= 0.85 * Math.max(s.native, s.drawn), row.id);
        cells[cell(row)] = "shown in modes (two symbols, both widths and scales)";
      } else {
        assert.deepEqual([s.native, s.drawn, s.joint], [0, 0, 0], row.id);
      }
    } else if (row.series === "resizable" || row.variant !== "off") {
      assert.ok(s.edges > 8, row.id + " negative changed");
      if (row.variant === "reset") assert.ok(s.native > 8 && s.drawn > 8, row.id);
      if (row.variant === "default") assert.deepEqual([s.native, s.drawn], [0, 0]);
    }
  }
  return cells;
}
