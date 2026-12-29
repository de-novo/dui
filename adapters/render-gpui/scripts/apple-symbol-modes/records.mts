import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

type Fact = { platform: string; path: string; value: unknown };
export type Row = {
  id: string;
  series: string;
  variant: string;
  width: number;
  height: number;
  scale: number;
  index: number;
  facts: {
    width: number;
    height: number;
    name?: string;
    resizable?: boolean;
    template?: string;
    parent: Fact[];
    child: Fact[];
  };
};

export const screens = [
  [390, 844],
  [1440, 920],
] as const;
export const modes = ["monochrome", "hierarchical"];
const variants = {
  hierarchical: ["off", "reset", ...modes],
  monochrome: ["off", "reset", ...modes],
  resizable: ["off", "reset"],
  tint: ["off", "reset", "absent", "default"],
};
export const isMode = (row: Row) => modes.includes(row.series);
export const target = (row: Row) =>
  isMode(row) &&
  row.variant !== "off" &&
  row.variant !== row.series &&
  !(row.series === "monochrome" && row.variant === "reset");
export const baseline = (r: Row) =>
  r.id.replace(/[^-]+$/, r.variant === "default" ? "absent" : "off");
export const redraw = (r: Row) => !["off", "absent"].includes(r.variant);
export const cell = (r: Row) =>
  r.series === "tint"
    ? "style.contentTintColor=none"
    : "style.symbolRenderingMode=" + (r.variant === "reset" ? "automatic" : r.variant);

export function checkRows(rows: Row[]) {
  const expected = new Set<string>();
  for (const [w, h] of screens)
    for (const s of [1, 2])
      for (const i of [0, 1])
        for (const [series, values] of Object.entries(variants))
          for (const v of values) expected.add([series, w, h, s, i, v].join("-"));
  for (const r of rows) {
    const { id, series, width, height, scale, index, variant, facts: f } = r;
    assert.equal(id, [series, width, scale, index, variant].join("-"));
    assert.ok(expected.delete([series, width, height, scale, index, variant].join("-")), id);
    const ink = index === 0 ? [184, 56, 113, 255] : [62, 143, 206, 255];
    const fact = (path: string, value: unknown) => ({ platform: "macOS", path, value });
    if (series === "tint") {
      assert.ok(f.template && !f.name);
      const tint = (v: unknown) => fact("AppKit.NSImageView.contentTintColor", v);
      assert.deepEqual(f.parent, []);
      assert.deepEqual(f.child, [
        fact("AppKit.NSImage.template", true),
        ...(["off", "reset"].includes(variant) ? [tint(ink)] : []),
        ...(["default", "reset"].includes(variant) ? [tint(null)] : []),
      ]);
      assert.deepEqual([f.width, f.height], [100, 100]);
    } else {
      const resize = series === "resizable";
      assert.equal(f.resizable, resize);
      assert.equal(
        f.name,
        index === 1
          ? "square.stack.3d.up.fill"
          : resize
            ? "person.3.sequence.fill"
            : "person.2.fill",
      );
      assert.deepEqual(
        [f.width, f.height],
        index === 1 ? [124.5, 133] : [resize ? 217 : 158.5, 109],
      );
      const mode = (v: unknown) => fact("SwiftUICore.View.symbolRenderingMode(_:)", v);
      assert.deepEqual(f.parent, [mode(resize ? "hierarchical" : series)]);
      assert.deepEqual(f.child, [
        fact("SwiftUICore.View.font(_:)", { size: { unit: "dp", value: 100 } }),
        fact("SwiftUICore.View.foregroundColor(_:)", ink),
        ...(variant === "off" ? [] : [mode(variant === "reset" ? null : variant)]),
      ]);
    }
  }
  assert.equal(expected.size, 0, "incomplete SDK series");
}
export function recorded(): Row[] {
  const rows = readFileSync(
    new URL("../../../../.github/pr-evidence/apple-symbol-modes/facts.jsonl", import.meta.url),
    "utf8",
  )
    .trimEnd()
    .split("\n")
    .map((line) => JSON.parse(line));
  checkRows(rows);
  return rows;
}
