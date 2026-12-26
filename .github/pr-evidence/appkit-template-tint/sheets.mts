import assert from "node:assert/strict";
import { join } from "node:path";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { createHash } from "node:crypto";

type Call = {
  case: string;
  template: boolean;
  x: number;
  y: number;
  assignments: unknown[];
  effective: string;
  parentAppearance: string;
  inheritsAppearance: boolean;
  parentTint: number[];
  hasTint: boolean;
  enabled: boolean;
  parentEnabled: boolean;
  emphasized: boolean;
};
export type Sheet = {
  id: string;
  width: number;
  height: number;
  side: number;
  scale: number;
  scheme: string;
  background: number[];
  calls: Call[];
};
const states = [
  "initial",
  "tint",
  "reset",
  "nil",
  "parent",
  "parent-tint",
  "parent-reset",
  "copy",
  "parent-disabled",
  "disabled",
  "disabled-tint",
  "disabled-reset",
  "emphasis",
  "emphasis-tint",
  "emphasis-reset",
  "direct",
  "opposite",
  "secondary",
  "disabled-ink",
  "selected-ink",
];
const roles = new Map([
  ["copy", "parent.contentTintColor"],
  ["secondary", "secondaryLabelColor"],
  ["disabled-ink", "disabledControlTextColor"],
  ["selected-ink", "alternateSelectedControlTextColor"],
]);
export function validate(sheets: Sheet[]) {
  const wanted = new Set<string>();
  for (const width of [390, 1440])
    for (const scale of [1, 2])
      for (const scheme of ["light", "dark"])
        for (const kind of ["ordinary", "template"])
          wanted.add([width, scale, scheme, kind].join("-"));
  for (const { id, width, height, scale, scheme, side, calls, background } of sheets) {
    assert.ok(wanted.delete(id), id);
    const template = id.endsWith("-template");
    assert.equal(id, [width, scale, scheme, template ? "template" : "ordinary"].join("-"));
    assert.equal(height, width === 390 ? 844 : 920);
    assert.equal(side, 72);
    assert.deepEqual(background, [213, 217, 221, 255]);
    assert.deepEqual(
      calls.map((c) => c.case),
      states,
    );
    for (const [index, c] of calls.entries()) {
      const name = c.case;
      const parent = scheme === "dark" ? "NSAppearanceNameDarkAqua" : "NSAppearanceNameAqua";
      const other = scheme === "dark" ? "NSAppearanceNameAqua" : "NSAppearanceNameDarkAqua";
      const tinted = name.endsWith("tint") || name.endsWith("reset");
      const nil = name.endsWith("reset") || name === "nil";
      assert.deepEqual(
        c,
        {
          case: name,
          template,
          x: width / 2 - 135 + 90 * (index % 4) - side / 2,
          y: height / 2 - 180 + 90 * Math.floor(index / 4) - side / 2,
          parentEnabled: name !== "parent-disabled",
          enabled: !["disabled", "disabled-tint", "disabled-reset"].includes(name),
          emphasized: name.startsWith("emphasis"),
          parentTint: ["parent", "parent-tint", "parent-reset", "copy"].includes(name)
            ? [184, 56, 113, 255]
            : [],
          effective: name === "opposite" ? other : parent,
          parentAppearance: parent,
          inheritsAppearance: !["direct", "opposite"].includes(name),
          hasTint: roles.has(name) || name.endsWith("tint"),
          assignments: [
            ...(tinted ? [[32, 126, 188, 255]] : []),
            ...(nil ? [null] : []),
            ...(roles.has(name) ? [roles.get(name)] : []),
          ],
        },
        id + " " + name,
      );
    }
  }
  assert.equal(wanted.size, 0);
}
export const sha = (pixels: Buffer) => createHash("sha256").update(pixels).digest("hex");
export function tiles(dir: string, sheet: Sheet) {
  const { id, width, height, scale, side, calls } = sheet;
  const p = readPng(join(dir, id + ".png"));
  assert.deepEqual([p.channels, p.width, p.height], [4, width * scale, height * scale]);
  const map = new Map<string, Buffer>();
  for (const c of calls) {
    const pixels = Buffer.alloc(side * scale * side * scale * 4);
    for (let y = 0; y < side * scale; y++) {
      const start = ((c.y * scale + y) * p.width + c.x * scale) * 4;
      p.pixels.copy(pixels, y * side * scale * 4, start, start + side * scale * 4);
    }
    map.set(c.case, pixels);
  }
  return (name: string) => {
    const b = map.get(name);
    assert.ok(b);
    return b;
  };
}
