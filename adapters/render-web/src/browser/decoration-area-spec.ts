import type { Json, UnresolvedIssue } from "./values.js";

/** One length of the rectangle: px, a share of the border box's side, or a `rect()` `auto`. */
export type AreaPart = { px: number } | { share: number } | "auto";

/** The rectangle of `decorationArea`, as the pass of src/decoration-area.ts reads it. */
export type AreaSpec = { form: "inset" | "xywh" | "rect"; parts: AreaPart[] };

/**
 * Marks an element whose `decorationArea` is one `inset()`, `xywh()` or `rect()` clip with
 * the lengths of its rectangle; percentages are of the border box (source model,
 * `decorationArea`). A percentage inside a sum or a clamp has no basis here and is reported.
 */
export function markDecorationArea(
  element: HTMLElement,
  value: Json | undefined,
  lengthPx: (value: Json) => number | undefined,
  unresolved: UnresolvedIssue[],
): void {
  delete element.dataset.duiDecorationArea;
  if (!value || (value.kind === "keyword" && value.value === "none")) return;
  const spec = value.kind === "clipShape" ? areaSpec(value, lengthPx) : undefined;
  if (spec) {
    element.dataset.duiDecorationArea = JSON.stringify(spec);
    return;
  }
  unresolved.push({
    property: "decorationArea",
    text: "decorationArea",
    reason: "the area is not one inset(), xywh() or rect() of resolvable lengths",
  });
}

function areaSpec(
  value: Json,
  lengthPx: (value: Json) => number | undefined,
): AreaSpec | undefined {
  const clips = value.clips ?? [];
  if (clips.length !== 1) return undefined;
  const shape = clips[0].shape ?? {};
  const part = (length: Json | string): AreaPart | undefined => {
    if (length === "auto") return "auto";
    if (typeof length !== "object" || length === null) return undefined;
    if (length.unit === "percent" && length.kind === undefined)
      return { share: Number(length.value) / 100 };
    if (JSON.stringify(length).includes('"percent"')) return undefined;
    const px = lengthPx({ kind: "length", ...length });
    return px === undefined ? undefined : { px };
  };
  const form = (name: AreaSpec["form"], lengths: Json[]): AreaSpec | undefined => {
    const parts = lengths.map(part);
    return parts.every((entry) => entry !== undefined)
      ? { form: name, parts: parts as AreaPart[] }
      : undefined;
  };
  if (shape.inset) {
    const { top, right, bottom, left } = shape.inset;
    return form("inset", [top, right, bottom, left]);
  }
  if (shape.xywh) {
    const { x, y, width, height } = shape.xywh;
    return form("xywh", [x, y, width, height]);
  }
  if (shape.rect) {
    const { top, right, bottom, left } = shape.rect;
    return form("rect", [top, right, bottom, left]);
  }
  return undefined;
}
