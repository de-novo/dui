// Each triplet starts from one checked-in Android layout. Change or omit
// exactly one layout attribute or one attribute of its referenced drawable.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { repoRoot } from "../chrome-models.mjs";

export const source = join(repoRoot, "scripts/platforms/android-host/app/res");
export const sizes = [
  [390, 844],
  [1440, 920],
] as const;
export const phases = ["original", "alternate", "omitted"] as const;
export type Group = {
  layout: string;
  property: string;
  attribute: string;
  alternate: string;
  drawable?: string;
};
const strokes = (layout: string, drawable: string): Group[] => [
  { layout, drawable, property: "borderDashGap", attribute: "dashGap", alternate: "8dp" },
  { layout, drawable, property: "borderDashLength", attribute: "dashWidth", alternate: "12dp" },
];
export const groups: Group[] = [
  ...strokes("dashed_stroke", "dashed"),
  ...strokes("dashed_stroke_round", "dashed_round"),
  {
    layout: "scroll_initial_x",
    property: "initialScrollOffsetX",
    attribute: "scrollX",
    alternate: "12dp",
  },
  {
    layout: "scroll_initial_y",
    property: "initialScrollOffsetY",
    attribute: "scrollY",
    alternate: "16dp",
  },
  {
    layout: "fading_edge",
    property: "scrollEdgeEffectLength",
    attribute: "fadingEdgeLength",
    alternate: "18dp",
  },
  {
    layout: "auto_size_step",
    property: "textFitStep",
    attribute: "autoSizeStepGranularity",
    alternate: "4sp",
  },
  {
    layout: "scrollbar_left",
    property: "scrollbarThickness",
    attribute: "scrollbarSize",
    alternate: "6dp",
  },
];
export function stem(g: Group, phase: string) {
  return g.layout + "_" + g.attribute.toLowerCase() + "_" + phase;
}
export function variants(xml: string, g: Group) {
  const re = new RegExp("\\s+android:" + g.attribute + '="(\\d+)(dp|sp)"', "g");
  const found = [...xml.matchAll(re)];
  assert.equal(found.length, 1, "missing or duplicate " + g.attribute);
  const [attribute, amount, unit] = found[0];
  const original = amount + unit;
  assert.notEqual(original, g.alternate);
  assert.ok(g.alternate.endsWith(unit));
  return {
    original: xml,
    alternate: xml.replace(attribute, attribute.replace(original, g.alternate)),
    omitted: xml.replace(attribute, ""),
  };
}
export function resources(dir: string) {
  const layout = join(dir, "layout"),
    drawable = join(dir, "drawable");
  fs.mkdirSync(layout, { recursive: true });
  fs.mkdirSync(drawable, { recursive: true });
  for (const g of groups) {
    const ref = fs.readFileSync(join(source, "layout", g.layout + ".xml"), "utf8");
    const xml = g.drawable
      ? fs.readFileSync(join(source, "drawable", g.drawable + ".xml"), "utf8")
      : ref;
    const set = variants(xml, g);
    for (const phase of phases) {
      const name = stem(g, phase);
      let text = set[phase];
      if (g.drawable) {
        fs.writeFileSync(join(drawable, name + ".xml"), text, { flag: "wx" });
        text = ref.replace("@drawable/" + g.drawable, "@drawable/" + name);
        assert.notEqual(ref, text);
      }
      fs.writeFileSync(join(layout, name + ".xml"), text, { flag: "wx" });
    }
  }
}
