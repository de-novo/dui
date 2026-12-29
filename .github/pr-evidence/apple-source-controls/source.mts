// These are model controls for the recorded SDK calls, not a native input
// converter. A binding must be present at the call site and checked against
// its resolved value. Never promote a coincidentally equal RGB triple.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";

export const properties = {
  copies: "repeatedCopyColor",
  secondary: "symbolSecondaryColor",
  tertiary: "symbolTertiaryColor",
} as const;
type Series = keyof typeof properties;
type RGB = number[];
type Rect = number[];
type Copies = {
  parent: RGB;
  instanceColor: RGB;
  outer: Rect;
  inner: Rect;
  tile: Rect;
  fill: RGB;
  count: number;
  dx: number;
  binding: string;
};
type Palette = {
  palette: RGB[];
  arguments: RGB[];
  slot: number;
  name: string;
  size: number;
  frame: Rect;
  binding: string;
};
export type Row = {
  rootFontSize: number;
  appearance: string;
  id: string;
  series: Series;
  ink: number;
  width: number;
  height: number;
  scale: number;
  variant: "off" | "bound" | "literal";
  facts: Copies | Palette;
};
export const variants = ["off", "bound", "literal"] as const;
export const series = Object.keys(properties) as Series[];
export const foregrounds = [
  [184, 56, 113],
  [62, 143, 206],
];
const alternate = [201, 144, 13];
const white = [255, 255, 255];
const path = "capture.json";
const location = { file: path, line: 1, column: 1, start: 0, end: 1 };
const keyword = (value: string) => ({ kind: "keyword", value });
const px = (value: number) => ({ kind: "length", unit: "px", value });
function color(rgb: RGB) {
  assert.equal(rgb.length, 3);
  for (const v of rgb) assert.ok(Number.isInteger(v) && v >= 0 && v <= 255);
  return { kind: "color", value: "#" + rgb.map((n) => n.toString(16).padStart(2, "0")).join("") };
}
function box(id: string, rect: Rect, values: Record<string, unknown>, children: object[] = []) {
  const [x, y, w, h] = rect;
  const style = Object.entries({
    display: keyword("block"),
    position: keyword("absolute"),
    left: px(x),
    top: px(y),
    width: px(w),
    height: px(h),
    ...values,
  }).map(([property, value]) => ({
    property,
    value,
    from: { location, syntax: "inline", text: id },
  }));
  return { id, kind: "element", tag: "div", location, style, children };
}

function element(row: Row, remove: boolean) {
  const { series, variant, ink, facts: f } = row;
  const property = properties[series];
  const bound = variant === "bound";
  const omitted = remove || variant === "off";
  if ("parent" in f) {
    assert.equal(series, "copies");
    assert.deepEqual(f.parent, foregrounds[ink]);
    assert.deepEqual(f.outer, [24, 40, 240, 72]);
    assert.deepEqual(f.inner, [0, 0, 240, 72]);
    assert.deepEqual(f.tile, [8, 8, 52, 40]);
    assert.deepEqual(f.fill, white);
    assert.equal(f.count, 3);
    assert.equal(f.dx, 72);
    assert.equal(f.binding, bound ? "superlayer.instanceColor" : variant);
    assert.deepEqual(f.instanceColor, bound ? f.parent : variant === "literal" ? alternate : white);
    const tile = box("tile", f.tile, { background: color(f.fill) });
    const inner = box(
      "child",
      f.inner,
      {
        repeatedCopies: { kind: "number", value: f.count },
        repeatedCopyOffsetX: px(f.dx),
        ...(!omitted && { [property]: bound ? keyword("inherit") : color(f.instanceColor) }),
      },
      [tile],
    );
    return box("parent", f.outer, { repeatedCopyColor: color(f.parent) }, [inner]);
  }
  assert.ok(series === "secondary" || series === "tertiary");
  assert.equal(f.slot, series === "secondary" ? 1 : 2);
  assert.equal(f.name, "person.3.sequence.fill");
  assert.equal(f.size, 100);
  assert.ok(f.frame.length === 4 && f.frame.every(Number.isSafeInteger));
  assert.ok(f.frame[0] === 30 && f.frame[1] === 48 && f.frame[2] > 0 && f.frame[3] > 0);
  assert.deepEqual(f.palette, [foregrounds[ink], [28, 187, 61], [92, 39, 205]]);
  const args = f.palette.slice();
  if (variant !== "off") args[f.slot] = bound ? f.palette[0] : alternate;
  assert.equal(f.binding, bound ? "palette[0]" : variant);
  assert.deepEqual(f.arguments, args);
  const image = box("child", f.frame, {
    fontSize: px(f.size),
    symbolRenderingMode: keyword("palette"),
    ...(!omitted && { [property]: bound ? keyword("currentcolor") : color(args[f.slot]) }),
  });
  const parent = box(
    "parent",
    [0, 0, row.width, row.height],
    {
      color: color(f.palette[0]),
      symbolSecondaryColor: color(f.palette[1]),
      symbolTertiaryColor: color(f.palette[2]),
    },
    [{ ...image, tag: "Image", symbol: { set: "sf-symbols", name: f.name } }],
  );
  return parent;
}

export function model(row: Row, remove = false) {
  assert.ok(!remove || row.variant === "bound");
  assert.equal(row.appearance, "NSAppearanceNameAqua");
  assert.ok(Number.isFinite(row.rootFontSize) && row.rootFontSize > 0);
  const text = JSON.stringify(row);
  const sha256 = createHash("sha256").update(text).digest("hex");
  const root = box("root", [0, 0, row.width, row.height], { background: color(white) }, [
    element(row, remove),
  ]);
  return {
    schemaVersion: 1,
    extractor: { name: "macos-reference", version: "1" },
    documentStyle: { rootFontSize: { value: row.rootFontSize, unit: "px" }, colorScheme: "light" },
    files: [{ path, language: "json", sha256 }],
    components: [{ id: "scene", name: "scene", location, root }],
  };
}

export function checkRows(rows: Row[]) {
  const expected = new Set<string>();
  for (const [width, height] of [
    [390, 844],
    [1440, 920],
  ])
    for (const scale of [1, 2])
      for (const ink of [0, 1])
        for (const name of series)
          for (const variant of variants)
            expected.add([name, width, height, scale, ink, variant].join("-"));
  for (const row of rows) {
    const { id, series, width, height, scale, ink, variant } = row;
    assert.equal(id, [series, width, scale, ink, variant].join("-"));
    assert.ok(expected.delete([series, width, height, scale, ink, variant].join("-")), id);
    model(row);
  }
  assert.equal(expected.size, 0);
}
