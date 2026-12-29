// These callback bindings preserve the JS Array constructor, Set identity
// and SDK coercion, including RangeError for an invalid array length.
import { checkedProject } from "./rust.mts";
import { Missing } from "./missing-fact.mts";
import { measurement, place } from "./observations.mts";
import { numberOf } from "./scroll-facts.mts";
import { expandBundles, nativeBundles } from "./inputs.mts";
let enumPaths: Set<string> | undefined;
const dp = { unit: "dp" };
const ports = {
  expandBundles,
  bundle: (name: string) => nativeBundles.get(name),
  enumPath: (name: string) =>
    (enumPaths ??= new Set<string>(place({ gtk: "enumPaths" }, null))).has(name),
  serialize: JSON.stringify,
  reason: (error: unknown) => {
    if (error instanceof Missing) return error.message;
    throw error;
  },
  measurement,
  place,
  numberOf,
  number: Number,
  repeated: (count: number, item: object) => Array(count).fill(item),
  uniform: (widths: unknown[]) => new Set(widths).size === 1,
};

export const measured = (gtk: string, context: object, input: object) =>
  checkedProject("gtk_context", "measured", context, ports, null, dp, gtk, input);
export const gtkWord = (value: unknown, prefix: string) =>
  checkedProject("gtk_context", "word", {}, ports, null, dp, value, prefix);
function operation(name: string) {
  return (context: object) => {
    const result = checkedProject("gtk_context", name, context, ports, null, dp);
    if (result.error) throw new Missing(result.error);
    if ("state" in result || "dpi" in result)
      return {
        change: (fact: object) =>
          checkedProject("gtk_context", "change", context, ports, null, dp, result, fact),
      };
    if (result.instead) result.instead = new Map(result.instead);
    return result;
  };
}
export const gtkSizeRules = {
  characters: operation("characters"),
  lines: operation("lines"),
  lineFactor: operation("lineFactor"),
  sameSize: operation("sameSize"),
  sharedCells: operation("sharedCells"),
  contentSize: operation("contentSize"),
  fittingColumns: operation("fittingColumns"),
  givesWay: operation("givesWay"),
  panedChange: operation("panedChange"),
  clippedInParent: operation("clippedInParent"),
  measuredOverlay: operation("measuredOverlay"),
  childRatio: operation("childRatio"),
  columnWidth: operation("columnWidth"),
  cellWrap: operation("cellWrap"),
  naturalWrap: operation("naturalWrap"),
};
export const gtkPlaceRules = {
  pointedBox: operation("pointedBox"),
  partChosen: operation("partChosen"),
  tabArrows: operation("tabArrows"),
  scrollIndicators: operation("scrollIndicators"),
  expanderIndent: operation("expanderIndent"),
  layerSource: operation("layerSource"),
};

export const gtkValues = (facts: object[]) =>
  checkedProject("gtk_context", "values", {}, ports, null, dp, facts);
export const gtkDesktopRules = {
  cssRules: operation("cssRules"),
  partShown: operation("partShown"),
  fontLevel: operation("fontLevel"),
  shownPage: operation("shownPage"),
  layoutObject: operation("layoutObject"),
  textResolution: operation("textResolution"),
  ownMenubar: operation("ownMenubar"),
  menuArrow: operation("menuArrow"),
  shrinkingLabel: operation("shrinkingLabel"),
  alwaysSensitive: operation("alwaysSensitive"),
  treeIndent: operation("treeIndent"),
  iconFile: operation("iconFile"),
};
