import assert from "node:assert/strict";
import { element, model, type Fact } from "../apple-metrics/inputs.mts";
import { frame, fill, font } from "../apple-proof/panels.mts";
import { WHITE } from "../../../scripts/platforms/value-cases/given.mjs";
import { convertElement } from "../../../scripts/platforms/convert.mjs";
import { readerTree } from "../../../adapters/render-gpui/scripts/value-models.mjs";
import {
  declare,
  location,
  textNode,
} from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import type { FactElement } from "../../../adapters/render-gpui/scripts/style-cases.mjs";
export const sizes = ["omitted", "mini", "small", "regular", "large", "extraLarge"];
export const decorations = {
  line: ["omitted", "plain", "words"],
  strike: ["omitted", "plain", "words"],
  baseline: ["omitted", "up", "down"],
  press: ["omitted", "pressed"],
};
export function checkbox(name: string) {
  const facts: Fact[] = name === "omitted" ? [] : [["AppKit.NSControl.controlSize", name]];
  const raw = readerTree(
    { view: "NSButton", facts, values: { checkboxWithTitle: "", state: "on" } },
    "macOS",
  );
  assert.ok("control" in raw && raw.kind === "element");
  assert.ok(raw.control && typeof raw.control === "object" && "kind" in raw.control);
  assert.equal(raw.control.kind, "checkbox");
  assert.ok(!("size" in raw.control));
  assert.deepEqual(("unresolvedStyle" in raw && raw.unresolvedStyle) || [], []);
  const style = "style" in raw ? raw.style : [];
  const children = "children" in raw ? raw.children : [];
  assert.ok(Array.isArray(style) && Array.isArray(children));
  const node: FactElement = { ...raw, kind: "element", style, children };
  node.style.push(declare("position", { kind: "keyword", value: "absolute" }));
  for (const [property, value] of [
    ["left", 32],
    ["top", 40],
  ] as const)
    node.style.push(declare(property, { kind: "length", unit: "dp", value }));
  return node;
}

// Only UIKit names these attributed-string inputs in the registry. Compare
// the resulting model to AppKit as a diagnostic, never an iOS reference.
export function treatment(effect: string, variant: string, owner = "NSLayoutManager") {
  assert.ok(Object.hasOwn(decorations, effect));
  assert.ok(decorations[effect as keyof typeof decorations].includes(variant));
  if (variant === "omitted") return [];
  const [key, value] =
    effect === "baseline"
      ? ["baselineOffset", variant === "up" ? 8 : -8]
      : effect === "press"
        ? ["textEffect", "letterpressStyle"]
        : [
            effect === "line" ? "underlineStyle" : "strikethroughStyle",
            variant === "words" ? ["single", "byWord"] : ["single"],
          ];
  const input = {
    platform: "iOS",
    path: "UIKit.NSAttributedString.Key." + key,
    value,
    owner,
    ...(effect === "baseline" ? { unit: "dp" } : {}),
    direction: "ltr",
    from: { syntax: "inline", text: "host", location },
  };
  const result = convertElement([input]);
  assert.deepEqual(result.unresolvedStyle ?? [], []);
  return result.style;
}

export function controls(w: number, h: number) {
  function wrap(node: FactElement) {
    const root = element("case", [frame(0, 0, w, h), font(18), fill(WHITE)]);
    const base = model(root, "../apple-treatments/Controls.swift");
    return {
      ...base,
      components: [{ ...base.components[0], root: { ...root, children: [node] } }],
    };
  }
  const result = new Map<string, ReturnType<typeof wrap>>();
  for (const size of sizes) result.set("check-" + size, wrap(checkbox(size)));
  for (const [effect, variants] of Object.entries(decorations))
    for (const variant of variants) {
      const node = element("text", [frame(32, 40, 300, 120), font(23)]);
      node.style.push(
        declare("whiteSpace", { kind: "keyword", value: "pre-wrap" }),
        declare("color", { kind: "color", value: "#000000ff" }),
        ...treatment(effect, variant),
      );
      result.set(
        effect + "-" + variant,
        wrap({ ...node, children: [{ ...textNode("海　辺　灯　台", "text.0"), kind: "text" }] }),
      );
    }
  return result;
}
