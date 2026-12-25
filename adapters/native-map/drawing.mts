// Node callers of the Rust drawing converters. The remaining platform
// readers supply resolved brushes and drawables and own the control state.
import { mayHaveLayer } from "./inputs.mts";
import { call } from "./rust.mts";

export const operation = (drawing: string, ...value: unknown[]) =>
  call({ drawing, value }) ?? undefined;

const reader =
  (name: string) =>
  (...args: unknown[]) =>
    operation(name, ...args);
export const polygonCorners = reader("polygonCorners");
export const polygonPoints = reader("polygonPoints");
export const needsSize = reader("needsSize");
export const pathShapeSegments = reader("pathShapeSegments");
export const pathOutline = reader("pathOutline");
export const shares = reader("shares");
export const shifted = reader("shifted");
export const turned = reader("turned");
export const scaled = reader("scaled");
export const affineOutline = reader("affine");
export const mirror = reader("mirror");
export const allBut = reader("allBut");
export const sideBySide = reader("sideBySide");
export const subpaths = reader("subpaths");
export const segmentsOf = reader("segmentsOf");
export const contourCount = reader("contourCount");
export const reverseSegments = reader("reverseSegments");
export const trimSegments = reader("trimSegments");
export const flattenSegments = reader("flattenSegments");
export const pointAt = reader("pointAt");
export const tAtLength = reader("tAtLength");
export const measured = reader("measured");
export const meshLayers = reader("meshLayers");
export const meshPoints = reader("meshPoints");
export const meshSource = reader("meshSource");
export const meshView = reader("meshView");
export const particles = reader("particles");
export const layerOf = reader("layerOf");

export const clipInside = reader("clipInside");
export const filterInside = reader("filterInside");
export const byteMatrix = reader("byteMatrix");

type Animation = { geometry?: object; tracks?: unknown[] };
type Fade = { index: number; geometry?: object; track?: object };

export function withFadeCuts(platform: string, items: Animation[]) {
  const changes: Fade[] = operation("withFadeCuts", platform, items);
  if (!changes.length) return items;
  const out = items.slice();
  for (const { index, geometry, track } of changes) {
    const item = items[index];
    out[index] = geometry
      ? { ...item, geometry: { ...item.geometry, ...geometry } }
      : { ...item, tracks: [...(item.tracks ?? []), track] };
  }
  return out;
}

type Result = { index: number; input: string; style?: { property: string; value: unknown } };
type Addition = { after: number; property: string; value: unknown };

export function withLayers(items: Result[], pass = "withLayers") {
  if (!items.some(({ input }) => mayHaveLayer(input))) return items;
  const additions: Addition[] = operation(
    pass,
    items.map(({ index, input, style }) => ({
      index,
      input,
      style: style && { property: style.property, value: style.value },
    })),
  );
  if (!additions.length) return items;
  const extra = new Map<number, Result[]>();
  for (const { after, property, value } of additions) {
    const original = items[after];
    const write = { ...original, style: { ...original.style, property, value } };
    extra.set(after, [...(extra.get(after) ?? []), write]);
  }
  return items.flatMap((item, i) => [item, ...(extra.get(i) ?? [])]);
}

type Resolve = (kind: string, value: unknown, unit: undefined, options: object) => unknown;
type Entry = { rule: { part: string }; fact: { value: unknown } };

export function groups(resolve: Resolve) {
  const specs: [string, string][] = call({ kind: "$groups" });
  return Object.fromEntries(
    specs.map(([name, reason]) => {
      const combine = (entries: Entry[]) => {
        if (name !== "androidForeground") return operation(name, entries);
        return operation(
          name,
          entries.map((entry) => {
            if (entry.rule.part !== "drawable") return entry;
            const value = resolve("androidDrawable", entry.fact.value, undefined, {
              aspect: "foreground",
            });
            return { ...entry, fact: { ...entry.fact, value } };
          }),
        );
      };
      return [name, [combine, reason]];
    }),
  );
}

export function composeForeground(resolve: Resolve, value: unknown, unit: unknown) {
  if (unit !== undefined) return;
  return operation("composeForeground", value) ?? resolve("composeBrush", value, undefined, {});
}

type Control = { slots: Record<string, unknown>; numbers: Record<string, number> };

function update(action: string) {
  return (found: Control, value: unknown, { rule }: { rule: object }) => {
    const result = operation(action, { value }, rule);
    if (!result) return false;
    Object.assign(found.slots, result.slots);
    Object.assign(found.numbers, result.numbers);
  };
}

export const partImageActions = {
  across: update("across"),
  byState: update("byState"),
  pictureWidth: update("pictureWidth"),
};

type Environment = {
  rule: { bar: string; button: string; gives: string };
  read: { value: unknown }[];
  near: (key: string) => unknown;
  take: (key: string) => void;
  around: (key: string, description: string) => unknown;
  like: (key: string, value: unknown) => unknown;
};

export const notchRules = (Missing: new (message: string) => Error) => ({
  notchedBar({ rule, read, near, take, around, like }: Environment) {
    const shape = call({ kind: "$fields", value: read.at(-1)?.value });
    if (shape === null) return {};
    const size = around(rule.bar, "the size of the bar");
    const area =
      shape.type === "CircularNotchedRectangle" || shape.guest
        ? around(rule.button, "the place of the floating button in the bar")
        : null;
    const path = operation("notchedBar", shape, size, area, near("notchMargin"));
    if (typeof path === "string") throw new Missing(path);
    take("notchMargin");
    return { gives: [like(rule.gives, path)] };
  },
});
