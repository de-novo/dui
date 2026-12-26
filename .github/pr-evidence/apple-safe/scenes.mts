import { model } from "../apple-metrics/inputs.mts";
import { family } from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import type { Node } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { declare, location } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
const length = (name: string, value: number) =>
  declare(name, { kind: "length", unit: "dp", value });
const keyword = (name: string, value: string) => declare(name, { kind: "keyword", value });
const font = (n: number) => [length("fontSize", n), keyword("fontFamily", family)];
const bounds = { top: 28, left: 16, bottom: 32, right: 24 };
export const settings = [
  "omitted",
  "auto",
  "keyboard",
  "start",
  "end",
  "top",
  "bottom",
  "start end",
  "all",
  "container",
];
export const sides = ["Left", "Right", "Top", "Bottom"];
export const placements = ["omitted", "auto", "start", "end", "over", "bottom"];
function rect(id: string, w: number, h: number, x?: number, y?: number): Node & { tag: string } {
  const style = [
    length("width", w),
    length("height", h),
    declare("background", {
      kind: "color",
      value: id === "case" ? "#ffffffff" : id === "anchor" ? "#000000ff" : "#0060e0ff",
    }),
  ];
  if (id === "case") style.push(...font(18), keyword("position", "relative"));
  else style.push(keyword("position", "absolute"));
  if (x !== undefined) style.push(length("left", x));
  if (y !== undefined) style.push(length("top", y));
  return { kind: "element", id, tag: "div", location, style, children: [] };
}
export function safe(w: number, h: number, rtl: boolean, word: string) {
  const area = rtl ? { ...bounds, left: bounds.right, right: bounds.left } : bounds;
  const root = rect("case", w, h),
    panel = rect(
      "panel",
      w - area.left - area.right,
      h - area.top - area.bottom,
      area.left,
      area.top,
    );
  for (const node of [root, panel])
    node.style.push(keyword("writingDirection", rtl ? "rtl" : "ltr"));
  if (word !== "omitted") panel.style.push(keyword("safeAreaInsets", word));
  root.children.push(panel);
  return {
    ...model(root, "../apple-safe/Safe.swift"),
    environment: { language: null, languageSource: "unknown", safeArea: area },
  };
}
export function overlay(
  w: number,
  h: number,
  rtl: boolean,
  placement: string,
  side?: string,
  room?: number,
) {
  const root = rect("case", w, h);
  const x = side === "Left" ? 0 : side === "Right" ? w - 24 : 160;
  const y = side === "Top" ? 0 : side === "Bottom" ? h - 24 : 160;
  const anchor = rect("anchor", 24, 24, x, y),
    panel = rect("panel", 96, 64);
  anchor.style.push(keyword("anchorName", "--point"));
  for (const node of [root, panel])
    node.style.push(keyword("writingDirection", rtl ? "rtl" : "ltr"));
  panel.style.push(
    ...font(23),
    keyword("placementAnchor", "--point"),
    keyword("placementFallbacks", "none"),
  );
  if (placement !== "omitted") panel.style.push(keyword("anchorPlacement", placement));
  if (room !== undefined) panel.style.push(length("placementMargin" + side, room));
  root.children.push(anchor, panel);
  return model(root, "../apple-safe/Overlay.swift");
}
