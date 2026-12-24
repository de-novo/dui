// `UIImage.SymbolConfiguration` as one record, as UIKit adds its settings up and takes them
// away again (measured on Mac Catalyst 26.5). The later setting wins, except that a weight of
// its own stays over the weight of a text style, whichever comes last. A text style takes the
// place of a point size and a point size that of a text style.
import { FONT_RECIPES } from "./apple-fonts.mjs";
import { isColor } from "./native-shapes.mjs";
import { problemOf, typed, typeOf } from "./value-types.mjs";

const RECORD = "symbolConfiguration";

// `styleWeight` is the weight of the text style that gave the size, and `ownWeight` a weight
// of its own; `weight` is the one that draws.
function join(...parts) {
  const members = {};
  for (const part of parts) {
    if (part.pointSize) delete members.styleWeight;
    Object.assign(members, part);
  }
  delete members.weight;
  const weight = members.ownWeight ?? members.styleWeight;
  return weight ? { ...members, weight } : members;
}

const hasWeight = (weight) => (weight?.value ?? "unspecified") !== "unspecified";

const drop = (record, names) => join(Object.fromEntries(Object.entries(record).filter(([name]) => !names.includes(name))));

const WITHOUT = {
  /** The size of the text style stays, its weight goes. */
  textStyle: (record) => drop(record, ["styleWeight"]),
  scale: (record) => drop(record, ["scale"]),
  weight: (record) => drop(record, ["ownWeight"]),
  pointSizeAndWeight: (record) => drop(record, record.styleWeight ? ["ownWeight"] : ["ownWeight", "pointSize"]),
};

function sizeOf({ size, weight = { value: "regular" } }, isStyle) {
  return { pointSize: size, [isStyle ? "styleWeight" : "ownWeight"]: weight };
}

function colorsOf({ hierarchicalColor, paletteColors, mode }) {
  const members = hierarchicalColor ? { mode: { value: "hierarchical" }, primary: hierarchicalColor } : {};
  if (paletteColors) {
    const list = paletteColors.value;
    if (!Array.isArray(list) || !list.length || list.length > 3 || !list.every(isColor)) return;
    members.mode = { value: "palette" };
    ["primary", "secondary", "tertiary"].forEach((name, k) => list[k] && (members[name] = { value: list[k] }));
  }
  return mode ? { ...members, mode } : members;
}

export const SYMBOL_RECIPES = {
  [RECORD]: ({ self, other, font, textStyle, hierarchicalColor, paletteColors, mode, weight, without, ...rest }, environment) => {
    const base = [self, other].filter(Boolean).map(({ value }) => (typeOf(value) === RECORD ? value : undefined));
    if (base.includes(undefined)) return;
    const styled = font ?? (textStyle && FONT_RECIPES.textStyle({ style: textStyle }, environment));
    if (problemOf(styled?.value)) return styled;
    const colors = colorsOf({ hierarchicalColor, paletteColors, mode });
    if (!colors || ((font || textStyle) && typeOf(styled?.value) !== "font")) return;
    const size = styled ? sizeOf(styled.value, !font) : {};
    const members = join(...base, rest, hasWeight(weight) ? { ownWeight: weight } : {}, size, colors);
    return typed(RECORD, without ? WITHOUT[without.value](members) : members);
  },
};
